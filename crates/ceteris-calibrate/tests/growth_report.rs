#![allow(clippy::disallowed_methods)] // tests are not hashed
//! A world that grows (RFC 0681) beside one that stands still, with the sections of the rate-rise test and banks: what is made per
//! worker rises at P323, and the United States' prices and interest rate stay where they are without growth. Needs `CETERIS_PACK`
//! set to a calibrated pack; run with `--release`. The ignored report is the RFC's: 100 years and four members of the ensemble.

#[path = "common/data.rs"]
mod data;

use std::sync::Arc;

use ceteris_calibrate::benchmark;
use ceteris_calibrate::policy_shock::{self, BANKS, SECTIONS};
use ceteris_core::sim::Sim;
use ceteris_econ::ensemble::member_sim;
use ceteris_econ::fixture::united_states_banks;
use ceteris_econ::growth::YEARLY;
use ceteris_econ::sections::switch;
use ceteris_econ::systems::price_levels;
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_run::ensemble::register_priors;

/// Ends of years of one run: the world's real value added per worker in logs, the United States' price level in logs and its
/// interest rate, percent.
struct Path {
    made: Vec<f64>,
    price: Vec<f64>,
    rate: Vec<f64>,
}

fn world(inputs: &Arc<EconInputs>, member: u64, grows: bool) -> Sim<EconWorld> {
    let base = (EconParams::default(), policy_shock::trade_params(inputs));
    let mut sim = member_sim(inputs, &base, &register_priors(), member).unwrap();
    let growth = ["section.growth"];
    let growth = growth.iter().filter(|_| grows);
    for s in growth.chain(&SECTIONS).chain(&BANKS) {
        switch(sim.world_mut(), s, 1.0).unwrap();
    }
    sim
}

fn run(mut sim: Sim<EconWorld>, usa: usize, years: usize) -> Path {
    let mut path = Path {
        made: Vec::new(),
        price: Vec::new(),
        rate: Vec::new(),
    };
    for month in 1..=12 * years {
        sim.step().unwrap_or_else(|e| {
            panic!(
                "growth {}, month {month}: {e}",
                sim.world().growth.is_some()
            )
        });
        if month % 12 == 0 {
            let w = sim.world();
            let made = w.output.iter().zip(&w.layout().a_va).map(|(y, a)| a * y);
            let workers: f64 = w.employment.iter().sum();
            path.made.push((made.sum::<f64>() / workers).ln());
            path.price.push(price_levels(w)[usa].ln());
            path.rate
                .push(100.0 * w.monetary.as_ref().expect("a gate section").rates[usa]);
        }
    }
    path
}

/// Runs members `seeds` over `years` with growth and without, and holds the years from `from` on to the RFC's criteria.
fn compare(seeds: &[u64], years: usize, from: usize) {
    let Some(dir) = data::dir("CETERIS_PACK", "a calibrated pack") else {
        return;
    };
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let mut inputs = EconInputs::from_pack(&graph, &dir).unwrap();
    if inputs.banks.is_none() {
        let banks = vec![Some(united_states_banks()); inputs.n_countries()];
        inputs.banks = Some(Arc::new(banks));
    }
    let usa = benchmark::codes(&dir).unwrap();
    let usa = usa.iter().position(|c| c == "USA").unwrap();
    let inputs = Arc::new(inputs);
    // one member at a time, as a century of two worlds takes a few GB
    let mut missed = Vec::new();
    for &seed in seeds {
        let inputs = &inputs;
        // the first to start measures the member's stable gains for both
        let start = [false, true].map(|grows| world(inputs, seed, grows));
        let paths = std::thread::scope(|s| {
            let runs = start.map(|sim| s.spawn(move || run(sim, usa, years)));
            runs.map(|r| r.join().unwrap())
        });
        let [still, grown] = paths;
        let a_year = |x: &[f64]| 100.0 * (x[years - 1] - x[from - 1]) / (years - from) as f64;
        let mean = |x: &[f64]| x[from..].iter().sum::<f64>() / (years - from) as f64;
        let pace = a_year(&grown.made);
        let inflation = [&grown, &still].map(|p| a_year(&p.price));
        let rate = [&grown, &still].map(|p| mean(&p.rate));
        eprintln!(
            "member {seed}, years {from} to {years}: per worker {pace:.3}% a year ({:.3} without growth), United States' prices {inflation:.3?}% and rate {rate:.2?}% with and without",
            a_year(&still.made)
        );
        // interest rates rise with growth, by no more than it (Holston, Laubach and Williams 2017)
        let dearer = rate[0] - rate[1];
        let met = (pace - 100.0 * YEARLY).abs() < 0.1
            && (inflation[0] - inflation[1]).abs() < 0.3
            && (0.0..100.0 * YEARLY).contains(&dearer);
        missed.extend((!met).then_some(seed));
    }
    assert!(missed.is_empty(), "members {missed:?}");
}

#[test]
fn a_growing_world_keeps_its_targets() {
    compare(&[0], 40, 30);
}

#[test]
#[ignore = "report: four members, 100 years, minutes"]
fn a_century_of_growth() {
    compare(&[0, 1, 2, 3], 100, 30);
}
