#![allow(clippy::disallowed_methods)] // independent oracle: deliberately uses std, never feeds a hash
//! Continuation from a solved economy to one with thicker borders (ADR 0565, #992), on the
//! fixture export.

use std::path::PathBuf;

use ceteris_reference::continuation::{self, blend};
use ceteris_reference::io::{self, Inputs};
use ceteris_reference::model::{self, Model, max_abs};
use ceteris_reference::solve::{self, SolveError, TOL};

fn fixture() -> Inputs {
    let dir = std::env::var_os("CETERIS_FIXTURE_DIR").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/p2-fixture"),
        PathBuf::from,
    );
    io::load(dir).unwrap()
}

/// `inp` with border multiplier `mult` on every crossing between two countries, as the border
/// shock applies it: k times mult^-theta, inv_loss over mult.
fn border(inp: &Inputs, mult: f64, theta: f64) -> Inputs {
    let mut out = inp.clone();
    let c = &mut out.crossing;
    for i in 0..c.k.len() {
        if inp.gateway_country[c.row[i]] != inp.gateway_country[c.col[i]] {
            c.k[i] *= mult.powf(-theta);
            c.inv_loss[i] /= mult;
        }
    }
    out
}

/// The homotopy's ends are the two economies exactly, and at t it is the border multiplier
/// mult^t.
#[test]
fn blend_moves_the_border_geometrically() {
    let from = fixture();
    let to = border(&from, 3.0, 4.0);
    assert_ne!(from.crossing.k, to.crossing.k);
    assert_eq!(blend(&from, &to, 0.0).crossing.k, from.crossing.k);
    assert_eq!(blend(&from, &to, 1.0).crossing.k, to.crossing.k);
    assert_eq!(
        blend(&from, &to, 1.0).crossing.inv_loss,
        to.crossing.inv_loss
    );
    let half = blend(&from, &to, 0.5);
    let want = border(&from, 3f64.sqrt(), 4.0);
    for (got, want) in half
        .crossing
        .k
        .iter()
        .chain(&half.crossing.inv_loss)
        .zip(want.crossing.k.iter().chain(&want.crossing.inv_loss))
    {
        assert!((got - want).abs() <= 1e-14 * want, "{got} vs {want}");
    }
}

/// Where the direct solve converges, the continuation reaches the same root.
#[test]
fn continuation_reaches_the_direct_root() {
    let from = fixture();
    let to = border(&from, 2.0, 4.0);
    let direct = solve::equilibrium(&Model::new(&to).unwrap(), None, TOL, None).unwrap();
    let mut lines = Vec::new();
    let eq = continuation::equilibrium(&from, &to, None, TOL, None, &mut |l| {
        lines.push(l.to_owned())
    })
    .unwrap();
    assert_eq!(eq.info.method, "continuation");
    assert!(eq.info.residual <= TOL, "{}", eq.info.residual);
    let m = Model::new(&to).unwrap();
    assert!(max_abs(&model::residual(&eq.x, &m)) <= TOL);
    let gap =
        eq.x.iter()
            .zip(&direct.x)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max);
    assert!(gap <= 1e-8, "roots differ by {gap}");
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("continuation t 1.000000")),
        "{lines:?}"
    );
}

/// Two economies with different crossings are not one homotopy.
#[test]
fn continuation_needs_the_same_crossings() {
    let from = fixture();
    let mut to = from.clone();
    to.crossing.lag[0] += 1;
    let err = continuation::equilibrium(&from, &to, None, TOL, None, &mut |_| {}).unwrap_err();
    assert!(matches!(err, SolveError::NotSteady(s) if s.contains("differ only in k and inv_loss")));
}
