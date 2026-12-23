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

/// ADRs 0594, 0934: an enterprise's A and L0 take its country's drift multipliers and the floor
/// the growth of labour's marginal product under them; ones leave the inputs as they are.
#[test]
fn the_drift_moves_productivity_fixed_factor_and_floor() {
    let mut inp = inputs();
    let nc = inp.n_countries();
    let same = path::at_drift(&inp, &vec![[1.0; 2]; nc]);
    assert_eq!(same.ent_a, inp.ent_a);
    assert_eq!(same.ent_l0, inp.ent_l0);
    assert_eq!(same.nonemployment, inp.nonemployment);
    let drift: Vec<[f64; 2]> = (0..nc).map(|c| [1.5 + c as f64, 0.5]).collect();
    let at = path::at_drift(&inp, &drift);
    for e in 0..inp.ent_a.len() {
        let [a, l0] = drift[inp.province_country[inp.ent_province[e]]];
        assert_eq!(at.ent_a[e], inp.ent_a[e] * a);
        assert_eq!(at.ent_l0[e], inp.ent_l0[e] * l0);
    }
    // P08's range and the Cobb-Douglas limit
    for sigma_fl in [0.5, 0.8, 1.0, 1.2] {
        inp.sigma_fl = sigma_fl;
        let at = path::at_drift(&inp, &drift);
        for p in 0..inp.n_provinces() {
            let c = inp.province_country[p];
            // dVA/dL at L0 of the drifted technology over the base's, by a central difference
            let (s, r) = (inp.s_l[c], (sigma_fl - 1.0) / sigma_fl);
            let va = |[a, l0]: [f64; 2], l: f64| {
                if r == 0.0 {
                    a * (l / l0).powf(s)
                } else {
                    a * ((1.0 - s) + s * (l / l0).powf(r)).powf(1.0 / r)
                }
            };
            let mpl = |d: [f64; 2]| (va(d, 1.0 + 1e-5) - va(d, 1.0 - 1e-5)) / 2e-5;
            let want = mpl(drift[c]) / mpl([1.0, 1.0]);
            let got = at.nonemployment[p] / inp.nonemployment[p];
            assert!(
                (got / want - 1.0).abs() < 1e-8,
                "sigma_FL {sigma_fl}, province {p}: {got} vs {want}"
            );
        }
    }
}
