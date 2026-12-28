//! ADR 0531: the gradient check against `ceteris-reference`. The reference has no tick, so the
//! check compares derivatives of the long-run state: `econ.sigma_fl` seeded in the frictionless
//! fixture run in `Dual<1>` to V1's horizon, against the central difference of the reference
//! equilibrium solved from the same export at sigma_fl (1 +- 1e-4).

use std::sync::Arc;

use ceteris_core::real::{Dual, Real, Seeds};
use ceteris_econ::fixture::small_world;
use ceteris_econ::systems::gradient_tick;
use ceteris_econ::{EconParams, EconWorld};
use ceteris_econ_io::export::write_inputs;
use ceteris_reference::io::{self, Inputs};
use ceteris_reference::model::Model;
use ceteris_reference::solve::{self, TOL};
use ceteris_trade::{Kernel, TradeParams};
use tempfile::TempDir;

/// V1's horizons (`p2_acceptance.rs`).
const TICKS: u32 = 1200;
const STORAGE_TICKS: u32 = 6000;
/// V1's tolerance mode (ADR 0022), relative to each block's largest derivative.
const TOL_V1: f64 = 0.01;

/// The reference's log prices of active cells and log wages, over its price index, at
/// `sigma_fl`.
fn reference_logs(inp: &Inputs, sigma_fl: f64) -> [Vec<f64>; 2] {
    let mut inp = inp.clone();
    inp.sigma_fl = sigma_fl;
    let eq = solve::equilibrium(&Model::new(&inp).unwrap(), None, TOL, None).unwrap();
    let index = eq.price_index;
    let active = inp.active_cells();
    [
        active
            .iter()
            .map(|&c| libm::log(eq.price.data[c] / index))
            .collect(),
        eq.wage.iter().map(|w| libm::log(w / index)).collect(),
    ]
}

/// Engine tangents within 1% of the reference's largest derivative in each block, and signs
/// equal where the reference derivative exceeds 10% of that largest.
fn check_block(name: &str, engine: &[f64], reference: &[f64]) {
    let largest = reference.iter().fold(0.0f64, |m, d| m.max(d.abs()));
    assert!(
        largest > 0.0,
        "{name}: sigma_fl moves nothing in the reference"
    );
    let (mut worst, mut at) = (0.0f64, 0);
    for (i, (&e, &r)) in engine.iter().zip(reference).enumerate() {
        let gap = (e - r).abs() / largest;
        if gap > worst {
            (worst, at) = (gap, i);
        }
        if r.abs() > 0.1 * largest {
            assert_eq!(
                e.signum(),
                r.signum(),
                "{name} {i}: engine {e} reference {r}"
            );
        }
    }
    println!("{name}: largest |d/d sigma_fl| {largest:e}, worst gap {worst:e} of it at {at}");
    assert!(
        worst <= TOL_V1,
        "{name} {at}: engine {} reference {}",
        engine[at],
        reference[at]
    );
}

#[test]
fn sigma_fl_tangents_of_the_long_run_state_match_the_reference() {
    let (params, trade) = (EconParams::frictionless(), TradeParams::default());
    let econ = small_world();
    let inp = {
        let dir = TempDir::new().unwrap();
        let kernel = Kernel::build(&econ.network, &econ.weight, &econ.wedges, &trade);
        write_inputs(dir.path(), &econ, &kernel, &params, &trade).unwrap();
        io::load(dir.path()).unwrap()
    };
    assert_eq!(inp.sigma_fl, params.sigma_fl);

    let ticks = if (0..inp.n_goods()).any(|g| trade.stores(g)) {
        STORAGE_TICKS
    } else {
        TICKS
    };
    let h = 1e-4 * inp.sigma_fl;
    let up = reference_logs(&inp, inp.sigma_fl + h);
    let down = reference_logs(&inp, inp.sigma_fl - h);
    // markdowns change how much sellers hold, not the long run (RFC 0670)
    for markdowns in [false, true] {
        let mut world = EconWorld::new(Arc::new(econ.clone()), params.clone(), trade.clone());
        world.markets.markdowns = markdowns;
        let mut d = world.lift::<Dual<1>>();
        d.seeds = Seeds::new(vec!["econ.sigma_fl".into()]);
        // with them the tangents take 1,800 ticks to settle, the prices as long as without
        let ticks = if markdowns { 2 * ticks } else { ticks };
        for t in 0..ticks {
            gradient_tick(&mut d, t);
        }
        let index = d.world_price_index();
        let log_tangent = |x: Dual<1>| x.d[0] / x.v - index.d[0] / index.v;
        let engine = [
            inp.active_cells()
                .iter()
                .map(|&c| log_tangent(d.markets.price[c]))
                .collect::<Vec<_>>(),
            d.wage.iter().map(|&w| log_tangent(w)).collect(),
        ];
        // the CES derivative is not zero by its normalisation at L0
        assert!(
            d.employment
                .iter()
                .zip(&econ.enterprises.l0)
                .any(|(l, &l0)| (l.value() / l0 - 1.0).abs() > 1e-3),
            "long-run labour is L0 everywhere"
        );
        for (b, name) in ["prices", "wages"].into_iter().enumerate() {
            let reference: Vec<f64> = up[b]
                .iter()
                .zip(&down[b])
                .map(|(u, l)| (u - l) / (2.0 * h))
                .collect();
            check_block(name, &engine[b], &reference);
        }
    }
}
