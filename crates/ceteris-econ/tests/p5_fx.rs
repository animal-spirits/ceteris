//! The exchange-rate rule of system 231 (RFC 0366 build step 4; ADRs 0403 to 0407), called
//! directly on a world so each case sets the financier position and the rates it needs.

use std::sync::Arc;

use ceteris_core::sim::State;
use ceteris_core::snapshot::{canonical, decode_canonical_with};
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
    let w = EconWorld::new(
        Arc::new(small_world()),
        EconParams::default(),
        TradeParams::default(),
    )
    .with_currencies(vec![1, 1, 0, 2])
    .with_fx(gamma, 12.0);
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
    // e is numeraire per unit of c: the higher rate on currency 1 (0.5% a month against the
    // numeraire's 0.2%) is paid for by an expected depreciation, so it trades above its expectation
    let want = (1.0 + 0.005) / (1.0 + 0.002);
    assert_eq!(e(&w)[1], want);
    assert_eq!(e(&w)[0], 1.0);
    assert_eq!(e(&w)[2], 1.0 / 1.002);
}

#[test]
fn a_policy_rate_rise_moves_the_rate_along_the_differential() {
    // ADR 0228: a rise appreciates on impact, then the rate depreciates along the differential.
    // `rise` months at the higher own rate, then back to the numeraire's rate.
    let path = |i_c: f64, rise: usize| {
        let mut w = with_rates(world(0.0), [0.024, 0.0, 0.024, 0.0]);
        (0..6)
            .map(|t| {
                if t < rise {
                    w.monetary.as_mut().expect("m").rates[0] = i_c;
                } else {
                    w.monetary.as_mut().expect("m").rates[0] = 0.024;
                }
                fx::step(&mut w);
                e(&w)[1]
            })
            .collect::<Vec<_>>()
    };
    let (low, high) = (path(0.03, 1), path(0.06, 1));
    assert!(high[0] > low[0] && low[0] > 1.0, "{low:?} {high:?}");
    // the expectation sits below the impact rate by the differential, so the rate falls back
    assert!(high[1] < high[0], "{high:?}");
    assert!(
        high[1..].iter().all(|&e| e > 1.0 && e <= high[1]),
        "{high:?}"
    );
    // at equal rates nothing moves
    assert!(path(0.024, 6).iter().all(|&e| e == 1.0));
}

/// The financier of currency `c` is short `share` of the currency's annual base output Y_c(0),
/// so Gamma_c Q_c = -`share` at P184 = 1 and e_c = 1.
fn short(w: &mut EconWorld, c: usize, share: f64) {
    let cur = w.currencies.as_ref().expect("on");
    let y = 1.0 / cur.fx.as_ref().expect("fx").gamma[c];
    let unit = (1.0 / ceteris_econ::world::to_numeraire_wide(1)).round();
    sell(w, c, -((share * y * unit).round() as i64));
}

#[test]
fn a_surplus_position_inside_the_pole_appreciates_and_stays_positive() {
    let mut w = world(1.0);
    short(&mut w, 2, 0.5);
    fx::step(&mut w);
    let e = e(&w)[2];
    assert!((e - 2.0).abs() < 1e-6, "{e}");
}

/// The rule's pole (#1188): a surplus currency whose financier is short its annual base output
/// or more has no positive rate, and the step says so instead of posting a negative one.
#[test]
#[should_panic(expected = "at or past the pole of the rate rule")]
fn a_surplus_position_past_the_pole_is_refused() {
    let mut w = world(1.0);
    short(&mut w, 2, 1.5);
    fx::step(&mut w);
}

/// Held at 40% of annual base output, a short position revalued at each new rate carries the
/// rate to the pole in a few months with no further trade: the rule's own valuation loop
/// diverges past Gamma_c Q_c of about -0.38.
#[test]
#[should_panic(expected = "at or past the pole of the rate rule")]
fn a_held_surplus_position_runs_to_the_pole_by_its_own_revaluation() {
    let mut w = world(1.0);
    short(&mut w, 2, 0.4);
    for _ in 0..24 {
        fx::step(&mut w);
    }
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

fn peg(w: &mut EconWorld, reserves: i64) {
    let regime = Regime::HardPeg {
        anchor: 2,
        fallback: RULE,
        defence_premium: 0.0,
    };
    let p = w.monetary.as_mut().expect("monetary");
    p.banks[3] = CentralBank {
        regime,
        short_term_external_debt: 1.0,
    };
    w.endow_reserves(3, reserves);
}

/// Every currency's accounts sum to zero.
fn balanced(w: &EconWorld) -> bool {
    let cur = w.currencies.as_ref().expect("on");
    cur.balances(&w.ledger).iter().all(|&b| b == 0)
}

/// Country 3 pegs currency 2 to the numeraire at parity 1, so both legs of each trade are equal.
#[test]
fn a_peg_trades_the_position_against_its_reserves_then_breaks() {
    let mut w = with_rates(world(1.0), [0.024, 0.024, 0.024, 0.024]);
    let reserves = 10_000;
    peg(&mut w, reserves);
    let cur = w.currencies.as_ref().expect("on");
    let (res, fin, numeraire) = (cur.reserve[2], cur.financier[2], cur.financier[0]);
    let moved = 4_000;
    sell(&mut w, 2, moved);
    fx::step(&mut w);
    assert_eq!(e(&w)[2], 1.0);
    assert_eq!(w.ledger.money_wide(fin), 0);
    assert_eq!(w.ledger.money_wide(res), i128::from(reserves - moved));
    assert_eq!(w.ledger.money_wide(numeraire), i128::from(moved));
    assert!(balanced(&w));

    // an inflow: the bank sells its currency and buys reserves
    let mint = w.currencies.as_ref().expect("on").mint[2];
    w.ledger.transfer(MINT, fin, mint, moved);
    fx::step(&mut w);
    assert_eq!(e(&w)[2], 1.0);
    assert_eq!(w.ledger.money_wide(res), i128::from(reserves));
    assert!(balanced(&w));

    // an outflow beyond the reserves: the bank sells what is left, then floats
    sell(&mut w, 2, 4 * moved);
    fx::step(&mut w);
    let p = w.monetary.as_ref().expect("m");
    assert_eq!(p.banks[3].regime, Regime::Float(RULE));
    assert_eq!(w.ledger.money_wide(res), 0);
    assert_eq!(w.ledger.money_wide(fin), i128::from(4 * moved - reserves));
    assert!(e(&w)[2] < 1.0);
    assert!(balanced(&w));
}

/// Near 2^53 a defence the f64 test passes can cost one unit more than the reserves hold: the
/// bank then sells what it holds and floats, and its reserves never go negative (#1203 review).
#[test]
fn a_peg_never_spends_more_reserves_than_it_holds() {
    let mut w = with_rates(world(1.0), [0.024, 0.024, 0.024, 0.024]);
    let reserves = 9_007_199_254_740_995;
    peg(&mut w, reserves);
    let res = w.currencies.as_ref().expect("on").reserve[2];
    sell(&mut w, 2, reserves + 1);
    fx::step(&mut w);
    // one unit can stay: the odd balance has no f64 of its own
    assert!((0..=1).contains(&w.ledger.money_wide(res)));
    let p = w.monetary.as_ref().expect("m");
    assert_eq!(p.banks[3].regime, Regime::Float(RULE));
    assert!(balanced(&w));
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
