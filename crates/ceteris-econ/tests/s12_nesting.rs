//! ADR 0668: sourcing inertia (S12) under the consumption rule of 8.6 keeps the long run of instant sourcing, at the half-life
//! that the small test pack's fit gives and at the longest of P53's prior. Slow in debug builds; run with `--release`.

use std::path::Path;
use std::sync::Arc;

use ceteris_core::sim::Sim;
use ceteris_econ::equilibrium::Equilibrium;
use ceteris_econ::fixture::small_world;
use ceteris_econ::sections::switch;
use ceteris_econ::{EconParams, EconWorld};
use ceteris_econ_io::EquilibriumFile;
use ceteris_trade::{N_CLASSES, TradeParams};

/// Half-lives of sourcing in months.
const HALF_LIVES: [f64; 2] = [30.6, 48.0];
const TOL: f64 = 0.01;

fn world(params: EconParams, half_life: Option<f64>) -> Sim<EconWorld> {
    let rho = half_life.map_or(1.0, |h| 1.0 - libm::pow(0.5, 1.0 / h));
    let trade = TradeParams {
        rho: vec![rho; N_CLASSES],
        ..TradeParams::default()
    };
    let mut w = EconWorld::new(Arc::new(small_world()), params, trade);
    switch(&mut w, "section.consumption", 1.0).unwrap();
    Sim::new(
        w,
        ceteris_econ::systems::schedule(),
        ceteris_econ::systems::SEED,
    )
}

/// The largest relative gap between the prices of the active markets of `w` and `want`.
fn gap(w: &EconWorld, index: f64, want: &[f64]) -> f64 {
    (0..want.len())
        .filter(|&c| w.markets.active[c])
        .map(|c| (w.markets.price[c] / index / want[c] - 1.0).abs())
        .fold(0.0, f64::max)
}

#[test]
fn slow_sourcing_settles_on_the_reference() {
    let reference =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/p2-fixture/reference");
    let want = Equilibrium::read(&reference).unwrap().price;
    for h in [None].into_iter().chain(HALF_LIVES.map(Some)) {
        let mut sim = world(EconParams::frictionless(), h);
        sim.run_until(1100).unwrap_or_else(|v| panic!("{v}"));
        let mut most: f64 = 0.0;
        for _ in 1100..=1200 {
            most = most.max(gap(sim.world(), sim.world().world_price_index(), &want));
            sim.step().unwrap_or_else(|v| panic!("{v}"));
        }
        assert!(most < TOL, "half-life {h:?}: {most}");
    }
}

#[test]
fn slow_and_instant_sourcing_share_a_long_run() {
    let end = |h| {
        let mut sim = world(EconParams::default(), h);
        sim.run_until(1200).unwrap_or_else(|v| panic!("{v}"));
        sim.world().clone()
    };
    let instant = end(None);
    for h in HALF_LIVES {
        let most = gap(&end(Some(h)), 1.0, &instant.markets.price);
        assert!(most < TOL, "half-life {h}: {most}");
    }
}
