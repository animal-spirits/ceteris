//! RFC 0577's tests: infrastructure spending builds public capital, which raises productivity.

use super::*;
use crate::edit::{EditError, apply_edit};
use crate::fiscal::{INFRASTRUCTURE, PUBLIC_CAPITAL_ELASTICITY, PUBLIC_CAPITAL_RATE};
use ceteris_run::{Edit, EditKind, EditOp, EditSource};

const YEARS: u32 = 4;

fn spending(country: usize, share: f64) -> Edit {
    Edit {
        tick: 0,
        source: EditSource::User,
        god: false,
        kind: EditKind::Policy,
        target: format!("spending.{country}.{INFRASTRUCTURE}"),
        value: share,
        op: EditOp::Set,
        query: None,
    }
}

/// The fiscal world after [`YEARS`] at P173 = `elasticity`, country 1's infrastructure share
/// multiplied by `times`.
fn after(elasticity: f64, times: f64) -> EconWorld {
    let mut w = fiscal_world();
    let g = w.fiscal.as_mut().unwrap();
    g.public_elasticity = elasticity;
    let share = g.spending_share[1][INFRASTRUCTURE];
    apply_edit(&mut w, &spending(1, times * share)).unwrap();
    let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    s.run_until(12 * YEARS).unwrap_or_else(|v| panic!("{v}"));
    s.world().clone()
}

fn output(w: &EconWorld, c: usize) -> f64 {
    let inp = w.inputs();
    (0..inp.n_enterprises())
        .filter(|&e| inp.country_of(inp.enterprises.province[e] as usize) == c)
        .map(|e| w.output[e])
        .sum()
}

/// With no infrastructure edit, public capital changes no number of the run.
#[test]
fn without_an_edit_public_capital_changes_nothing() {
    let (mut off, on) = (after(0.0, 1.0), after(PUBLIC_CAPITAL_ELASTICITY, 1.0));
    off.fiscal.as_mut().unwrap().public_elasticity = PUBLIC_CAPITAL_ELASTICITY;
    assert_eq!(canonical(0, &off), canonical(0, &on));
}

/// Doubled infrastructure spending raises the country's output through productivity: beside the
/// same spending without public capital, by the elasticity on the stock's closed path, to a
/// quarter of it; and the state survives a snapshot.
#[test]
fn infrastructure_raises_output_along_the_stock() {
    let (without, with) = (after(0.0, 2.0), after(PUBLIC_CAPITAL_ELASTICITY, 2.0));
    let left = (1.0 - PUBLIC_CAPITAL_RATE / 12.0).powi(12 * YEARS as i32);
    let k = with.fiscal.as_ref().unwrap().public_capital[1].stock;
    assert!((k - (2.0 - left)).abs() < 1e-12, "{k}");
    let expected = PUBLIC_CAPITAL_ELASTICITY * k.ln();
    let got = (output(&with, 1) / output(&without, 1)).ln();
    eprintln!("output {got:.5} against {expected:.5} from the stock alone");
    assert!((got / expected - 1.0).abs() < 0.25, "{got} of {expected}");
    for c in [0, 2, 3] {
        assert_eq!(with.fiscal.as_ref().unwrap().public_capital[c].stock, 1.0);
    }
    let (_, back) = round_trip(&with);
    assert_eq!(back.fiscal, with.fiscal);
}

/// A country that starts with no infrastructure spending has no path to measure an edit against.
#[test]
fn infrastructure_from_zero_is_refused() {
    let mut w = fiscal_world();
    w.fiscal.as_mut().unwrap().public_capital[1].reference_share = 0.0;
    let got = apply_edit(&mut w, &spending(1, 0.1));
    assert!(matches!(got, Err(EditError::OutOfRange(_))), "{got:?}");
}
