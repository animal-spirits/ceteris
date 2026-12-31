//! RFC 0719: prices react by how much their makers answer.

use super::rfc0681::{after, with};
use super::*;
use crate::fixture::invest_world;

/// A market's reactions are those of the opening times J of the opening over J now, where its makers have lost workers; never more; and
/// they are left alone where sectors grow alike. The makers' answer is that of the workers they have and of what bought goods leave of
/// their price.
#[test]
fn reactions_follow_the_makers() {
    let mut inp = invest_world();
    let n = inp.n_provinces() * inp.n_goods();
    let ent = &inp.enterprises;
    let answer = |e: usize| {
        let s_l = inp.ent_s_l(e);
        EconParams::default().sigma_fl * s_l / ((1.0 - s_l) * ent.a_va[e])
    };
    let mut supply = vec![0.0f64; n];
    let cell = |e: usize| ent.province[e] as usize * inp.n_goods() + usize::from(ent.good[e]);
    for e in 0..inp.n_enterprises() {
        supply[cell(e)] = supply[cell(e)].max(answer(e));
    }
    let cells: Vec<usize> = (0..inp.n_enterprises()).map(cell).collect();
    let free = || [vec![f64::INFINITY; n], vec![f64::INFINITY; n]];
    inp.market_elasticity = Some(crate::inputs::MarketElasticity {
        demand: vec![3.9; n],
        supply: supply.clone(),
        limit: free(),
        anchored_limit: free(),
        good_limit: free(),
        nominal_limit: free(),
        stock: [free(), free()],
        blocks: None,
    });
    let world = EconWorld::new(Arc::new(inp), EconParams::default(), TradeParams::default());
    let mut w = after(with(world, &["section.growth"]), 1);
    assert_eq!(w.eased_reactions(), None);
    crate::sections::switch(&mut w, "section.sector_growth", 1.0).unwrap();
    let workers = |w: &EconWorld, e: usize| {
        crate::systems::tech(&w.inputs, &w.scratch.drift, &w.scratch.cap, e).1
    };
    let of = |w: &mut EconWorld, part: f64| {
        for e in 0..cells.len() {
            w.employment[e] = part * workers(w, e);
        }
        w.eased_reactions().unwrap()
    };
    // `left` of each maker's price is there for pay and profit, as a part of what it was at the opening
    let leave = |w: &mut EconWorld, left: f64| {
        let ng = w.inputs.n_goods();
        for (e, &cell) in cells.iter().enumerate() {
            let row = &w.price_index[cell / ng * ng..][..ng];
            let paid: f64 = (w.layout.coef[e].iter().zip(row))
                .filter(|(a, _)| **a > 0.0)
                .map(|(a, p)| a * p)
                .sum();
            w.markets.price[cell] = paid / (1.0 - left * w.inputs.enterprises.a_va[e]);
        }
    };
    leave(&mut w, 1.0);
    for part in [1.0, 1.5] {
        let by = of(&mut w, part);
        assert!(by.iter().all(|x| (x - 1.0).abs() < 1e-12), "{part}");
    }
    let (eta, sigma) = (w.params.eta, w.params.sigma_fl);
    let j = |eps: f64| 3.9 + eta * eps / (2.0 - eta);
    for (part, left) in [(0.1, 1.0), (1.0, 0.3), (0.1, 0.3)] {
        leave(&mut w, left);
        let by = of(&mut w, part);
        for &i in &cells {
            // with sigma below 1 pay over profit rises as workers leave
            let now = supply[i] * libm::pow(part, (sigma - 1.0) / sigma) / left;
            let due = j(supply[i]) / j(now);
            assert!(due < 0.99 && (by[i] - due).abs() < 1e-9, "{i}: {}", by[i]);
        }
    }
}

/// Where prices look at warehouses a market with more orders than it made asks its cost only for the orders that neither what it made nor
/// its stock can fill. An empty warehouse is as before.
#[test]
fn sellers_with_goods_in_store_are_not_short() {
    let priced = |stocked: f64, stock: f64| {
        let world = EconWorld::new(
            Arc::new(invest_world()),
            EconParams::default(),
            TradeParams::default(),
        );
        let mut w = after(world, 1);
        crate::sections::switch(&mut w, "section.stocked_prices", stocked).unwrap();
        let ng = w.inputs.n_goods();
        let g = (0..ng).find(|&g| w.trade.coverage[g] > 0.0).unwrap();
        let x = (0..w.markets.price.len())
            .find(|&x| x % ng == g && w.markets.active[x] && w.markets.supply[x] > 0.0)
            .unwrap();
        w.markets.demand[x] = 1.2 * w.markets.supply[x];
        assert!(w.trade.coverage[g] > 0.2);
        w.markets.inventory[x] = stock * w.markets.demand[x];
        let was = w.markets.price[x];
        crate::full_cost::raise(&mut w, &[(x, 2.0 * was)]);
        w.markets.price[x] / was - 1.0
    };
    let short = 1.0 - 1.0 / 1.2;
    for (stocked, stock, due) in [
        (0.0, 0.1, short),
        (1.0, 0.0, short),
        (1.0, 0.1, short - 0.1),
        (1.0, 0.2, 0.0),
    ] {
        let rise = priced(stocked, stock);
        assert!((rise - due).abs() < 1e-12, "{stocked} {stock}: {rise}");
    }
}

/// Where prices look at warehouses sellers cut the price only of the stock that half a year of orders does not clear, by as much for each
/// unit beyond it as without the section.
#[test]
fn sellers_whose_orders_clear_the_stock_do_not_cut_the_price() {
    use ceteris_trade::market::{CLEARED_IN, MARKDOWN, MARKDOWN_FROM};
    // `part` of the orders made in the month, and the stock: what six months take of it, and `times` the target
    let step = |marks: f64, part: f64, times: f64| {
        let world = EconWorld::new(
            Arc::new(invest_world()),
            EconParams::default(),
            TradeParams::default(),
        );
        let mut w = after(world, 1);
        crate::sections::switch(&mut w, "section.stocked_prices", 1.0).unwrap();
        crate::sections::switch(&mut w, "section.markdowns", marks).unwrap();
        // the stock term stays out of the comparison
        Arc::make_mut(&mut w.layout).inventory_gain.fill(0.0);
        let ng = w.inputs.n_goods();
        let x = (0..w.markets.price.len())
            .find(|&x| w.trade.coverage[x % ng] > 0.0 && w.markets.active[x])
            .unwrap();
        w.markets.demand[x] = w.markets.supply[x];
        w.markets.supply[x] *= part;
        let taken = CLEARED_IN * (1.0 - part);
        w.markets.inventory[x] = (taken + times * w.trade.coverage[x % ng]) * w.markets.demand[x];
        let was = w.markets.price[x];
        crate::systems::reprice_rule(&mut w);
        libm::log(w.markets.price[x] / was)
    };
    for made in [0.5, 1.0] {
        let below = MARKDOWN_FROM - 0.01;
        assert_eq!(step(1.0, made, below), step(0.0, made, below));
        for (times, part) in [(1.5, 0.5), (2.0, 1.0), (9.0, 1.0)] {
            let cut = step(1.0, made, times * MARKDOWN_FROM);
            assert!(
                (cut + part * MARKDOWN).abs() < 1e-3,
                "{made} {times}: {cut}"
            );
        }
    }
}
