#![allow(clippy::disallowed_methods)] // spike, not for merge
//! #1201 spike: Z13 (T1) trough of country 1 under the E3 package against the wage rule's
//! speed kappa_w (P39), its downward rigidity delta_w (P40), the employment speed eta (P41) and
//! the wage floor (ADRs 0566 to 0568). Two islands, ntb x3 on country 0's exports, beside an
//! unshocked twin, as `claude/1164-b1-spike` zoo_dynamics.rs. Run with `--release --nocapture`.

#[path = "common/zoo.rs"]
mod zoo;

use std::sync::Arc;

use ceteris_calibrate::shock::{self, Shock};
use ceteris_core::sim::Sim;
use ceteris_econ::systems::{SEED, schedule};
use ceteris_econ::world::to_numeraire_wide;
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_trade::{PriceAnchor, TradeParams};
use zoo::{calibrated, two_islands};

const TICKS: u32 = 1_200;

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

/// Province `i`'s wage floor at its current consumer prices, as e1_labour computes it with the
/// drift off.
fn floor(w: &EconWorld, i: usize) -> f64 {
    let lay = w.layout();
    let ng = w.inputs().n_goods();
    let a = &lay.index_weights[i * ng..(i + 1) * ng];
    let p = &w.price_index[i * ng..(i + 1) * ng];
    let (n, d) = a
        .iter()
        .zip(p)
        .filter(|(_, p)| p.is_finite())
        .fold((0.0, 0.0), |(n, d), (&a, &p)| (n + a * p, d + a));
    lay.wage_floor[i] * n / d
}

#[derive(Debug)]
struct Trough {
    kappa_w: f64,
    delta_w: f64,
    eta: f64,
    min_output: f64,
    min_tick: usize,
    at_11: f64,
    end_output: f64,
    floor_first: Option<usize>,
    floor_ticks: usize,
    ticks_below_095: usize,
    min_output_0: f64,
    gap_peak: f64,
    half_life: Option<usize>,
    sign_changes: usize,
}

fn run(inputs: &EconInputs, trade: &TradeParams, p: &EconParams) -> Trough {
    let barrier = [Shock::Ntb {
        exporter: 0,
        importer: 1,
        factor: 3.0,
    }];
    let (mut s, mut t) = (sim(inputs, trade, &barrier, p), sim(inputs, trade, &[], p));
    let mut out = Trough {
        kappa_w: p.kappa_w,
        delta_w: p.delta_w,
        eta: p.eta,
        min_output: f64::INFINITY,
        min_tick: 0,
        at_11: 0.0,
        end_output: 0.0,
        floor_first: None,
        floor_ticks: 0,
        ticks_below_095: 0,
        min_output_0: f64::INFINITY,
        gap_peak: 0.0,
        half_life: None,
        sign_changes: 0,
    };
    let (mut ms, mut mt) = (country_money(s.world()), country_money(t.world()));
    let mut y0 = None;
    let mut gap = Vec::new();
    for k in 0..TICKS as usize {
        s.step().unwrap_or_else(|v| panic!("{v}"));
        t.step().unwrap_or_else(|v| panic!("{v}"));
        let (ws, wt) = (s.world(), t.world());
        let base = *y0.get_or_insert_with(|| income_0(wt));
        let (ns, nt) = (country_money(ws), country_money(wt));
        gap.push(to_numeraire_wide((ns[0] - ms[0]) - (nt[0] - mt[0])) / base);
        (ms, mt) = (ns, nt);
        out.min_output_0 = out.min_output_0.min(real_output(ws, wt)[0]);
        let y = real_output(ws, wt)[1];
        if y < out.min_output {
            (out.min_output, out.min_tick) = (y, k);
        }
        if y <= 0.95 {
            out.ticks_below_095 += 1;
        }
        if k == 11 {
            out.at_11 = y;
        }
        if ws.wage[1] <= floor(ws, 1) * (1.0 + 1e-9) {
            out.floor_first.get_or_insert(k);
            out.floor_ticks += 1;
        }
        out.end_output = y;
    }
    let peak_tick = (0..gap.len())
        .max_by(|&a, &b| gap[a].abs().total_cmp(&gap[b].abs()))
        .unwrap();
    let peak = gap[peak_tick];
    out.gap_peak = peak;
    out.half_life = match (peak_tick..gap.len())
        .rev()
        .find(|&i| gap[i].abs() > peak.abs() / 2.0)
    {
        Some(i) if i + 1 < gap.len() => Some(i + 1 - peak_tick),
        _ => None,
    };
    let mut sign = peak.signum();
    for &x in &gap[peak_tick..] {
        if x.abs() >= 1e-3 * peak.abs() && x.signum() != sign {
            out.sign_changes += 1;
            sign = x.signum();
        }
    }
    out
}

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

fn income_0(w: &EconWorld) -> f64 {
    let inp = w.inputs();
    (0..inp.n_pops())
        .filter(|&k| inp.country_of(inp.pops.province[k] as usize) == 0)
        .map(|k| w.income[k])
        .sum()
}

fn grid(var: &str, default: &str) -> Vec<f64> {
    std::env::var(var)
        .unwrap_or(default.into())
        .split(',')
        .map(|s| s.parse().unwrap())
        .collect()
}

#[test]
fn z13_spike_wage_speed() {
    let toy = two_islands();
    let (inputs, trade) = calibrated(&toy);
    for &kappa_w in &grid("KW", "0.05,0.1,0.2,0.4,0.8") {
        for &delta_w in &grid("DW", "0.5,0") {
            for &eta in &grid("ETA", "0.3") {
                let p = EconParams {
                    drift: false,
                    kappa_w,
                    delta_w,
                    eta,
                    ..EconParams::default()
                };
                eprintln!("SPIKE {:?}", run(&inputs, &trade, &p));
            }
        }
    }
}
