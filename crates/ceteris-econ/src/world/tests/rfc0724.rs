//! The tests of RFC 0724: with `section.stock_credit` on, what merchants owe is their owners' loss only as far as the stock beyond
//! their usual one doesn't cover it.

use super::rfc0597::run;
use super::rfc0621::small_frictionless;
use super::*;
use crate::sections::switch;
use crate::sfc::LedgerView;
use crate::world::SALE;

const SECTION: &str = "section.stock_credit";

/// A frictionless world `months` after its households lost nine tenths of their money to an enterprise. Wages keep everyone at work,
/// so merchants buy more than they sell.
fn squeezed(on: bool, months: u32) -> EconWorld {
    let mut w = small_frictionless();
    switch(&mut w, "section.consumption", 1.0).unwrap();
    switch(&mut w, SECTION, f64::from(u8::from(on))).unwrap();
    w = run(w, 1);
    let to = w.layout.accounts.enterprise[0];
    for &pop in &w.layout.accounts.pop {
        w.ledger
            .transfer(SALE, pop, to, w.ledger.money(pop) / 10 * 9);
    }
    run(w, months)
}

#[test]
fn it_needs_savings() {
    let mut w = small_frictionless();
    let refused = switch(&mut w, SECTION, 1.0).unwrap_err().to_string();
    assert!(refused.contains("section.consumption"), "{refused}");
    assert!(w.stock_credit.is_none());
}

/// What province i's merchants owe, and what their stock beyond the usual one is worth at the month's prices, in minor units.
fn owed_and_worth(w: &EconWorld, i: usize) -> (i64, f64) {
    let ng = w.inputs.n_goods();
    let worth: f64 = (0..ng)
        .map(|g| {
            let usual = w.trade.coverage[g] * w.markets.demand[i * ng + g];
            (
                w.markets.inventory[i * ng + g] - usual,
                w.markets.price[i * ng + g],
            )
        })
        .filter(|&(stock, _)| stock > 0.0)
        .map(|(stock, price)| stock * price)
        .sum();
    let owed = -w.ledger.money(w.layout.accounts.market[i]);
    (owed, worth * MINOR_PER_UNIT)
}

#[test]
fn merchants_owe_no_more_than_their_stock_is_worth() {
    let w = squeezed(true, 3);
    let (owed, worth): (Vec<i64>, Vec<f64>) = (0..w.inputs.n_provinces())
        .map(|i| owed_and_worth(&w, i))
        .unzip();
    assert!(owed.iter().any(|&x| x > 0), "{owed:?}");
    for (i, (&x, &y)) in owed.iter().zip(&worth).enumerate() {
        assert!(x >= 0 && x as f64 <= y + 1.0, "{i}: {x} {y}");
    }
    let off = squeezed(false, 3);
    assert!((0..off.inputs.n_provinces()).all(|i| owed_and_worth(&off, i).0 == 0));
}

/// People don't pay for goods that lie in the warehouse: they keep that money.
#[test]
fn owners_do_not_pay_for_stock() {
    let kept = |on: bool| -> i64 {
        let w = squeezed(on, 3);
        (w.layout.accounts.pop.iter())
            .map(|&a| w.ledger.money(a))
            .sum()
    };
    let (on, off) = (kept(true), kept(false));
    assert!(on > off, "{on} {off}");
}

/// A loss on a service, which has no stock, reaches the owners in the same month.
#[test]
fn what_no_stock_covers_is_a_loss() {
    let mut w = squeezed(true, 1);
    let (market, ng) = (w.layout.accounts.market[0], w.inputs.n_goods());
    w.markets.inventory[..ng].fill(0.0);
    let to = w.layout.accounts.enterprise[0];
    w.ledger.transfer(SALE, market, to, 1_000);
    crate::systems::distribute(&mut w, 2);
    assert_eq!(w.ledger.money(market), 0);
}

/// Every sector's accounts close while merchants owe, and a snapshot keeps the section.
#[test]
fn the_matrices_close_and_a_snapshot_keeps_it() {
    let w = squeezed(true, 2);
    assert_eq!(round_trip(&w).1.stock_credit, w.stock_credit);
    let mut view = LedgerView::new(&w);
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    for _ in 0..6 {
        sim.step().unwrap_or_else(|v| panic!("{v}"));
        assert!(view.tick(sim.world()).unwrap().iter().all(|m| m.closes()));
    }
}
