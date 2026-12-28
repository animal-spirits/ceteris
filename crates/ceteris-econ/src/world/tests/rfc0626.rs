//! The tests of RFC 0626: sellers with more orders than goods ask at least their full cost.

use super::*;
use crate::full_cost::unit_costs;
use crate::sections::switch;

/// Last month's trade done, then every wage and price of an input `dearer` times what it was; orders `over` times what was made and
/// stocks at their targets (RFC 0664).
fn repriced(on: bool, dearer: f64, over: f64) -> (EconWorld, Vec<(usize, f64)>, Vec<f64>) {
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
    let (costs, last) = (unit_costs(&w), w.markets.price.clone());
    crate::systems::reprice(&mut w);
    (w, costs, last)
}

/// The price of a market that cannot fill a share of its orders moves by that share of the way to its new cost, up to the clip of
/// the price rule (RFC 0664); one that fills them all follows its orders.
#[test]
fn a_seller_short_of_goods_asks_its_cost() {
    let mut raised = 0;
    for (dearer, over) in [(1.1, 1.01), (10.0, 1.01), (10.0, 1e6)] {
        let (on, costs, last) = repriced(true, dearer, over);
        let (off, ..) = repriced(false, dearer, over);
        let clip = libm::exp(on.trade.c_max);
        for &(x, cost) in &costs {
            if !(on.markets.active[x] && on.markets.supply[x] > 0.0) {
                continue;
            }
            let (ruled, ask) = (off.markets.price[x], cost.min(last[x] * clip));
            let want = ruled + (1.0 - 1.0 / over) * (ask - ruled).max(0.0);
            let got = on.markets.price[x];
            assert!((got / want - 1.0).abs() < 1e-12, "market {x}: {got} {want}");
            raised += usize::from(want > ruled);
        }
        let (on, ..) = repriced(true, dearer, 0.99);
        let (off, ..) = repriced(false, dearer, 0.99);
        assert_eq!(on.markets.price, off.markets.price);
    }
    assert!(raised > 0);
}

/// The full cost moves one for one with wages and input prices, so inflation leaves it where it is relative to them.
#[test]
fn costs_scale_with_what_they_are_made_of() {
    let (w, ..) = repriced(true, 1.0, 1.0);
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
        let (w, ..) = repriced(on, 1.0, 1.0);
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
