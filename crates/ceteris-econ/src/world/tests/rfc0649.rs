//! The tests of RFC 0649: with `section.output_target` on a local good, which keeps no stock, is paid for when it is sold.

use super::rfc0597::run;
use super::rfc0621::small_frictionless;
use super::*;
use crate::sections::switch;
use crate::sfc::LedgerView;
use crate::world::SALE;

/// A frictionless world a month after its households lost nine tenths of their money to an enterprise, and the prices of that
/// month. Wages keep everyone at work, so services are made that nobody buys.
pub(super) fn squeezed(on: f64) -> (EconWorld, Vec<f64>) {
    let mut w = small_frictionless();
    switch(&mut w, "section.output_target", on).unwrap();
    w = run(w, 1);
    let to = w.layout.accounts.enterprise[0];
    for &pop in &w.layout.accounts.pop {
        w.ledger
            .transfer(SALE, pop, to, w.ledger.money(pop) / 10 * 9);
    }
    let price = w.markets.price.clone();
    (run(w, 1), price)
}

/// Of the local market that sells the smallest part of what is made for it: that part, and what its enterprises earn over the
/// value of what they made.
fn least_sold(on: f64) -> (f64, f64) {
    let (w, price) = squeezed(on);
    let (nt, ng) = (w.inputs.goods.traded, w.inputs.n_goods());
    (0..w.inputs.n_provinces())
        .flat_map(|i| (nt..ng).map(move |g| (i, g)))
        .map(|(i, g)| {
            let of = |x: &[f64]| -> f64 {
                (w.layout.enterprises(i))
                    .filter(|&e| usize::from(w.inputs.enterprises.good[e]) == g)
                    .map(|e| x[e])
                    .sum()
            };
            let (cell, made) = (i * ng + g, of(&w.output));
            (
                w.markets.sales[cell] / made,
                of(&w.sales) / (price[cell] * made),
            )
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap()
}

#[test]
fn a_service_earns_what_it_sells() {
    let (sold, earned) = least_sold(1.0);
    assert!(sold < 0.8, "{sold}");
    assert!((earned - sold).abs() < 1e-9, "{earned} {sold}");
    let (_, earned) = least_sold(0.0);
    assert!((earned - 1.0).abs() < 1e-9, "{earned}");
}

/// The loss of a service that nobody bought stays with the enterprise that made it.
#[test]
fn owners_do_not_pay_for_unsold_services() {
    let owed = |on: f64| {
        let (w, _) = squeezed(on);
        let owed =
            |ids: &[AccountId]| -> i64 { ids.iter().map(|&a| w.ledger.money(a).min(0)).sum() };
        [
            owed(&w.layout.accounts.pop),
            owed(&w.layout.accounts.enterprise),
        ]
    };
    let ([pops, firms], [pops_off, firms_off]) = (owed(1.0), owed(0.0));
    assert!(pops > pops_off, "{pops} {pops_off}");
    assert!(firms < firms_off, "{firms} {firms_off}");
}

/// Every sector's accounts close while services go unsold.
#[test]
fn the_matrices_close() {
    let (w, _) = squeezed(1.0);
    let mut view = LedgerView::new(&w);
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    for _ in 0..6 {
        sim.step().unwrap_or_else(|v| panic!("{v}"));
        assert!(view.tick(sim.world()).unwrap().iter().all(|m| m.closes()));
    }
}
