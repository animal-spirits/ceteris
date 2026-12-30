#![allow(clippy::disallowed_methods)] // tests are not hashed
//! What a disease as deadly as each of the five pandemics since 1918 costs the world's output, beside a run without it (RFCs 0669 and
//! 0697). Needs `CETERIS_PACK` set to a calibrated pack; run with `--release`.

#[path = "common/data.rs"]
mod data;

use std::sync::Arc;

use ceteris_calibrate::policy_shock;
use ceteris_core::rng::Seed;
use ceteris_core::sim::Sim;
use ceteris_econ::ensemble::member_sim;
use ceteris_econ::epidemic::{INCOME_2000, Outbreak, PAST, Setting};
use ceteris_econ::pop::N_AGE;
use ceteris_econ::sections::switch;
use ceteris_econ::systems::schedule;
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_run::ensemble::register_priors;

/// The dead of each pandemic of [`PAST`] per thousand people, and the least and most that the worst year may cost, percent of output.
const COSTS: [(u16, f64, [f64; 2]); 5] = [
    (1918, 21.0, [3.6, 8.9]),
    (1957, 0.38, [0.0, 1.5]),
    (1968, 0.29, [0.0, 1.5]),
    (2009, 0.042, [0.0, 0.5]),
    (2020, 2.31, [4.0, 8.0]),
];
/// Months before the disease and after it breaks out.
const BEFORE: usize = 12;
const AFTER: usize = 36;

fn made(w: &EconWorld) -> f64 {
    let made = w.output.iter().zip(&w.layout().a_va);
    made.map(|(y, a)| y * a).sum()
}

/// What the world makes each month from the outbreak on, with a disease that kills `toll` of its people.
fn run(start: EconWorld, disease: Option<(usize, f64)>) -> Vec<f64> {
    let mut sim = Sim::new(start, schedule(), Seed(0));
    for _ in 0..BEFORE {
        sim.step().unwrap();
    }
    if let Some((past, toll)) = disease {
        let w = sim.world_mut();
        let cohorts = &w.pop.as_ref().unwrap().1;
        let mut persons = vec![0.0; w.inputs().n_countries()];
        let mut risk = persons.clone();
        for p in 0..w.inputs().n_provinces() {
            let c = w.inputs().country_of(p);
            for a in 0..N_AGE {
                let n = cohorts.in_bands(p, a..a + 1) as f64;
                persons[c] += n;
                risk[c] += n * PAST[past].risk(a);
            }
        }
        for (r, n) in risk.iter_mut().zip(&persons) {
            *r /= n;
        }
        let at = Setting {
            persons: &persons,
            risk: &risk,
            income: INCOME_2000,
        };
        let largest = (0..persons.len()).max_by(|&a, &b| persons[a].total_cmp(&persons[b]));
        let disease = Outbreak::that_kills(past, toll, largest.unwrap(), at);
        w.epidemics.as_mut().unwrap().running.push(disease);
    }
    (0..AFTER)
        .map(|_| {
            sim.step().unwrap();
            made(sim.world())
        })
        .collect()
}

#[test]
fn pandemics_cost_what_they_did() {
    let Some(dir) = data::dir("CETERIS_PACK", "a calibrated pack") else {
        return;
    };
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let inputs = Arc::new(EconInputs::from_pack(&graph, &dir).unwrap());
    let base = (EconParams::default(), policy_shock::trade_params(&inputs));
    let mut start = member_sim(&inputs, &base, &register_priors(), 0).unwrap();
    for s in ["section.population", "section.epidemics"] {
        switch(start.world_mut(), s, 1.0).unwrap();
    }
    let start = start.world();
    let runs: Vec<Vec<f64>> = std::thread::scope(|s| {
        let diseases = (COSTS.iter().enumerate()).map(|(k, c)| Some((k, c.1 / 1000.0)));
        let runs: Vec<_> = (std::iter::once(None).chain(diseases))
            .map(|d| s.spawn(move || run(start.clone(), d)))
            .collect();
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    });
    let year = |x: &[f64]| x.iter().sum::<f64>();
    let mut met = true;
    for (&(began, _, [least, most]), run) in COSTS.iter().zip(&runs[1..]) {
        let costs: Vec<f64> = (run.chunks(12).zip(runs[0].chunks(12)))
            .map(|(x, y)| 100.0 * (1.0 - year(x) / year(y)))
            .collect();
        let twelve = run.windows(12).zip(runs[0].windows(12));
        let worst =
            (twelve.map(|(x, y)| 100.0 * (1.0 - year(x) / year(y)))).fold(f64::MIN, f64::max);
        eprintln!(
            "as {began}: {costs:.1?}% of the output of each year after it broke out and {worst:.1}% of the worst twelve months; {least} to {most} asked"
        );
        met &= (least..=most).contains(&worst);
    }
    assert!(met);
}
