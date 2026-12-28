//! The tests of RFC 0670: with `section.markdowns` makers stop at a full warehouse, and their price falls while they stand idle.

use super::rfc0597::{run, world};
use super::*;
use crate::sections::switch;
use ceteris_trade::market::MARKDOWN_FROM;

/// The same world where the wage clears the labour market and people change jobs at once.
fn free() -> EconWorld {
    let inputs = Arc::new(crate::fixture::invest_world());
    EconWorld::new(inputs, EconParams::frictionless(), TradeParams::default())
}

/// A year of calm, then a stock of `times` the target in the first market of a traded good that keeps one, with the switch at
/// `on`; and the cell of that market.
fn stocked(mut w: EconWorld, times: f64, on: bool) -> (EconWorld, usize) {
    switch(&mut w, "section.markdowns", f64::from(u8::from(on))).unwrap();
    let mut w = run(w, 12);
    let (ng, nt) = (w.inputs.n_goods(), w.inputs.goods.traded);
    let i = (0..w.markets.price.len())
        .find(|&i| {
            let g = i % ng;
            g < nt
                && w.trade.coverage[g] > 0.0
                && !w.trade.stores(g)
                && w.markets.active[i]
                && w.markets.supply[i] > 0.0
        })
        .unwrap();
    let more = times * w.trade.coverage[i % ng] * w.markets.demand[i] - w.markets.inventory[i];
    let market = w.layout.accounts.market[i / ng];
    w.ledger.create(market, i % ng, more);
    w.markets.inventory[i] += more;
    (w, i)
}

/// What the market's makers make in the next month over what they made in the last one.
fn next(w: &EconWorld, i: usize) -> f64 {
    run(w.clone(), 1).markets.supply[i] / w.markets.supply[i]
}

/// At once where the wage clears the labour market, and as fast as enterprises let people go elsewhere.
#[test]
fn a_full_warehouse_stops_its_makers() {
    let made = |start: fn() -> EconWorld, on: bool| {
        let (w, i) = stocked(start(), 40.0, on);
        next(&w, i)
    };
    assert_eq!(made(free, true), 0.0);
    assert!(made(free, false) > 0.9);
    let (on, off) = (made(world, true), made(world, false));
    assert!(on < off - 0.1, "{on} {off}");
}

/// Where the wage clears the labour market nobody is out of work because every warehouse is full.
#[test]
fn full_warehouses_leave_nobody_without_work() {
    let jobs = |on: bool| {
        let (mut w, _) = stocked(free(), 1.0, on);
        let (ng, nt) = (w.inputs.n_goods(), w.inputs.goods.traded);
        for (p, &market) in w.layout.accounts.market.clone().iter().enumerate() {
            for g in 0..nt {
                let more = 40.0 * w.trade.coverage[g] * w.markets.demand[p * ng + g];
                w.ledger.create(market, g, more);
                w.markets.inventory[p * ng + g] += more;
            }
        }
        run(w, 1).employment.iter().sum::<f64>()
    };
    let (on, off) = (jobs(true), jobs(false));
    assert!((on / off - 1.0).abs() < 1e-6, "{on} {off}");
}

/// Nor are they where makers with room wait for inputs that the province itself makes to order.
#[test]
fn makers_short_of_local_inputs_leave_nobody_without_work() {
    let jobs = |on: f64| -> Vec<f64> {
        let (mut w, _) = super::rfc0649::squeezed(1.0);
        switch(&mut w, "section.markdowns", on).unwrap();
        (0..6)
            .map(|_| {
                w = run(w.clone(), 1);
                w.employment.iter().sum()
            })
            .collect()
    };
    for (month, (on, off)) in jobs(1.0).into_iter().zip(jobs(0.0)).enumerate() {
        assert!((on / off - 1.0).abs() < 1e-6, "{month}: {on} {off}");
    }
}

/// Orders above no output raise a price, unless the makers could make more than is ordered.
#[test]
fn the_price_of_idle_makers_falls() {
    let step = |spare: Spare| {
        let (mut w, i) = stocked(world(), 1.0, true);
        w.markets.supply[i] = 0.0;
        w.scratch.spare = vec![Spare::Times(1.0); w.markets.price.len()];
        w.scratch.spare[i] = spare;
        let before = w.markets.price[i];
        crate::systems::reprice(&mut w);
        libm::log(w.markets.price[i] / before)
    };
    let orders = {
        let (w, i) = stocked(world(), 1.0, true);
        w.markets.demand[i]
    };
    assert!(step(Spare::Times(1.0)) > 0.0);
    assert!(step(Spare::Units(3.0 * orders)) < -1e-3);
}

/// Where no warehouse of a province is full its makers do as before, and the price rule reads what they make.
#[test]
fn ordinary_stocks_do_not_notice_the_switch() {
    for start in [world(), free()] {
        let mut on = run(start, 12);
        let ng = on.inputs.n_goods();
        let full = |row: usize| {
            (row * ng..(row + 1) * ng).any(|i| {
                let target = on.trade.coverage[i % ng] * on.markets.demand[i];
                on.markets.active[i] && on.markets.inventory[i] > MARKDOWN_FROM * target
            })
        };
        let calm: Vec<usize> = (0..on.inputs.n_provinces()).filter(|&p| !full(p)).collect();
        assert!(calm.len() > 10, "{}", calm.len());
        let off = run(on.clone(), 1);
        switch(&mut on, "section.markdowns", 1.0).unwrap();
        let on = run(on, 1);
        for p in calm {
            for e in on.layout.enterprises(p) {
                assert_eq!(on.output[e], off.output[e]);
            }
            let row = p * ng..(p + 1) * ng;
            let made = |s: &Spare| *s == Spare::Times(1.0);
            assert!(on.scratch.spare[row].iter().all(made));
        }
    }
}

/// Before the first orders of a run no maker stops.
#[test]
fn a_run_opens_at_work() {
    let first = |on: f64| {
        let mut w = world();
        switch(&mut w, "section.markdowns", on).unwrap();
        run(w, 1).output
    };
    assert_eq!(first(1.0), first(0.0));
}
