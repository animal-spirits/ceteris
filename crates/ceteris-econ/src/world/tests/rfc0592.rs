//! The tests of RFC 0592: sellers with far too much stock cut its price until it clears.

use super::*;
use crate::sections::switch;
use ceteris_trade::market::{MARKDOWN, MARKDOWN_FROM};

/// A traded good's market that sells what it makes, with `times` its target stock, the switch at `on`.
fn world(times: f64, on: bool) -> (EconWorld, usize) {
    let inputs = Arc::new(crate::fixture::invest_world());
    let w = EconWorld::new(inputs, EconParams::default(), TradeParams::default());
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    sim.run_until(2).unwrap_or_else(|v| panic!("{v}"));
    let mut w = sim.world().clone();
    switch(&mut w, "section.markdowns", f64::from(u8::from(on))).unwrap();
    let (n, cover) = (w.trade.goods.n(), w.trade.coverage.clone());
    let i = (0..w.markets.price.len())
        .find(|&i| cover[i % n] > 0.0 && w.markets.active[i] && w.markets.demand[i] > 0.0)
        .unwrap();
    w.markets.supply[i] = w.markets.demand[i];
    w.markets.inventory[i] = times * cover[i % n] * w.markets.demand[i];
    (w, i)
}

/// The log change of the market's price in one repricing.
fn step(times: f64, on: bool) -> f64 {
    let (mut w, i) = world(times, on);
    let before = w.markets.price[i];
    crate::systems::reprice_rule(&mut w);
    libm::log(w.markets.price[i] / before)
}

#[test]
fn excess_stock_is_marked_down() {
    let calm = step(1.0, false);
    assert!(calm.abs() < 1e-3, "{calm}");
    for times in [0.0, 1.0, MARKDOWN_FROM] {
        assert_eq!(step(times, true), step(times, false));
    }
    assert_eq!(step(40.0, false), calm);
    let near = |x: f64, y: f64| assert!((x - y).abs() < 1e-3, "{x} {y}");
    near(step(1.5 * MARKDOWN_FROM, true), -0.5 * MARKDOWN);
    near(step(2.0 * MARKDOWN_FROM, true), -MARKDOWN);
    near(step(40.0, true), -MARKDOWN);
}

#[test]
fn markdowns_survive_a_snapshot() {
    for on in [false, true] {
        let (w, _) = world(5.0, on);
        let (_, back) = round_trip(&w);
        assert_eq!(back.markets, w.markets);
    }
}
