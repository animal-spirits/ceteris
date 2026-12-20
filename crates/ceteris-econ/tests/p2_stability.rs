//! Stability of the P2 tick pipeline around the GE reference equilibrium of the fixture
//! (`tests/golden/p2-fixture/reference`, written by `ceteris reference solve`) and
//! from the data state. Slow in debug builds; run with `--release` for speed.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ceteris_core::sim::Sim;
use ceteris_econ::equilibrium::Equilibrium;
use ceteris_econ::fixture::small_world;
use ceteris_econ::systems::{SEED, schedule};
use ceteris_econ::{EconParams, EconWorld};
use ceteris_econ_io::EquilibriumFile;
use ceteris_trade::TradeParams;

/// Fixture export directory; `CETERIS_FIXTURE_DIR` overrides the committed one.
fn fixture_dir() -> PathBuf {
    std::env::var_os("CETERIS_FIXTURE_DIR").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/p2-fixture"),
        PathBuf::from,
    )
}

fn reference() -> Equilibrium {
    let dir = fixture_dir().join("reference");
    Equilibrium::read(&dir).expect("reference solution of the fixture")
}

fn at_equilibrium(params: EconParams, solution: &Equilibrium) -> EconWorld {
    EconWorld::from_equilibrium(
        Arc::new(small_world()),
        params,
        TradeParams::default(),
        solution,
    )
}

fn sim_of(world: EconWorld) -> Sim<EconWorld> {
    Sim::new(world, schedule(), SEED)
}

fn active_cells(w: &EconWorld) -> Vec<usize> {
    (0..w.markets.price.len())
        .filter(|&c| w.markets.active[c])
        .collect()
}

/// Max |ln p - ln p*| over active cells.
fn distance(w: &EconWorld, solution: &Equilibrium, cells: &[usize]) -> f64 {
    cells
        .iter()
        .map(|&c| (libm::log(w.markets.price[c]) - libm::log(solution.price[c])).abs())
        .fold(0.0, f64::max)
}

/// ADR 0016's S02 comparison: with every crossing lag forced to 0, the run started at the GE
/// reference stays within 1e-6 of it, every active price and every wage, for 24 ticks.
#[test]
fn equilibrium_is_a_fixed_point() {
    let solution = reference();
    let mut w = EconWorld::new(
        Arc::new(small_world()),
        EconParams::frictionless(),
        TradeParams::default(),
    );
    w.set_crossing_lags(0);
    w.settle(&solution);
    let mut sim = sim_of(w);
    let cells = active_cells(sim.world());
    for tick in 0..24 {
        sim.step().unwrap();
        let w = sim.world();
        for &c in &cells {
            let rel = (w.markets.price[c] / solution.price[c] - 1.0).abs();
            assert!(rel < 1e-6, "tick {tick} cell {c}: price off by {rel:e}");
        }
        for (i, (&now, &want)) in w.wage.iter().zip(&solution.wage).enumerate() {
            let rel = (now / want - 1.0).abs();
            assert!(rel < 1e-6, "tick {tick} province {i}: wage off by {rel:e}");
        }
        let acc = &w.layout().accounts;
        assert!(
            acc.pop.iter().all(|&a| w.ledger.money(a) > 0),
            "tick {tick}: a pop holds no money"
        );
    }
}

#[test]
fn small_perturbation_decays() {
    let solution = reference();
    for params in [EconParams::frictionless(), EconParams::default()] {
        let frictionless = params.frictionless;
        let mut w = at_equilibrium(params, &solution);
        let cells = active_cells(&w);
        // every active price times a seeded factor in [0.99, 1.01] (xorshift64)
        let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
        for &c in &cells {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let u = (state >> 11) as f64 / (1u64 << 53) as f64;
            w.markets.price[c] *= 1.0 + 0.01 * (2.0 * u - 1.0);
        }
        let mut sim = sim_of(w);
        sim.run_until(300).unwrap();
        let mid = distance(sim.world(), &solution, &cells);
        sim.run_until(600).unwrap();
        let end = distance(sim.world(), &solution, &cells);
        let growth = libm::pow(end / mid, 1.0 / 300.0);
        println!(
            "frictionless {frictionless}: {mid:e} at 300, {end:e} at 600, growth {growth} per tick"
        );
        if frictionless {
            assert!(end < 1e-4, "frictionless: {end:e} at tick 600");
        } else {
            assert!(
                end < 1e-2 && end < mid,
                "default: {mid:e} at 300, {end:e} at 600"
            );
        }
    }
}

#[test]
fn data_state_runs_1200_ticks_without_violation() {
    for params in [EconParams::default(), EconParams::frictionless()] {
        let mut sim = EconWorld::sim(Arc::new(small_world()), params, TradeParams::default());
        sim.run_until(1200).unwrap();
    }
}

/// Months 36 to 48 of a run at kappa_w 3 and delta_w 0 from the reference with every wage off
/// by a seeded 1%, the gain share P03d at `share`: the provinces whose wage change flipped sign
/// every month (the rule's sawtooth past kappa_w Lambda_i = 2), and the months the step clipped.
fn sawtooth(solution: &Equilibrium, share: f64) -> (usize, u32) {
    let params = EconParams {
        kappa_w: 3.0,
        delta_w: 0.0,
        ..EconParams::default()
    };
    let trade = TradeParams {
        gain_share: share,
        ..TradeParams::default()
    };
    let mut w = EconWorld::from_equilibrium(Arc::new(small_world()), params, trade, solution);
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    for wage in &mut w.wage {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let u = (state >> 11) as f64 / (1u64 << 53) as f64;
        *wage *= 1.0 + 0.01 * (2.0 * u - 1.0);
    }
    let mut sim = sim_of(w);
    sim.run_until(35).unwrap();
    let clipped_before: u32 = sim.world().wage_clip_ticks.iter().sum();
    let mut wages = vec![sim.world().wage.clone()];
    while sim.tick() < 48 {
        sim.step().unwrap_or_else(|v| panic!("{v}"));
        wages.push(sim.world().wage.clone());
    }
    let clipped = sim.world().wage_clip_ticks.iter().sum::<u32>() - clipped_before;
    let flips = (0..wages[0].len())
        .filter(|&i| {
            let d: Vec<f64> = wages
                .windows(2)
                .map(|p| libm::log(p[1][i] / p[0][i]))
                .collect();
            d.windows(2).all(|d| d[0] * d[1] < 0.0)
        })
        .count();
    (flips, clipped)
}

/// The wage gain cap (econ SPEC, Wage rule): at kappa_w 3, past every fixture province's limit
/// 2 / Lambda_i (largest Lambda 1.88), the capped rule converges without a sawtooth or a
/// clipped step; with the cap moved above the limit (P03d 1.5) the same run saws.
#[test]
fn wage_gain_cap_keeps_the_rule_inside_its_limit() {
    let solution = reference();
    let (flips, clipped) = sawtooth(&solution, TradeParams::default().gain_share);
    assert_eq!((flips, clipped), (0, 0), "capped at P03d 0.5");
    let (flips, _) = sawtooth(&solution, 1.5);
    assert!(flips > 0, "above the limit the rule saws");
}
