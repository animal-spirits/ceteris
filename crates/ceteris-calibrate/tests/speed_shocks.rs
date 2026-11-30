//! P9 Branch E2 shock harness (ADRs 0424, 0425) on the P2 fixture: the branches fork, the
//! shocks land and the gaps give finite half-lives that move with the speed they measure.

use std::sync::Arc;

use ceteris_calibrate::speed_shocks::{Window, inventory_half_life, price_half_life};
use ceteris_core::sim::Sim;
use ceteris_econ::EconWorld;
use ceteris_econ::fixture::small_world;
use ceteris_econ::params::EconParams;
use ceteris_trade::TradeParams;

fn build(trade: TradeParams) -> impl Fn() -> Sim<EconWorld> {
    move || {
        EconWorld::sim(
            Arc::new(small_world()),
            EconParams::default(),
            trade.clone(),
        )
    }
}

const WINDOW: Window = Window {
    fork: 24,
    months: 48,
};

#[test]
fn demand_shift_gives_a_price_half_life_that_shortens_with_kappa1() {
    let slow = price_half_life(build(TradeParams::default()), 0, WINDOW).unwrap();
    eprintln!("default kappa1: {slow:?}");
    let fast_trade = TradeParams {
        kappa1: 2.0 * TradeParams::default().kappa1,
        ..TradeParams::default()
    };
    let fast = price_half_life(build(fast_trade), 0, WINDOW).unwrap();
    eprintln!("2 x kappa1: {fast:?}");
    assert!(slow.markets > 0 && fast.markets > 0);
    assert!(fast.median.unwrap() < slow.median.unwrap());
}

#[test]
fn inventory_shock_gives_a_finite_half_life_that_shortens_with_kappa2() {
    let trade = TradeParams {
        kappa2: 0.1,
        ..TradeParams::default()
    };
    let h = inventory_half_life(build(trade), 0, WINDOW).unwrap();
    eprintln!("kappa2 0.1: {h:?}");
    let off = inventory_half_life(build(TradeParams::default()), 0, WINDOW).unwrap();
    eprintln!("kappa2 default: {off:?}");
    assert!(h.markets > 0);
    assert!(h.median.is_some_and(|m| m.is_finite() && m > 0.0));
    assert!(h.median.unwrap() < off.median.unwrap());
}
