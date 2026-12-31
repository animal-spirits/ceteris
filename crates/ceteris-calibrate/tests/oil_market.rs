#![allow(clippy::disallowed_methods)] // tests are not hashed
//! What a loss of oil, too much of it and a need for more do to its price (RFC 0712), beside the same run without them, with the
//! sections of the P5b gate and `section.oil_market`. The limits are the RFC's. Needs `CETERIS_PACK` set to a calibrated pack; run
//! with `--release --ignored --nocapture`, ten minutes for all 13 shocks; `MEMBERS` picks some of them ("3,10").

#[path = "common/data.rs"]
mod data;

use std::sync::Arc;

use ceteris_calibrate::benchmark;
use ceteris_calibrate::policy_shock::{self, BANKS, SECTIONS};
use ceteris_core::sim::Sim;
use ceteris_econ::ensemble::member_sim;
use ceteris_econ::fixture::united_states_banks;
use ceteris_econ::sections::switch;
use ceteris_econ::systems::price_levels;
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_run::ensemble::register_priors;

/// The names of oil among the ten goods and the fifty.
const OIL: [&str; 2] = ["Crude oil, gas and refined fuels", "Crude oil and gas"];
/// Months before a shock, and those that it lasts.
const CALM: usize = 36;
const LASTS: usize = 6;
/// Months of the loss after which the world's output is read, which last as long as the record's.
const YEAR: usize = 12;
/// By how much the price moves for each log unit of oil that lacks: 1 over the most and the least that use and fields answer
/// together, 0.35 + 0.15 (Baumeister and Hamilton 2019) and 0.18 + 0.02 (Inoue and Kilian 2020, Newell and Prest 2019).
const MOVES: std::ops::RangeInclusive<f64> = 2.0..=5.0;
/// Months from the start by which the price has moved most, and by which less than a quarter of that is left.
const HIGHEST_BY: usize = 8;
const GONE_BY: usize = 18;
/// Log units of the world's output that are gone a year after the start for each one of the price, at most.
const OUTPUT_LOST: f64 = 0.1;

/// A shock, the member it hits, and the months that it lasts.
type Case = (u64, Shock, usize);

#[derive(Clone, Copy, Debug)]
enum Shock {
    /// Every field makes this many log units more.
    Made(f64),
    /// Everyone needs this many log units more for the same work.
    Needed(f64),
}

impl Shock {
    /// Starts the shock, or ends it.
    fn turn(self, w: &mut EconWorld, on: bool) {
        let sign = if on { 1.0 } else { -1.0 };
        match self {
            Self::Made(x) => w.scale_fields((sign * x).exp()),
            Self::Needed(x) => w.need_fuel(sign * x),
        }
    }

    /// Log units of oil that lack.
    fn lacks(self) -> f64 {
        match self {
            Self::Made(x) => -x,
            Self::Needed(x) => x,
        }
    }
}

/// A month's price of oil over the United States' prices, stocks of oil, output of the world, and oil used and made, in logs.
type Month = [f64; 5];

fn read(w: &EconWorld, oil: usize, usa: usize) -> Month {
    let inputs = w.inputs();
    let ng = inputs.n_goods();
    let rates = w.currencies.as_ref().expect("a section of the gate");
    let rate = |c: usize| rates.e[rates.of_country[c] as usize];
    let (mut value, mut made, mut output) = (0.0, 0.0, 0.0);
    for (e, &y) in w.output.iter().enumerate() {
        output += w.layout().a_va[e] * y;
        if usize::from(inputs.enterprises.good[e]) == oil {
            let i = inputs.enterprises.province[e] as usize;
            made += y;
            value += y * w.markets.price[i * ng + oil] * rate(inputs.country_of(i)) / rate(usa);
        }
    }
    let sum = |v: &[f64]| v.iter().skip(oil).step_by(ng).sum::<f64>().ln();
    [
        (value / made / price_levels(w)[usa]).ln(),
        sum(&w.markets.inventory),
        output.ln(),
        w.ledger.destroyed(oil).ln(),
        sum(&w.markets.supply),
    ]
}

fn start(inputs: &Arc<EconInputs>, member: u64, more: &[&str]) -> Sim<EconWorld> {
    let base = (EconParams::default(), policy_shock::trade_params(inputs));
    let mut sim = member_sim(inputs, &base, &register_priors(), member).unwrap();
    let on = SECTIONS.iter().chain(&BANKS).chain(more);
    for s in on.chain(&["section.fuel_saving", "section.oil_market"]) {
        switch(sim.world_mut(), s, 1.0).unwrap();
    }
    sim
}

fn run(
    mut sim: Sim<EconWorld>,
    [oil, usa]: [usize; 2],
    months: usize,
    shock: Option<(Shock, usize)>,
) -> Vec<Month> {
    (0..months)
        .map(|month| {
            if let Some((s, _)) = shock.filter(|(_, lasts)| month == CALM || month == CALM + lasts)
            {
                s.turn(sim.world_mut(), month == CALM);
            }
            sim.step().unwrap_or_else(|e| panic!("month {month}: {e}"));
            read(sim.world(), oil, usa)
        })
        .collect()
}

/// The CI pack's world with banks, the place of oil among its goods and of the United States among its countries.
fn setting() -> Option<(Arc<EconInputs>, [usize; 2])> {
    let dir = data::dir("CETERIS_PACK", "a calibrated pack")?;
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let mut inputs = EconInputs::from_pack(&graph, &dir).unwrap();
    if inputs.banks.is_none() {
        let banks = vec![Some(united_states_banks()); inputs.n_countries()];
        inputs.banks = Some(Arc::new(banks));
    }
    let names = &inputs.goods.name;
    let oil = names
        .iter()
        .position(|g| OIL.contains(&g.as_str()))
        .unwrap();
    let codes = benchmark::codes(&dir).unwrap();
    let usa = codes.iter().position(|c| c == "USA").unwrap();
    Some((Arc::new(inputs), [oil, usa]))
}

#[test]
#[ignore = "report: minutes"]
fn oil_moves_its_price_as_in_the_record() {
    let Some((inputs, places)) = setting() else {
        return;
    };
    let (less, more) = (
        |x: f64| Shock::Made((1.0 - x).ln()),
        |x: f64| Shock::Made((1.0 + x).ln()),
    );
    let shocks: [Case; 13] = [
        (0, less(0.08), LASTS),
        (1, less(0.05), LASTS),
        (2, more(0.05), LASTS),
        (3, Shock::Needed(1.04f64.ln()), LASTS),
        (4, less(0.06), LASTS),
        (5, more(0.06), LASTS),
        (6, Shock::Needed(1.05f64.ln()), LASTS),
        (7, less(0.05), YEAR),
        (8, less(0.07), LASTS),
        (9, more(0.07), LASTS),
        (10, Shock::Needed(1.06f64.ln()), LASTS),
        (11, Shock::Needed(1.03f64.ln()), LASTS),
        (12, less(0.04), YEAR),
    ];
    let months = CALM + 60;
    let mut missed = Vec::new();
    let only = std::env::var("MEMBERS").ok();
    let asked = |m: u64| {
        only.as_ref()
            .is_none_or(|o| o.split(',').any(|x| x == m.to_string()))
    };
    for (member, shock, lasts) in shocks.into_iter().filter(|x| asked(x.0)) {
        // the first to start measures the member's stable gains for both
        let start = [None, Some((shock, lasts))].map(|s| (start(&inputs, member, &[]), s));
        let [calm, hit] = std::thread::scope(|s| {
            let runs = start.map(|(sim, shock)| s.spawn(move || run(sim, places, months, shock)));
            runs.map(|r| r.join().unwrap())
        });
        let beside = |month: usize| -> Month {
            let at = CALM + month - 1;
            std::array::from_fn(|k| hit[at][k] - calm[at][k])
        };
        let lacks = shock.lacks();
        let price = |month: usize| beside(month)[0] / lacks;
        let highest = (1..=GONE_BY)
            .max_by(|&a, &b| price(a).total_cmp(&price(b)))
            .unwrap();
        // while the shock lasts, but for its first month, which stocks bear
        let held = (2..=lasts).map(price).sum::<f64>() / (lasts - 1) as f64;
        let output = beside(YEAR)[2] / beside(highest)[0];
        eprintln!(
            "member {member}, {shock:?} for {lasts} months: the price moves by {:.2} for each 1 that lacks in month {highest}, {held:.2} on average while it lasts, {:.2} a year after its end; output by {output:.3} of it after a year",
            price(highest),
            price(GONE_BY + lasts - LASTS)
        );
        for month in (1..=12).chain([15, 18, 24, 36, 60]) {
            let [p, s, y, d, q] = beside(month).map(|x| 100.0 * x);
            eprintln!(
                "  month {month}: price {p:.1}%, stocks {s:.1}%, output {y:.2}%, used {d:.1}%, made {q:.1}%"
            );
        }
        let met = MOVES.contains(&price(highest))
            && MOVES.contains(&held)
            && highest <= HIGHEST_BY + lasts - LASTS
            && price(GONE_BY + lasts - LASTS).abs() < price(highest) / 4.0
            && (lasts < YEAR || (-OUTPUT_LOST..=0.0).contains(&output));
        missed.extend((!met).then_some(member));
    }
    assert!(missed.is_empty(), "members {missed:?}");
}

/// Over 40 years the price of oil stays with other prices, in a world that stands still and in one that grows. The second misses until
/// fields are opened for what the world comes to need (#2031): need falls behind growth as fuel is saved, and fields don't.
#[test]
#[ignore = "report: minutes"]
fn oil_keeps_its_price_in_the_long_run() {
    let Some((inputs, places)) = setting() else {
        return;
    };
    let still: &[&str] = &[];
    let start = [still, &["section.growth"]].map(|more| start(&inputs, 0, more));
    let runs = std::thread::scope(|s| {
        let runs = start.map(|sim| s.spawn(move || run(sim, places, 480, None)));
        runs.map(|r| r.join().unwrap())
    });
    let drift = runs.map(|r| {
        let years: Vec<f64> = r
            .chunks(12)
            .map(|y| y.iter().map(|m| m[0]).sum::<f64>() / 12.0)
            .collect();
        eprintln!("{:.3?}", years.iter().step_by(4).collect::<Vec<_>>());
        100.0 * (years[39] - years[9]) / 30.0
    });
    eprintln!("the price of oil over others: {drift:.3?}% a year");
    assert!(drift.iter().all(|d| d.abs() < 0.5));
}
