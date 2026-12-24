#![allow(clippy::disallowed_methods)] // independent oracle: deliberately uses std, never feeds a hash
//! Continuation from a solved economy to one with thicker borders (ADR 0565, #992), other
//! productivity or other wage floors (#1702), on the fixture export.

use std::path::PathBuf;

use ceteris_reference::continuation::{self, FIRST_STEP, blend};
use ceteris_reference::io::{self, Inputs};
use ceteris_reference::model::{self, Model, max_abs};
use ceteris_reference::path::at_drift;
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
    let eq = continuation::equilibrium(&from, &to, None, FIRST_STEP, TOL, None, &mut |l| {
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
    let err = continuation::equilibrium(&from, &to, None, FIRST_STEP, TOL, None, &mut |_| {})
        .unwrap_err();
    assert!(matches!(err, SolveError::NotSteady(s) if s.contains("differ only in")));
}

/// Active cells of `inp` with no output at `x`.
fn idle(inp: &Inputs, x: &[f64]) -> usize {
    let m = Model::new(inp).unwrap();
    let q = model::evaluate(x, &m, &inp.ent_a).q;
    m.active_cells.iter().filter(|&&i| q.data[i] <= 0.0).count()
}

/// The drifted economy is solved from the undrifted root where the direct solve is stuck (#1702):
/// with one country's productivity at e^-3 the undrifted prices leave most of its cells idle, and
/// an idle cell's equation is flat in its own price. Newton from there ends at residual 15.5
/// after 200 steps; continuation never enters that region.
#[test]
fn continuation_follows_a_drift_that_idles_cells_at_the_start() {
    let from = fixture();
    let x = solve::equilibrium(&Model::new(&from).unwrap(), None, TOL, None)
        .unwrap()
        .x;
    let mut drift = vec![[1.0; 2]; from.n_countries()];
    drift[1][0] = (-3f64).exp();
    let to = at_drift(&from, &drift);
    assert!(idle(&to, &x) > 0, "the start idles no cell");
    let limits = solve::Limits {
        max_newton: 60,
        ..solve::Limits::default()
    };
    let direct = solve::newton(
        &Model::new(&to).unwrap(),
        &x,
        TOL,
        limits,
        None,
        &mut |_| {},
    );
    assert!(direct.is_err(), "the direct solve no longer sticks");

    let eq = continuation::equilibrium(&from, &to, Some(&x), FIRST_STEP, TOL, None, &mut |_| {})
        .unwrap();
    assert!(max_abs(&model::residual(&eq.x, &Model::new(&to).unwrap())) <= TOL);
    assert_eq!(idle(&to, &eq.x), 0);
}

/// A country whose fixed factor grows e^4-fold while its wage floors grow as much shrinks to
/// outputs of 1e-33 of their base, along the edge where supply stops, and is solved: read as
/// ln(D / Q) there, the step in t fell below its minimum at t 0.973, employment 3e-7 (#1702).
#[test]
fn continuation_follows_a_country_that_shrinks_to_nothing() {
    let from = fixture();
    let x = solve::equilibrium(&Model::new(&from).unwrap(), None, TOL, None)
        .unwrap()
        .x;
    let grown = 4f64.exp();
    let mut drift = vec![[1.0; 2]; from.n_countries()];
    drift[1] = [grown; 2];
    let mut to = at_drift(&from, &drift);
    for (p, v) in to.nonemployment.iter_mut().enumerate() {
        if from.province_country[p] == 1 {
            *v = grown * from.nonemployment[p];
        }
    }
    let eq = continuation::equilibrium(&from, &to, Some(&x), FIRST_STEP, TOL, None, &mut |_| {})
        .unwrap();
    let m = Model::new(&to).unwrap();
    assert!(max_abs(&model::residual(&eq.x, &m)) <= TOL);
    let s = model::evaluate(&eq.x, &m, &to.ent_a);
    let employed = (0..from.n_provinces())
        .map(|p| s.labour_demand[p] / m.employed_supply[p])
        .fold(f64::INFINITY, f64::min);
    assert!(0.0 < employed && employed < 1e-8, "{employed}");
}

/// A root at the natural rate stays one, exactly, when the floors it crosses are lowered below its
/// wages, and the continuation raises them again: the root it reaches has the floors of `to`.
#[test]
fn slack_floors_start_a_continuation_at_a_natural_rate_root() {
    let mut to = fixture();
    let natural = Model::new(&to).unwrap().at_natural_rate().unwrap();
    let start = solve::newton(
        &natural,
        &natural.data_state(),
        TOL,
        solve::Limits::default(),
        None,
        &mut |_| {},
    );
    let x = start.unwrap().0;
    // floors above some wages of the natural-rate root
    let wage = model::evaluate(&x, &natural, &to.ent_a).wage;
    for (p, v) in to.nonemployment.iter_mut().enumerate() {
        if p % 3 == 0 {
            *v = v.max(1.2 * wage[p]);
        }
    }
    assert!(max_abs(&model::residual(&x, &Model::new(&to).unwrap())) > 1e-2);
    let from = continuation::with_slack_floors(&to, &x).unwrap();
    assert!(max_abs(&model::residual(&x, &Model::new(&from).unwrap())) <= 10.0 * TOL);
    let eq = continuation::equilibrium(&from, &to, Some(&x), FIRST_STEP, TOL, None, &mut |_| {})
        .unwrap();
    let direct = solve::equilibrium(&Model::new(&to).unwrap(), None, TOL, None).unwrap();
    let gap = eq.x.iter().zip(&direct.x).map(|(a, b)| (a - b).abs());
    assert!(gap.fold(0.0, f64::max) <= 1e-8);
}

/// Iraq's drift on the full pack at month 204 (#1702): a labour share of 0.09, TFP up 2.48-fold and a
/// fixed factor down to 2.1e-4 of itself. Wages fall so far that some prices are input cost to six
/// digits, and output read off the price has fewer digits than the tolerance: the solve stopped at t
/// 0.366 with every equation at 1e-12. With the labour of thin-margin enterprises an unknown it gets
/// there.
#[test]
fn continuation_follows_a_country_that_loses_its_capital() {
    const C: usize = 1;
    let mut from = fixture();
    let cut = 0.09 / from.s_l[C];
    from.s_l[C] = 0.09;
    for p in 0..from.n_provinces() {
        if from.province_country[p] == C {
            from.w0[p] *= cut;
            from.nonemployment[p] *= cut;
        }
    }
    let x = solve::equilibrium(&Model::new(&from).unwrap(), None, TOL, None)
        .unwrap()
        .x;
    let mut drift = vec![[1.0; 2]; from.n_countries()];
    let phi = 2.1355e-4;
    drift[C] = [2.4778 * phi, phi];
    let to = at_drift(&from, &drift);
    let eq = continuation::equilibrium(&from, &to, Some(&x), FIRST_STEP, TOL, None, &mut |_| {})
        .unwrap();
    assert!(eq.info.residual <= TOL, "{}", eq.info.residual);
    // the root is one of the prices alone, up to what their rounding does to a thin margin
    let m = Model::new(&to).unwrap();
    assert!(max_abs(&model::residual(&eq.x, &m)) <= 1e-7);
    let thinnest = (0..to.ent_province.len())
        .map(|e| {
            let sales = eq.price[(to.ent_province[e], to.ent_good[e])] * eq.output[e];
            eq.wage[to.ent_province[e]] * eq.employment[e] / sales
        })
        .fold(f64::INFINITY, f64::min);
    assert!(thinnest < 1e-6, "{thinnest}");
    for p in 0..to.n_provinces() {
        let employed: f64 = (0..to.ent_province.len())
            .filter(|&e| to.ent_province[e] == p)
            .map(|e| eq.employment[e])
            .sum();
        assert!(employed <= m.employed_supply[p] * (1.0 + 1e-9));
    }
}
