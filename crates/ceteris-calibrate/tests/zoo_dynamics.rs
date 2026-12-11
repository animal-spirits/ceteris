#![allow(clippy::disallowed_methods)] // tests are not hashed
//! Toy zoo batch 1, dynamics (#474; `reports/toy-models-and-literature-baseline-2026-11-11.md`
//! section 2): a [`ToyWorld`] calibrated to its steady state, run with frictions from it beside
//! an unshocked twin, and graded on the path. Every pass number was fixed in this file before the
//! first run; a change after seeing a result goes in a comment with the old value.
//!
//! - Z13 Hume price-specie flow (Hume 1752; T1 of `reports/modelling-research-2026-11-11.md`
//!   section 4): two countries of one province, each making one traded good, and one local good;
//!   money fixed (no mint edits, no transfers) and the E3 package on (ADRs 0343 to 0345), one
//!   numeraire, so money is the only thing that settles the balance. A non-tariff barrier
//!   multiplies country 0's export crossing by 3: its exports fall, money flows out, and the
//!   deficit should close by its price level falling against country 1's, not by its output.
//!   The gap is country 0's money inflow per tick less the twin's, over its base income. Pass
//!   numbers are T1's: the gap's half-life is measured (the gap falls to half its peak and stays
//!   there before the run ends), the gap changes sign at most once after its peak (one
//!   overshoot), and each country's real output (base value added weights, against the twin)
//!   stays above 0.95 at every tick. Added here before the first run: country 0 runs the deficit
//!   (the premise), its price level ends below country 1's against the twin (the mechanism),
//!   and a gap under 1e-3 of the peak counts as zero for the sign. The status-quo price rule
//!   (anchor off) is printed beside it, not graded.
//!
//! Run with `--release`.

#[path = "common/zoo.rs"]
mod zoo;

use std::sync::Arc;

use ceteris_calibrate::shock::{self, Shock};
use ceteris_core::sim::Sim;
use ceteris_econ::systems::{SEED, schedule};
use ceteris_econ::toy::ToyWorld;
use ceteris_econ::world::to_numeraire_wide;
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_trade::{PriceAnchor, TradeParams};
use zoo::{calibrated, two_islands};

/// Ticks per run, as the benchmark tests.
const TICKS: u32 = 1_200;
/// T1's barrier on country 0's exports.
const NTB: f64 = 3.0;
/// T1: real output of each country over the twin's, at every tick.
const OUTPUT_FLOOR: f64 = 0.95;
/// Gaps below this share of the peak count as zero when signs are read.
const SIGN_FLOOR: f64 = 1e-3;

fn sim(
    inputs: &EconInputs,
    trade: &TradeParams,
    shocks: &[Shock],
    anchor: Option<PriceAnchor>,
) -> Sim<EconWorld> {
    let mut inputs = inputs.clone();
    shock::apply(&mut inputs, shocks, trade);
    let trade = TradeParams {
        anchor,
        ..shock::trade_params(&inputs, trade.clone())
    };
    let params = EconParams {
        drift: false,
        ..EconParams::default()
    };
    Sim::new(
        EconWorld::new(Arc::new(inputs), params, trade),
        schedule(),
        SEED,
    )
}

/// Money held in each country: its pops, enterprises and markets, and its rebate, dividend and
/// government accounts. Gateways net to zero every tick and the mint is untouched.
fn country_money(w: &EconWorld) -> Vec<i128> {
    let (inp, acc) = (w.inputs(), &w.layout().accounts);
    let money = |a| w.ledger.money_wide(a);
    let mut m = vec![0; inp.n_countries()];
    for (k, &a) in acc.pop.iter().enumerate() {
        m[inp.country_of(inp.pops.province[k] as usize)] += money(a);
    }
    for (e, &a) in acc.enterprise.iter().enumerate() {
        m[inp.country_of(inp.enterprises.province[e] as usize)] += money(a);
    }
    for (i, &a) in acc.market.iter().enumerate() {
        m[inp.country_of(i)] += money(a);
    }
    for (c, m) in m.iter_mut().enumerate() {
        *m += money(acc.rebate[c]) + money(acc.dividend[c]) + money(acc.government[c]);
    }
    m
}

/// Pop income of country 0 last tick.
fn income_0(w: &EconWorld) -> f64 {
    let inp = w.inputs();
    (0..inp.n_pops())
        .filter(|&k| inp.country_of(inp.pops.province[k] as usize) == 0)
        .map(|k| w.income[k])
        .sum()
}

/// Real output of each country in `w` over `twin`'s: each enterprise's output ratio weighted by
/// its base value added.
fn real_output(w: &EconWorld, twin: &EconWorld) -> Vec<f64> {
    let inp = w.inputs();
    let ent = &inp.enterprises;
    let (mut num, mut den) = (vec![0.0; inp.n_countries()], vec![0.0; inp.n_countries()]);
    for e in 0..inp.n_enterprises() {
        if twin.output[e] > 0.0 {
            let c = inp.country_of(ent.province[e] as usize);
            num[c] += ent.va0[e] * w.output[e] / twin.output[e];
            den[c] += ent.va0[e];
        }
    }
    num.iter().zip(&den).map(|(n, d)| n / d).collect()
}

/// Log consumer price level of country 0 over country 1's: buyer prices weighted by the final
/// demand shares, one province per country.
fn ln_relative_price(w: &EconWorld, omega: &[f64]) -> f64 {
    let ng = omega.len();
    let level = |i: usize| -> f64 {
        (0..ng)
            .map(|g| omega[g] * w.price_index[i * ng + g].ln())
            .sum()
    };
    level(0) - level(1)
}

#[derive(Debug)]
struct Hume {
    /// The gap at its largest magnitude, and the tick.
    peak: f64,
    peak_tick: usize,
    /// Ticks from the peak until the gap is at most half of it for the rest of the run.
    half_life: Option<usize>,
    /// Sign changes of the gap after its peak.
    sign_changes: usize,
    /// Lowest real output over the twin's, per country.
    min_output: Vec<f64>,
    /// Change in country 0's log price level over country 1's at the end, against the twin.
    relative_price: f64,
    /// The gap at the last tick.
    last: f64,
}

fn hume(
    inputs: &EconInputs,
    trade: &TradeParams,
    omega: &[f64],
    anchor: Option<PriceAnchor>,
) -> Hume {
    let barrier = [Shock::Ntb {
        exporter: 0,
        importer: 1,
        factor: NTB,
    }];
    let (mut s, mut t) = (
        sim(inputs, trade, &barrier, anchor),
        sim(inputs, trade, &[], anchor),
    );
    let (mut ms, mut mt) = (country_money(s.world()), country_money(t.world()));
    let mut base_income = None;
    let mut gap = Vec::with_capacity(TICKS as usize);
    let mut min_output = vec![f64::INFINITY; 2];
    for _ in 0..TICKS {
        s.step().unwrap_or_else(|v| panic!("{v}"));
        t.step().unwrap_or_else(|v| panic!("{v}"));
        let (ws, wt) = (s.world(), t.world());
        let y0 = *base_income.get_or_insert_with(|| income_0(wt));
        let (ns, nt) = (country_money(ws), country_money(wt));
        gap.push(to_numeraire_wide((ns[0] - ms[0]) - (nt[0] - mt[0])) / y0);
        (ms, mt) = (ns, nt);
        for (m, r) in min_output.iter_mut().zip(real_output(ws, wt)) {
            *m = m.min(r);
        }
    }
    let peak_tick = (0..gap.len())
        .max_by(|&a, &b| gap[a].abs().total_cmp(&gap[b].abs()))
        .unwrap();
    let peak = gap[peak_tick];
    let half_life = match (peak_tick..gap.len())
        .rev()
        .find(|&i| gap[i].abs() > peak.abs() / 2.0)
    {
        Some(i) if i + 1 < gap.len() => Some(i + 1 - peak_tick),
        _ => None,
    };
    let mut sign_changes = 0;
    let mut sign = peak.signum();
    for (i, &x) in gap[peak_tick..].iter().enumerate() {
        if x.abs() >= SIGN_FLOOR * peak.abs() && x.signum() != sign {
            sign_changes += 1;
            sign = x.signum();
            eprintln!("SIGN at tick {} gap {x:.3e}", i + peak_tick);
        }
    }
    let mut stock = 0.0;
    let st: Vec<String> = gap
        .iter()
        .enumerate()
        .filter_map(|(i, g)| {
            stock += g;
            (i < 40 || i % 60 == 0).then(|| format!("{i}:{stock:.4e}"))
        })
        .collect();
    eprintln!("STOCK {}", st.join(" "));
    Hume {
        peak,
        peak_tick,
        half_life,
        sign_changes,
        min_output,
        relative_price: ln_relative_price(s.world(), omega) - ln_relative_price(t.world(), omega),
        last: *gap.last().unwrap(),
    }
}

#[test]
fn z13_a_deficit_closes_by_relative_price_levels() {
    let toy = two_islands();
    let (inputs, trade) = calibrated(&toy);
    let off = hume(&inputs, &trade, &toy.omega, None);
    eprintln!("Z13 anchor off: {off:?}");
    let e3 = PriceAnchor {
        e3: true,
        ..PriceAnchor::default()
    };
    let h = hume(&inputs, &trade, &toy.omega, Some(e3));
    eprintln!("Z13 E3 package: {h:?}");
    assert!(
        h.peak < 0.0,
        "country 0 gap peaks at {} (tick {})",
        h.peak,
        h.peak_tick
    );
    assert!(
        h.half_life.is_some(),
        "gap never stays below half its peak: {h:?}"
    );
    assert!(
        h.sign_changes <= 1,
        "{} sign changes after the peak",
        h.sign_changes
    );
    for (c, &m) in h.min_output.iter().enumerate() {
        assert!(m > OUTPUT_FLOOR, "country {c} real output fell to {m}");
    }
    assert!(
        h.relative_price < 0.0,
        "relative price level moved {}",
        h.relative_price
    );
}

#[test]
fn z13_spike_kappa_e() {
    let toy = two_islands();
    let (inputs, trade) = calibrated(&toy);
    let ks: Vec<f64> = std::env::var("KE")
        .unwrap_or("0,0.05,0.2,-0.05,-0.2".into())
        .split(',')
        .map(|s| s.parse().unwrap())
        .collect();
    for ke in ks {
        let e3 = PriceAnchor {
            e3: true,
            kappa_e: ke,
            ..PriceAnchor::default()
        };
        let h = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            hume(&inputs, &trade, &toy.omega, Some(e3))
        }));
        eprintln!("SPIKE kappa_e {ke}: {h:?}");
    }
}

#[test]
fn z13_spike_frictionless() {
    let toy = two_islands();
    let (inputs, trade) = calibrated(&toy);
    let barrier = [Shock::Ntb {
        exporter: 0,
        importer: 1,
        factor: NTB,
    }];
    let e3 = Some(PriceAnchor {
        e3: true,
        ..PriceAnchor::default()
    });
    let free = |shocks: &[Shock]| {
        let mut inp = inputs.clone();
        shock::apply(&mut inp, shocks, &trade);
        let tr = shock::trade_params(&inp, trade.clone());
        let params = EconParams {
            drift: false,
            frictionless: true,
            ..EconParams::default()
        };
        Sim::new(EconWorld::new(Arc::new(inp), params, tr), schedule(), SEED)
    };
    let (mut fs, mut ft) = (free(&barrier), free(&[]));
    let (mut s, mut t) = (
        sim(&inputs, &trade, &barrier, e3),
        sim(&inputs, &trade, &[], e3),
    );
    let mut min_vs_free = vec![f64::INFINITY; 2];
    for tick in 0..TICKS {
        for x in [&mut fs, &mut ft, &mut s, &mut t] {
            x.step().unwrap_or_else(|v| panic!("{v}"));
        }
        let r = real_output(s.world(), fs.world());
        for (m, r) in min_vs_free.iter_mut().zip(&r) {
            *m = m.min(*r);
        }
        if tick < 12 || tick % 120 == 0 {
            eprintln!(
                "SPIKEF {tick} free/twin {:?} frictions/free {:?} frictions/twin {:?}",
                real_output(fs.world(), ft.world()),
                r,
                real_output(s.world(), t.world())
            );
        }
    }
    eprintln!("SPIKEF min frictions/free {min_vs_free:?}");
}

#[test]
fn z13_spike_labour() {
    let toy = two_islands();
    let (inputs, trade) = calibrated(&toy);
    let barrier = [Shock::Ntb {
        exporter: 0,
        importer: 1,
        factor: NTB,
    }];
    let e3 = Some(PriceAnchor {
        e3: true,
        ..PriceAnchor::default()
    });
    let (mut s, mut t) = (
        sim(&inputs, &trade, &barrier, e3),
        sim(&inputs, &trade, &[], e3),
    );
    for tick in 0..TICKS {
        s.step().unwrap();
        t.step().unwrap();
        if tick < 16 || tick % 120 == 0 {
            let (ws, wt) = (s.world(), t.world());
            let inp = ws.inputs();
            let ng = inp.n_goods();
            let emp = |w: &EconWorld, i: usize| -> f64 {
                ws.layout()
                    .enterprises(i)
                    .map(|e| w.employment[e])
                    .sum::<f64>()
            };
            let ent: Vec<String> = (0..inp.n_enterprises())
                .map(|e| {
                    format!(
                        "e{e}(p{} g{}) L {:.4} q {:.4} pr {:.4}",
                        inp.enterprises.province[e],
                        inp.enterprises.good[e],
                        ws.employment[e] / wt.employment[e],
                        ws.output[e] / wt.output[e],
                        ws.markets.price[inp.enterprises.province[e] as usize * ng
                            + usize::from(inp.enterprises.good[e])]
                            / wt.markets.price[inp.enterprises.province[e] as usize * ng
                                + usize::from(inp.enterprises.good[e])]
                    )
                })
                .collect();
            eprintln!(
                "SPIKEL {tick} wage {:.4} {:.4} emp/supply s {:.4} {:.4} t {:.4} {:.4} | {}",
                ws.wage[0] / wt.wage[0],
                ws.wage[1] / wt.wage[1],
                emp(ws, 0) / ws.layout().labour_supply[0],
                emp(ws, 1) / ws.layout().labour_supply[1],
                emp(wt, 0) / wt.layout().labour_supply[0],
                emp(wt, 1) / wt.layout().labour_supply[1],
                ent.join("; ")
            );
        }
    }
}

#[test]
fn z13_spike_free_long() {
    let toy = two_islands();
    let (inputs, trade) = calibrated(&toy);
    let barrier = [Shock::Ntb {
        exporter: 0,
        importer: 1,
        factor: NTB,
    }];
    let free = |shocks: &[Shock]| {
        let mut inp = inputs.clone();
        shock::apply(&mut inp, shocks, &trade);
        let tr = shock::trade_params(&inp, trade.clone());
        let params = EconParams {
            drift: false,
            frictionless: true,
            ..EconParams::default()
        };
        Sim::new(EconWorld::new(Arc::new(inp), params, tr), schedule(), SEED)
    };
    let (mut s, mut t) = (free(&barrier), free(&[]));
    for tick in 0..6000 {
        s.step().unwrap();
        t.step().unwrap();
        if tick % 300 == 0 || tick == 5999 {
            let (ws, wt) = (s.world(), t.world());
            let emp = |w: &EconWorld, i: usize| -> f64 {
                ws.layout()
                    .enterprises(i)
                    .map(|e| w.employment[e])
                    .sum::<f64>()
            };
            eprintln!(
                "SPIKEFL {tick} wage {:.4} {:.4} emp/supply {:.4} {:.4} out {:?}",
                ws.wage[0] / wt.wage[0],
                ws.wage[1] / wt.wage[1],
                emp(ws, 0) / ws.layout().labour_supply[0],
                emp(ws, 1) / ws.layout().labour_supply[1],
                real_output(ws, wt)
            );
        }
    }
}

#[test]
fn z13_spike_fixture() {
    let (inputs, trade) =
        zoo::steady_state(ceteris_econ::fixture::small_world(), TradeParams::default());
    let nc = inputs.n_countries();
    let income = |w: &EconWorld| -> Vec<f64> {
        let inp = w.inputs();
        let mut y = vec![0.0; inp.n_countries()];
        for k in 0..inp.n_pops() {
            y[inp.country_of(inp.pops.province[k] as usize)] += w.income[k];
        }
        y
    };
    for (name, shocks) in [
        (
            "ntb3 0->1",
            vec![Shock::Ntb {
                exporter: 0,
                importer: 1,
                factor: 3.0,
            }],
        ),
        (
            "border x10",
            vec![Shock::Border {
                factor: 10.0,
                good: None,
            }],
        ),
    ] {
        for ke in [0.0, 0.05] {
            let e3 = Some(PriceAnchor {
                e3: true,
                kappa_e: ke,
                ..PriceAnchor::default()
            });
            let (mut s, mut t) = (
                sim(&inputs, &trade, &shocks, e3),
                sim(&inputs, &trade, &[], e3),
            );
            let (mut ms, mut mt) = (country_money(s.world()), country_money(t.world()));
            let mut y0 = None;
            let mut win = vec![0.0f64; nc];
            let mut cum = vec![0.0f64; nc];
            let mut minout = vec![f64::INFINITY; nc];
            let mut ok = true;
            for tick in 0..TICKS {
                if let Err(v) = s.step() {
                    eprintln!("FIX {name} ke {ke} stops at {tick}: {v}");
                    ok = false;
                    break;
                }
                t.step().unwrap();
                let (ws, wt) = (s.world(), t.world());
                let y = y0.get_or_insert_with(|| income(wt)).clone();
                let (ns, nt) = (country_money(ws), country_money(wt));
                for c in 0..nc {
                    let g = to_numeraire_wide((ns[c] - ms[c]) - (nt[c] - mt[c])) / y[c];
                    win[c] = win[c].max(g.abs());
                    cum[c] += g;
                }
                (ms, mt) = (ns, nt);
                for (m, r) in minout.iter_mut().zip(real_output(ws, wt)) {
                    *m = m.min(r);
                }
                if (tick + 1) % 120 == 0 {
                    let w: Vec<String> = win.iter().map(|x| format!("{x:.1e}")).collect();
                    let c: Vec<String> = cum.iter().map(|x| format!("{x:.3}")).collect();
                    eprintln!(
                        "FIX {name} ke {ke} t{} max|gap| {} cum {} minout {:?}",
                        tick + 1,
                        w.join(" "),
                        c.join(" "),
                        minout
                            .iter()
                            .map(|x| (x * 1e4).round() / 1e4)
                            .collect::<Vec<_>>()
                    );
                    win = vec![0.0; nc];
                }
            }
            let _ = ok;
        }
    }
}
