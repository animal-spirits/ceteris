//! The tests of RFC 0626: sellers with more orders than goods ask at least their full cost.

use super::*;
use crate::full_cost::unit_costs;
use crate::sections::switch;

/// Last month's trade done, then every wage and price of an input `dearer` times what it was; orders `over` times what was made and
/// stocks at their targets (RFC 0664).
fn repriced(on: bool, dearer: f64, over: f64) -> (EconWorld, Vec<(usize, f64)>) {
    let mut w = invest_world();
    switch(&mut w, "section.full_cost", f64::from(u8::from(on))).unwrap();
    let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    s.run_until(1).unwrap_or_else(|v| panic!("{v}"));
    let mut w = s.world().clone();
    w.wage.iter_mut().for_each(|x| *x *= dearer);
    w.price_index.iter_mut().for_each(|x| *x *= dearer);
    let supply = w.markets.supply.clone();
    for (d, q) in w.markets.demand.iter_mut().zip(supply) {
        *d = over * q;
    }
    let ng = w.inputs.n_goods();
    for x in 0..w.markets.price.len() {
        w.markets.inventory[x] = w.trade.coverage[x % ng] * w.markets.demand[x];
    }
    let costs = unit_costs(&w);
    crate::systems::reprice(&mut w);
    (w, costs)
}

/// The price of a market that cannot fill a share of its orders moves by that share of the way to its new cost, however far
/// that is (RFCs 0664 and 0682); one that fills them all follows its orders.
#[test]
fn a_seller_short_of_goods_asks_its_cost() {
    let mut raised = 0;
    for (dearer, over) in [(1.1, 1.01), (10.0, 1.01), (10.0, 1e6)] {
        let (on, costs) = repriced(true, dearer, over);
        let (off, _) = repriced(false, dearer, over);
        for &(x, cost) in &costs {
            if !(on.markets.active[x] && on.markets.supply[x] > 0.0) {
                continue;
            }
            let ruled = off.markets.price[x];
            let want = ruled + (1.0 - 1.0 / over) * (cost - ruled).max(0.0);
            let got = on.markets.price[x];
            assert!((got / want - 1.0).abs() < 1e-12, "market {x}: {got} {want}");
            raised += usize::from(want > ruled);
        }
        let (on, _) = repriced(true, dearer, 0.99);
        let (off, _) = repriced(false, dearer, 0.99);
        assert_eq!(on.markets.price, off.markets.price);
    }
    assert!(raised > 0);
}

/// RFC 0682: where the makers of a province's local goods need each other's goods and one good's price has run far ahead, the
/// prices of the others are back at their costs in months, though the first goes on rising by the clip. Held to the clip they rise
/// beside it and stay below cost for good, so nobody makes them.
#[test]
fn makers_that_need_each_other_catch_up() {
    let mut w = repriced(true, 1.0, 1.0).0;
    let (inp, ng) = (w.inputs.clone(), w.inputs.n_goods());
    let ahead = inp.goods.traded;
    w.markets.price[ahead] *= libm::exp(8.0);
    let behind = |w: &EconWorld| -> f64 {
        (unit_costs(w).iter())
            .filter(|(x, _)| x / ng == 0 && *x > ahead)
            .map(|&(x, cost)| libm::log(cost / w.markets.price[x]))
            .fold(f64::NEG_INFINITY, f64::max)
    };
    w.refresh_price_index();
    assert!(behind(&w) > 4.0, "{}", behind(&w));
    for _ in 0..12 {
        w.refresh_price_index();
        for (d, q) in w.markets.demand.iter_mut().zip(&w.markets.supply) {
            *d = 1e6 * q;
        }
        crate::systems::reprice(&mut w);
    }
    assert!(behind(&w) < 0.1, "{}", behind(&w));
}

/// The full cost moves one for one with wages and input prices, so inflation leaves it where it is relative to them.
#[test]
fn costs_scale_with_what_they_are_made_of() {
    let (w, _) = repriced(true, 1.0, 1.0);
    let mut twice = w.clone();
    twice.wage.iter_mut().for_each(|x| *x *= 2.0);
    twice.price_index.iter_mut().for_each(|x| *x *= 2.0);
    for ((_, a), (_, b)) in unit_costs(&w).into_iter().zip(unit_costs(&twice)) {
        assert_eq!((2.0 * a).to_bits(), b.to_bits());
    }
}

#[test]
fn the_switch_survives_a_snapshot() {
    for on in [false, true] {
        let (w, _) = repriced(on, 1.0, 1.0);
        let (_, back) = round_trip(&w);
        assert_eq!(back.full_cost, on);
    }
}

/// RFC 0664: a seller that can fill its orders from its spare stock is not short, and follows its orders; one whose stock is at its
/// target is.
#[test]
fn spare_stock_fills_orders() {
    for (months, asks) in [(1.0, true), (5.0, false)] {
        let mut w = repriced(true, 1.0, 1.01).0;
        w.wage.iter_mut().for_each(|x| *x *= 1.1);
        w.price_index.iter_mut().for_each(|x| *x *= 1.1);
        let ng = w.inputs.n_goods();
        for x in 0..w.markets.price.len() {
            w.markets.inventory[x] = months * w.trade.coverage[x % ng] * w.markets.demand[x];
        }
        let mut off = w.clone();
        off.full_cost = false;
        crate::systems::reprice(&mut w);
        crate::systems::reprice(&mut off);
        let raised = (0..w.markets.price.len())
            .filter(|x| w.trade.coverage[x % ng] > 0.0)
            .filter(|&x| w.markets.price[x] > off.markets.price[x])
            .count();
        assert_eq!(raised > 0, asks, "{months} times the target: {raised}");
    }
}

/// RFC 0665: normal employment follows the workforce of the province, and with it the cost of orders beyond it.
#[test]
fn normal_employment_follows_the_workforce() {
    let mut w = repriced(true, 1.0, 1.0).0;
    w.markets.demand.iter_mut().for_each(|x| *x *= 100.0);
    let labour_at = |w: &EconWorld, size: f64| -> Vec<f64> {
        let (inp, rho) = (&*w.inputs, crate::production::rho(w.params.sigma_fl));
        (0..inp.n_enterprises())
            .map(|e| {
                let (a, l0) = crate::systems::tech(inp, &w.scratch.drift, &w.scratch.cap, e);
                let (va0, s_l) = (inp.enterprises.va0[e], inp.ent_s_l(e));
                let i = inp.enterprises.province[e] as usize;
                let more = crate::production::marginal_value_added(a, va0, l0, s_l, rho, size * l0);
                w.layout.a_va[e] * w.wage[i] / more
            })
            .collect()
    };
    let opening = unit_costs(&w);
    for size in [0.5, 2.0] {
        let mut other = w.clone();
        other.people.supply.iter_mut().for_each(|x| *x *= size);
        let (was, now) = (labour_at(&w, 1.0), labour_at(&w, size));
        for (e, ((_, a), (_, b))) in opening.iter().zip(unit_costs(&other)).enumerate() {
            assert!((b - a - (now[e] - was[e])).abs() < 1e-12 * a, "{size}: {e}");
        }
    }
}

/// The costs that are left out move no price by a bit (#2200): with them and without every price comes out the same, whatever the
/// wages, the prices of inputs, the orders and the workforce are.
#[test]
fn costs_that_raise_no_price_are_left_out() {
    let (mut left_out, mut raised) = (0, 0);
    let cases = [
        (1.0, 1.0),
        (1.0, 1.01),
        (1.1, 1.01),
        (0.9, 1.5),
        (3.0, 0.5),
        (10.0, 1e6),
    ];
    for (j, (dearer, over)) in cases.into_iter().enumerate() {
        for (stocked, people) in [(false, 1.0), (true, 1.0), (false, 0.8), (true, 1.7)] {
            let (mut w, _) = repriced(false, dearer, over);
            w.stocked_prices = stocked;
            w.people.supply.iter_mut().for_each(|x| *x *= people);
            for (x, price) in w.markets.price.iter_mut().enumerate() {
                *price *= [1.0, 0.7, 1.3, 2.0][(x + j) % 4];
            }
            let (all, needed) = (unit_costs(&w), crate::full_cost::raising_costs(&w));
            let mut short = w.clone();
            crate::full_cost::raise(&mut short, &needed);
            let before = w.markets.price.clone();
            crate::full_cost::raise(&mut w, &all);
            assert_eq!(
                w.markets.price, short.markets.price,
                "{dearer} {over} {stocked} {people}"
            );
            left_out += all.len() - needed.len();
            raised += (before.iter().zip(&w.markets.price))
                .filter(|(a, b)| a != b)
                .count();
        }
    }
    assert!(
        left_out > 100 && raised > 100,
        "{left_out} left out, {raised} raised"
    );
}
