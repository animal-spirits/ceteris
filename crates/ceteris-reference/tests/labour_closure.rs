#![allow(clippy::disallowed_methods)] // independent oracle: deliberately uses std, never feeds a hash
//! The labour closure of #993: each province's wage is at least the value of non-employment at
//! its consumer prices, and where it is at that floor unemployment rises above the natural rate.

use std::path::PathBuf;

use ceteris_reference::io::{self, Inputs};
use ceteris_reference::model::{self, Model, fischer_burmeister, max_abs};
use ceteris_reference::solve::{self, TOL};

fn fixture() -> Inputs {
    let dir = std::env::var_os("CETERIS_FIXTURE_DIR").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/p2-fixture"),
        PathBuf::from,
    );
    io::load(dir).unwrap()
}

/// phi is zero exactly on {a >= 0, b >= 0, ab = 0}, and keeps its precision where one argument
/// is far smaller than the other.
#[test]
fn fischer_burmeister_is_zero_on_the_complementarity_set() {
    for (a, b) in [(0.0, 0.0), (0.0, 0.3), (0.7, 0.0), (5.0, 0.0), (0.0, 2.0)] {
        assert_eq!(fischer_burmeister(a, b), 0.0, "({a}, {b})");
    }
    for (a, b) in [(0.1, 0.1), (0.7, 0.2), (1e-3, 4.0)] {
        assert!(fischer_burmeister(a, b) > 0.0, "({a}, {b})");
    }
    for (a, b) in [
        (-0.1, 0.0),
        (0.0, -0.1),
        (0.7, -0.2),
        (-1e-3, 4.0),
        (-1.0, -1.0),
    ] {
        assert!(fischer_burmeister(a, b) < 0.0, "({a}, {b})");
    }
    // above the floor phi is b to first order, so the closure is the natural-rate residual there
    let (a, b) = (0.755, 1e-12);
    let phi = fischer_burmeister(a, b);
    assert!((phi - b).abs() <= 1e-12 * b, "{phi}");
}

/// A province whose productivity falls to a fifth cannot pay its natural-rate employment the
/// value of non-employment: its wage stops at the floor and its unemployment rises above u*.
/// Every other province is at its natural rate or at its floor, and Walras's law clears the
/// market the price index replaces.
#[test]
fn a_province_below_its_floor_takes_unemployment() {
    let mut inp = fixture();
    let dropped = Model::new(&inp).unwrap().dropped_market() / inp.n_goods();
    let hit = usize::from(dropped == 0);
    for (e, a) in inp.ent_a.iter_mut().enumerate() {
        if inp.ent_province[e] == hit {
            *a *= 0.2;
        }
    }
    let m = Model::new(&inp).unwrap();
    let eq = solve::equilibrium(&m, None, TOL, None).unwrap();
    assert!(max_abs(&model::residual(&eq.x, &m)) <= TOL);
    assert!(max_abs(&model::excess(&eq.x, &m)) <= 1e-9);
    let s = model::evaluate(&eq.x, &m, &inp.ent_a);
    for p in 0..inp.n_provinces() {
        let n = m.employed_supply[p];
        let above = s.wage[p].ln() - m.ln_floor[p] - s.consumer_index[p].ln();
        let unemployed = (n - s.labour_demand[p]) / n;
        assert!(
            above >= -1e-9 && unemployed >= -1e-9,
            "province {p}: {above}, {unemployed}"
        );
        assert!(
            above.min(unemployed) <= 1e-9,
            "province {p}: {above}, {unemployed}"
        );
        if p == hit {
            assert!(
                above.abs() <= 1e-9,
                "the hit province's wage is at its floor: {above}"
            );
            assert!(
                unemployed > 0.01,
                "and it employs fewer than N: {unemployed}"
            );
        }
    }
}
