//! Emissions on the CI pack (RFC 0680). It has no `econ_emissions` yet, so every source of every country gets 12 gigagrams a
//! year here: a month at the origin's activity emits one, whatever the country. The record is held against the full pack in
//! `decade_report.rs`.

use std::sync::Arc;

use ceteris_calibrate::benchmark;
use ceteris_core::rng::Seed;
use ceteris_core::sim::Sim;
use ceteris_econ::emissions::{BySource, N_SOURCES};
use ceteris_econ::systems::schedule;
use ceteris_econ::world::EconWorld;

#[path = "common/data.rs"]
mod data;

/// Over the first year each country's sources stay near what they emitted at the origin.
#[test]
fn the_first_year_emits_what_the_origin_did() {
    let Some(pack) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let plain = benchmark::world(&pack, &[], None).unwrap();
    let mut inputs = plain.inputs().clone();
    let nc = inputs.n_countries();
    inputs.emissions = Some(Arc::new(vec![[[12.0; 3]; N_SOURCES]; nc]));
    let with = EconWorld::new(
        Arc::new(inputs),
        plain.params().clone(),
        plain.trade().clone(),
    );
    let mut year = vec![BySource::default(); nc];
    let (mut a, mut b) = (
        Sim::new(plain, schedule(), Seed(1)),
        Sim::new(with, schedule(), Seed(1)),
    );
    for _ in 0..12 {
        a.step().expect("invariants hold");
        b.step().expect("invariants hold");
        for (sum, month) in year.iter_mut().zip(b.world().emissions().unwrap()) {
            for (s, gases) in month.iter().enumerate() {
                sum[s][0] += gases[0] / 12.0;
            }
        }
    }
    assert_eq!(a.world().digest(), b.world().digest());
    for s in 0..N_SOURCES {
        let mut of: Vec<f64> = year.iter().map(|c| c[s][0]).collect();
        of.sort_by(f64::total_cmp);
        let median = of[nc / 2];
        eprintln!(
            "source {s}: median {median:.3}, {:.3} to {:.3}",
            of[0],
            of[nc - 1]
        );
        assert!((median - 1.0).abs() < 0.1, "source {s}: median {median}");
        assert!(
            of[0] > 0.7 && of[nc - 1] < 1.3,
            "source {s}: {} to {}",
            of[0],
            of[nc - 1]
        );
    }
}
