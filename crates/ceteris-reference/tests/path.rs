#![allow(clippy::disallowed_methods)]
use std::path::PathBuf;

use ceteris_reference::io::{self, Inputs};
use ceteris_reference::model::Model;
use ceteris_reference::path;
use ceteris_reference::solve::{self, TOL};

fn inputs() -> Inputs {
    let dir = std::env::var_os("CETERIS_FIXTURE_DIR").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/p2-fixture"),
        PathBuf::from,
    );
    io::load(dir).unwrap()
}

#[test]
fn path_solver_at_zero_trends_equals_the_static_reference() {
    let inp = inputs();
    let m = Model::new(&inp).unwrap();
    let fixed = solve::equilibrium(&m, None, TOL, None).unwrap();
    let eqs = path::solve(&inp, &[0, 60]).unwrap();
    for e in &eqs {
        assert_eq!(e.wage, fixed.wage);
        assert_eq!(e.price.data, fixed.price.data);
    }
}

#[test]
fn growing_country_labour_moves_the_reference() {
    let mut inp = inputs();
    inp.trends.n[0] = 2e-3;
    let eqs = path::solve(&inp, &[0, 60]).unwrap();
    assert_ne!(eqs[0].wage, eqs[1].wage);
    assert!(eqs[1].info.residual <= TOL);
}

/// Walras's law closes the system, so the market equation the price index replaces clears at
/// the root: pops are paid the whole wage bill of their grown labour (RFC 0376).
#[test]
fn country_trend_path_clears_the_dropped_market() {
    let mut inp = inputs();
    inp.trends.n[0] = 2e-3;
    for e in path::solve(&inp, &[0, 60, 120]).unwrap() {
        assert!(
            e.info.dropped_residual.abs() <= 1e-9,
            "dropped residual {}",
            e.info.dropped_residual
        );
    }
}

/// Population grows with the labour force, so income per person grows at g_i alone (RFC 0376).
#[test]
fn population_grows_with_the_labour_force() {
    let mut inp = inputs();
    inp.trends.n[0] = 2e-3;
    let at = path::at_month(&inp, 60);
    let f = 1.002f64.powf(60.0);
    for k in 0..inp.pop_population.len() {
        let want = if inp.province_country[inp.pop_province[k]] == 0 {
            f
        } else {
            1.0
        };
        assert_eq!(at.pop_population[k], inp.pop_population[k] * want);
        assert_eq!(at.pop_effective[k], inp.pop_effective[k] * want);
    }
}

/// The value of non-employment grows with productivity, so the floor keeps its place below the
/// wage on a balanced path.
#[test]
fn the_floor_grows_with_productivity() {
    let mut inp = inputs();
    inp.trends.g[0] = 1e-3;
    let at = path::at_month(&inp, 24);
    for p in 0..inp.n_provinces() {
        let want = (1.0 + inp.trends.g[inp.province_country[p]]).powf(24.0);
        let got = at.nonemployment[p] / inp.nonemployment[p];
        assert!(
            (got - want).abs() <= 1e-15 * want,
            "province {p}: {got} vs {want}"
        );
    }
}
