#![allow(clippy::disallowed_methods)] // tests are not hashed
//! Toy zoo, dynamics: a [`ceteris_econ::toy::ToyWorld`] calibrated to its steady state and run
//! under the E3 package beside an unshocked twin.
//!
//! - Z13 Hume's price-specie flow (T1 of `reports/modelling-research-2026-11-11.md`; RFCs 0455
//!   and 0541): money fixed, a non-tariff barrier x3 on country 0's exports. T1's rules, fixed on
//!   2026-11-11: country 0 runs the deficit, the gap's half-life is measured, the gap changes
//!   sign at most once after its peak, and both countries' output stays above 0.95 of the twin.
//!   The test applies where the import demand elasticities sum above 1 (Marshall-Lerner), so
//!   the world is two countries of two provinces that both make every traded good; the two
//!   islands, each the sole origin of its good, cannot be graded (RFC 0541). Reported, not
//!   gated, until P39 and P40 are fitted.
//!
//! Run with `--release --nocapture`.

#[path = "common/zoo.rs"]
mod zoo;

use std::sync::Arc;

use ceteris_calibrate::shock::{self, Shock};
use ceteris_core::sim::Sim;
use ceteris_econ::systems::{SEED, schedule};
use ceteris_econ::world::to_numeraire_wide;
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_trade::{PriceAnchor, TradeParams};
use zoo::{calibrated, two_countries, two_islands};

const TICKS: usize = 1_200;
/// T1's output floor, relative to the twin.
const OUTPUT_FLOOR: f64 = 0.95;
/// T1's sign changes allowed after the peak: one overshoot.
const OVERSHOOTS: usize = 1;

fn sim(
    inputs: &EconInputs,
    trade: &TradeParams,
    shocks: &[Shock],
    p: &EconParams,
) -> Sim<EconWorld> {
    let mut inputs = inputs.clone();
    shock::apply(&mut inputs, shocks, trade);
    let trade = TradeParams {
        anchor: Some(PriceAnchor {
            e3: true,
            ..PriceAnchor::default()
        }),
        ..shock::trade_params(&inputs, trade.clone())
    };
    Sim::new(
        EconWorld::new(Arc::new(inputs), p.clone(), trade),
        schedule(),
        SEED,
    )
}

/// The starting values of the wage rule with the drift off.
fn starting() -> EconParams {
    EconParams {
        drift: false,
        ..EconParams::default()
    }
}

/// The sum of the two countries' import demand elasticities from substitution across origins
/// alone, `theta (1 - lambda)` of each good weighted by imports, `lambda` the import share. The
/// households' substitution across goods only adds to it, so above 1 Marshall-Lerner holds.
fn import_elasticity_sum(inputs: &EconInputs, trade: &TradeParams) -> f64 {
    let mut s = sim(inputs, trade, &[], &starting());
    s.run_until(12).unwrap();
    let w = s.world();
    let (nc, ng) = (inputs.n_countries(), inputs.n_goods());
    let value = w.scratch.flows.mean().pair_value;
    let at = |from: usize, to: usize, g: usize| value[(from * nc + to) * ng + g];
    (0..nc)
        .map(|to| {
            let (mut total, mut weighted) = (0.0, 0.0);
            for g in 0..inputs.goods.traded {
                let home = at(to, to, g);
                let imports: f64 = (0..nc).filter(|&c| c != to).map(|c| at(c, to, g)).sum();
                if imports > 0.0 {
                    total += imports;
                    weighted += imports * w.kernel().theta(g) * home / (home + imports);
                }
            }
            weighted / total
        })
        .sum()
}

/// Real output of each country over the twin's, base value added weights.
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

/// Money held in each country, minor units.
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

fn income_of(w: &EconWorld, country: usize) -> f64 {
    let inp = w.inputs();
    (0..inp.n_pops())
        .filter(|&k| inp.country_of(inp.pops.province[k] as usize) == country)
        .map(|k| w.income[k])
        .sum()
}

/// T1's readings: the gap is country 0's money gained a tick over the twin's, as a share of the
/// twin's first income.
struct Grade {
    peak: f64,
    peak_tick: usize,
    half_life: Option<usize>,
    /// Each run of one sign from the peak on: its extreme over the peak, and that tick.
    swings: Vec<(f64, usize)>,
    lowest_output: [(f64, usize); 2],
    end_output: Vec<f64>,
    /// Country 0's money lost or gained over the run, in the same units as the gap.
    money_moved: f64,
}

impl Grade {
    /// Each of T1's rules by name.
    fn rules(&self) -> [(&'static str, bool); 4] {
        [
            ("country 0 runs the deficit", self.peak < 0.0),
            ("half-life measured", self.half_life.is_some()),
            ("at most one overshoot", self.swings.len() - 1 <= OVERSHOOTS),
            (
                "output above 0.95",
                self.lowest_output.iter().all(|&(y, _)| y > OUTPUT_FLOOR),
            ),
        ]
    }
}

fn grade(inputs: &EconInputs, trade: &TradeParams, p: &EconParams) -> Grade {
    let barrier = [Shock::Ntb {
        exporter: 0,
        importer: 1,
        factor: 3.0,
    }];
    let (mut s, mut t) = (sim(inputs, trade, &barrier, p), sim(inputs, trade, &[], p));
    let (mut held_s, mut held_t) = (country_money(s.world()), country_money(t.world()));
    let mut base = None;
    let mut gap = Vec::with_capacity(TICKS);
    let mut lowest_output = [(f64::INFINITY, 0); 2];
    let mut end_output = Vec::new();
    for k in 0..TICKS {
        s.step().unwrap_or_else(|v| panic!("{v}"));
        t.step().unwrap_or_else(|v| panic!("{v}"));
        let (now_s, now_t) = (country_money(s.world()), country_money(t.world()));
        let income = *base.get_or_insert_with(|| income_of(t.world(), 0));
        let gained = (now_s[0] - held_s[0]) - (now_t[0] - held_t[0]);
        gap.push(to_numeraire_wide(gained) / income);
        (held_s, held_t) = (now_s, now_t);
        end_output = real_output(s.world(), t.world());
        for (low, &y) in lowest_output.iter_mut().zip(&end_output) {
            if y < low.0 {
                *low = (y, k);
            }
        }
    }
    let peak_tick = (0..TICKS)
        .max_by(|&a, &b| gap[a].abs().total_cmp(&gap[b].abs()))
        .unwrap();
    let peak = gap[peak_tick];
    let half_life = (peak_tick..TICKS)
        .rev()
        .find(|&i| gap[i].abs() > peak.abs() / 2.0)
        .filter(|&i| i + 1 < TICKS)
        .map(|i| i + 1 - peak_tick);
    // a sign counts from a thousandth of the peak
    let mut swings: Vec<(f64, usize)> = Vec::new();
    for (k, x) in gap.iter().map(|x| x / peak).enumerate().skip(peak_tick) {
        match swings.last_mut() {
            Some(last) if last.0.signum() == x.signum() => {
                if x.abs() > last.0.abs() {
                    *last = (x, k);
                }
            }
            _ if x.abs() >= 1e-3 => swings.push((x, k)),
            _ => {}
        }
    }
    Grade {
        peak,
        peak_tick,
        half_life,
        swings,
        lowest_output,
        end_output,
        money_moved: gap.iter().sum(),
    }
}

/// The world Z13 is graded on satisfies Marshall-Lerner from substitution across origins alone;
/// the two islands have none, which is why T1 could not be read there (RFC 0541).
#[test]
fn z13_world_satisfies_marshall_lerner_and_the_two_islands_do_not() {
    let (inputs, trade) = calibrated(&two_countries(0.0));
    let sum = import_elasticity_sum(&inputs, &trade);
    eprintln!("import demand elasticities sum to at least {sum:.3}");
    assert!(sum > 1.0, "{sum}");
    let (inputs, trade) = calibrated(&two_islands());
    assert_eq!(import_elasticity_sum(&inputs, &trade), 0.0);
}

/// Z13 on the Marshall-Lerner world at the starting P39 and P40 and at two faster downward wage
/// speeds inside their priors: T1's rules as fixed, reported until the fitted values exist.
#[test]
fn z13_price_specie_flow_is_reported() {
    let (inputs, trade) = calibrated(&two_countries(0.0));
    let start = starting();
    for (kappa_w, delta_w) in [(start.kappa_w, start.delta_w), (0.1, 0.0), (0.2, 0.5)] {
        let g = grade(
            &inputs,
            &trade,
            &EconParams {
                kappa_w,
                delta_w,
                ..start.clone()
            },
        );
        eprintln!(
            "kappa_w {kappa_w} delta_w {delta_w}: peak {:.5} of income at tick {}, half-life {:?} \
             ticks, money moved {:.4}, lowest output {:?}, output at the end {:?}",
            g.peak, g.peak_tick, g.half_life, g.money_moved, g.lowest_output, g.end_output
        );
        eprintln!("  swings (over the peak, tick): {:?}", g.swings);
        for (rule, met) in g.rules() {
            eprintln!("  {rule}: {}", if met { "met" } else { "not met" });
        }
    }
}
