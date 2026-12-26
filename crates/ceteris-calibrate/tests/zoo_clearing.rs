//! Toy zoo, clearing prices (S01, RFC 0465): the steady state of a calibration, where the stock-flow rule rests, clears every
//! market.

#[path = "common/zoo.rs"]
#[allow(dead_code)]
mod zoo;

use std::sync::Arc;

use ceteris_core::sim::Sim;
use ceteris_econ::systems::{SEED, schedule};
use ceteris_econ::{EconParams, EconWorld};
use zoo::{calibrated, two_countries};

/// Clearing prices find nothing to do at the calibrated steady state, and hold it for five years.
#[test]
fn the_steady_state_clears() {
    let (inputs, trade) = calibrated(&two_countries(0.4));
    let params = EconParams {
        drift: false,
        clearing_prices: true,
        ..EconParams::default()
    };
    let world = EconWorld::new(Arc::new(inputs), params, trade);
    let mut sim = Sim::new(world, schedule(), SEED);
    let start = sim.world().markets.price.clone();
    for month in 0..60 {
        sim.step().unwrap_or_else(|v| panic!("{v}"));
        let search = sim.world().scratch.clearing;
        assert!(
            search.trials == 1 && search.bound == 0,
            "month {month}: {search:?}"
        );
    }
    for (a, b) in start.iter().zip(&sim.world().markets.price) {
        assert!((a - b).abs() <= 1e-3 * a.abs(), "{a} {b}");
    }
}
