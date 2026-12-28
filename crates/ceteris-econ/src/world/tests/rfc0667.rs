//! The tests of RFC 0667: scarce local goods are shared by contract.

use super::*;
use crate::sections::switch;

fn on(mut w: EconWorld) -> EconWorld {
    switch(&mut w, "section.contract_shares", 1.0).unwrap();
    w
}

fn off(mut w: EconWorld) -> EconWorld {
    switch(&mut w, "section.contract_shares", 0.0).unwrap();
    w
}

fn after(w: EconWorld, months: u32) -> EconWorld {
    let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    s.run_until(months).unwrap_or_else(|v| panic!("{v}"));
    s.world().clone()
}

/// A calm run, where no local good is short, is the same with the section on.
#[test]
fn a_calm_run_is_unchanged() {
    let (off, first) = (
        after(off(invest_world()), 12),
        after(on(invest_world()), 12),
    );
    assert_eq!(off.output, first.output);
    assert_eq!(off.markets.price, first.markets.price);
}

/// At the opening the enterprises of a province use no more of a local good than its producer leaves, which the shares by
/// contract rest on.
#[test]
fn the_opening_covers_its_own_use() {
    for w in [invest_world(), world()] {
        let (inp, lay) = (w.inputs(), w.layout());
        for i in 0..inp.n_provinces() {
            let opening = crate::local::opening(inp, lay, i);
            let p = crate::local::Province::new(inp, lay, &w.ledger, i, &opening, false);
            for j in 0..p.n_local() {
                let used: f64 = (opening.iter().enumerate())
                    .map(|(u, y)| p.coef[u][j] * y)
                    .sum();
                let left = p.producer[j].map_or(0.0, |m| (1.0 - p.own[j]) * opening[m]);
                assert!(
                    used <= left * (1.0 + 1e-9),
                    "province {i}, good {j}: {used} of {left}"
                );
            }
        }
    }
}

/// Where a local good stops being made, its price below what its inputs cost, the enterprises that cannot work without it order
/// no more of it than they can use. With full cost on, what they went without lifts its price toward its cost.
#[test]
fn what_enterprises_lack_lifts_its_price_to_its_cost() {
    let mut stopped = invest_world();
    let lay = stopped.layout().clone();
    let k = stopped.inputs().goods.traded;
    stopped.markets.price[k] = 1e-3;
    stopped.price_index[k] = 1e-3;
    for e in lay.enterprises(0) {
        let account = lay.accounts.enterprise[e];
        let held = stopped.ledger.goods(account, k);
        stopped.ledger.destroy(account, k, held);
    }
    switch(&mut stopped, "section.full_cost", 1.0).unwrap();
    let month = |mut w: EconWorld| -> (f64, f64) {
        crate::systems::labour(&mut w);
        crate::systems::produce(&mut w);
        crate::systems::demand(&mut w);
        crate::systems::clear(&mut w);
        // a maker that fills every order it gets
        w.markets.supply[k] = w.markets.demand[k];
        crate::systems::reprice(&mut w);
        (w.markets.demand[k], w.markets.price[k])
    };
    let (without, with) = (month(off(stopped.clone())), month(on(stopped)));
    assert!(with.0 <= without.0, "{with:?} {without:?}");
    assert!(with.1 > without.1, "{with:?} {without:?}");
}

#[test]
fn the_section_survives_a_snapshot() {
    let (_, back) = round_trip(&on(invest_world()));
    assert!(back.contract_shares);
}
