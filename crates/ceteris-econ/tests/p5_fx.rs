//! The exchange-rate rule of system 231 (RFC 0366 build step 4; ADRs 0403 to 0407), called
//! directly on a world so each case sets the financier position and the rates it needs.

use std::sync::Arc;

use ceteris_core::sim::State;
use ceteris_core::snapshot::{canonical, decode_canonical_with};
use ceteris_econ::equilibrium::Equilibrium;
use ceteris_econ::fixture::small_world;
use ceteris_econ::fx;
use ceteris_econ::monetary::{CentralBank, Policy, Regime, Rule};
use ceteris_econ::world::MINT;
use ceteris_econ::{EconParams, EconWorld};
use ceteris_trade::TradeParams;

const RULE: Rule = Rule {
    r_star: 0.02,
    a_pi: 0.5,
    a_y: 0.5,
    pi_star: 0.02,
    lower_bound: 0.0,
};

/// Countries 0 and 1 share currency 1, 3 floats alone as currency 2; country 2 is the largest,
/// so currency 0 is the numeraire.
fn world(gamma: f64) -> EconWorld {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/golden/p2-fixture/reference");
    let mut w = EconWorld::new(
        Arc::new(small_world()),
        EconParams::default(),
        TradeParams::default(),
    );
    w.settle(&Equilibrium::read(&dir).unwrap());
    let w = w.with_currencies(vec![1, 1, 0, 2]).with_fx(gamma, 12.0);
    assert_eq!(w.currencies.as_ref().expect("on").numeraire, 0);
    w
}

fn with_rates(mut w: EconWorld, annual: [f64; 4]) -> EconWorld {
    let mut p = Policy::floating(4, RULE);
    p.rates = annual.to_vec();
    w.monetary = Some(p);
    w
}

/// The financier of currency `c` holds `minor` of it, taken from the mint.
fn sell(w: &mut EconWorld, c: usize, minor: i64) {
    let cur = w.currencies.as_ref().expect("on");
    let (fin, mint) = (cur.financier[c], cur.mint[c]);
    w.ledger.transfer(MINT, mint, fin, minor);
}

fn e(w: &EconWorld) -> Vec<f64> {
    w.currencies.as_ref().expect("on").e.clone()
}

#[test]
fn uip_holds_exactly_without_risk_bearing_cost() {
    let mut w = with_rates(world(0.0), [0.06, 0.0, 0.024, 0.0]);
    sell(&mut w, 1, 5_000_000_000);
    fx::step(&mut w);
    let want = (1.0 + 0.002) / (1.0 + 0.005);
    assert_eq!(e(&w)[1], want);
    assert_eq!(e(&w)[0], 1.0);
    assert_eq!(e(&w)[2], 1.002);
}

#[test]
fn a_policy_rate_rise_lowers_the_rate_and_it_stays_at_the_differential() {
    // under the anchoring expectation a higher own rate lowers e on impact; the anchor is the
    // purchasing-power rate (1 here, prices unchanged), so e then holds at the differential
    let path = |i_c: f64| {
        let mut w = with_rates(world(0.0), [i_c, 0.0, 0.024, 0.0]);
        (0..6)
            .map(|_| {
                fx::step(&mut w);
                e(&w)[1]
            })
            .collect::<Vec<_>>()
    };
    let (low, high) = (path(0.03), path(0.06));
    assert!(high[0] < low[0] && low[0] < 1.0);
    let want = 1.002 / 1.005;
    assert!(high.iter().all(|&x| (x - want).abs() < 1e-12), "{high:?}");
}

#[test]
fn the_anchor_reverts_to_relative_purchasing_power_with_half_life_h() {
    // currency 1's local prices rise 10% against the numeraire's after the base is read
    let mut w = world(0.0);
    fx::step(&mut w);
    let cur = w.currencies.clone().expect("on");
    let inp = w.inputs().clone();
    let ng = inp.n_goods();
    for (cell, p) in w.price_index.iter_mut().enumerate() {
        let c = cur.of_country[inp.country_of(cell / ng)];
        if c == 1 {
            *p *= 1.1;
        }
    }
    for _ in 0..12 {
        fx::step(&mut w);
    }
    let m = w.currencies.as_ref().expect("on").m[1];
    let want = 1.0 + 0.5 * (1.0 / 1.1 - 1.0);
    assert!((m - want).abs() < 1e-3, "m {m} want {want}");
    assert_eq!(w.currencies.as_ref().expect("on").m[0], 1.0);
}

#[test]
fn a_held_deficit_settles_instead_of_decaying() {
    let mut w = world(1.0);
    let minor = 20_000_000_000i64;
    sell(&mut w, 1, minor);
    let mut path = Vec::new();
    for _ in 0..400 {
        fx::step(&mut w);
        path.push(e(&w)[1]);
    }
    let (a, b) = (path[300], path[399]);
    assert!(b > 0.0 && b < 1.0);
    assert!((a - b).abs() < 1e-9, "still moving: {a} {b}");
    // the fixed point e = 1 / (1 + Gamma_c q e)
    let gamma_c = w
        .currencies
        .as_ref()
        .expect("on")
        .fx
        .as_ref()
        .expect("fx")
        .gamma[1];
    let q = ceteris_econ::world::to_numeraire_wide(i128::from(minor));
    assert!((b * (1.0 + gamma_c * q * b) - 1.0).abs() < 1e-9);
}

#[test]
fn a_deficit_depreciates_and_a_surplus_appreciates() {
    let mut w = world(1.0);
    sell(&mut w, 1, 1_000_000_000_000);
    sell(&mut w, 2, -1_000_000_000_000);
    fx::step(&mut w);
    let e = e(&w);
    assert!(e[1] < 1.0 && e[2] > 1.0, "{e:?}");
    assert_eq!(e[0], 1.0);
    let cur = w.currencies.as_ref().expect("on");
    assert!(cur.balances(&w.ledger).iter().all(|&b| b == 0));
}

#[test]
fn the_deficit_closes_as_the_position_returns_to_zero() {
    let mut w = world(1.0);
    sell(&mut w, 1, 1_000_000_000_000);
    fx::step(&mut w);
    let deep = e(&w)[1];
    let fin = w.currencies.as_ref().expect("on").financier[1];
    let held = w.ledger.money_wide(fin) as i64;
    let mint = w.currencies.as_ref().expect("on").mint[1];
    w.ledger.transfer(MINT, fin, mint, held);
    for _ in 0..24 {
        fx::step(&mut w);
    }
    assert!((e(&w)[1] - 1.0).abs() < (deep - 1.0).abs());
}

fn peg(w: &mut EconWorld, reserves: f64) {
    let regime = Regime::HardPeg {
        anchor: 2,
        fallback: RULE,
        defence_premium: 0.0,
    };
    let p = w.monetary.as_mut().expect("monetary");
    p.banks[3] = CentralBank {
        regime,
        reserves,
        short_term_external_debt: 1.0,
    };
}

#[test]
fn a_peg_absorbs_the_position_from_reserves_then_breaks() {
    let mut w = with_rates(world(1.0), [0.024, 0.024, 0.024, 0.024]);
    peg(&mut w, 1.0);
    let moved = 4_000;
    sell(&mut w, 2, moved);
    let q = ceteris_econ::world::to_numeraire_wide(i128::from(moved));
    assert!(q < 1.0);
    fx::step(&mut w);
    let cur = w.currencies.as_ref().expect("on");
    assert_eq!(cur.e[2], 1.0);
    assert_eq!(w.ledger.money_wide(cur.financier[2]), 0);
    let left = w.monetary.as_ref().expect("m").banks[3].reserves;
    assert!((left - (1.0 - q)).abs() < 1e-12);

    sell(&mut w, 2, 4 * moved);
    fx::step(&mut w);
    let p = w.monetary.as_ref().expect("m");
    assert_eq!(p.banks[3].regime, Regime::Float(RULE));
    assert_eq!(p.banks[3].reserves, 0.0);
    assert!(e(&w)[2] < 1.0);
}

#[test]
fn rates_and_expectations_survive_a_snapshot() {
    let mut w = with_rates(world(1.0), [0.06, 0.03, 0.024, 0.0]);
    sell(&mut w, 1, 1_000_000_000_000);
    for _ in 0..3 {
        fx::step(&mut w);
    }
    let bytes = canonical(7, &w);
    let fresh = world(1.0);
    let (_, back) = decode_canonical_with(&bytes, |d| State::restore(&fresh, d)).expect("decodes");
    assert_eq!(back.currencies, w.currencies);
    assert!(back.currencies.as_ref().expect("on").fx.is_some());
    assert_eq!(canonical(7, &back), bytes);
}
