//! RFC 0650: a run with investment starts at rest in every province.

use super::*;
use crate::sections::switch;
use crate::sfc::LedgerView;

/// The fixture with investment demand, with `sections` on.
fn invest(sections: &[&str]) -> EconWorld {
    let mut w = invest_world();
    for s in sections {
        switch(&mut w, s, 1.0).unwrap();
    }
    w
}

/// Per province and local good, orders over what is made, after `months`.
fn local_orders(w: EconWorld, months: u32) -> Vec<f64> {
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    sim.run_until(months).unwrap_or_else(|v| panic!("{v}"));
    let w = sim.world();
    let (ng, traded) = (w.inputs.n_goods(), w.inputs.goods.traded);
    (0..w.markets.supply.len())
        .filter(|x| x % ng >= traded && w.markets.supply[*x] > 0.0)
        .map(|x| w.markets.demand[x] / w.markets.supply[x])
        .collect()
}

/// The largest gap of `a` to `b`.
fn gap(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    (a.iter().zip(b)).fold(0.0, |m: f64, (a, b)| m.max((a - b).abs()))
}

/// The enterprises of each province order what its own pops invested.
#[test]
fn each_province_keeps_its_investment() {
    let mut w = invest_world();
    let (order, _) = w.capital_orders();
    let (invested, surplus) = w.invested_and_surplus();
    assert!(surplus.iter().all(|&s| s > 0.0));
    let mut ordered = vec![0.0; invested.len()];
    for (o, &i) in order.iter().zip(&w.inputs.enterprises.province) {
        ordered[i as usize] += o;
    }
    for (i, (a, b)) in ordered.iter().zip(&invested).enumerate() {
        assert!((a - b).abs() <= 1e-9 * b, "province {i}: {a} of {b}");
    }
}

/// Switched on, investment changes no province's orders of a local good in the first month.
#[test]
fn investment_opens_at_rest() {
    let far = gap(
        &local_orders(invest(&["section.capital"]), 1),
        &local_orders(invest(&[]), 1),
    );
    assert!(far < 1e-4, "{far}");
}

/// Every household of a country gives up the same share of its income for the investment, whatever it owns.
#[test]
fn every_household_saves_the_same_share() {
    let income = |sections: &[&str]| {
        let mut sim = Sim::new(
            invest(sections),
            crate::systems::schedule(),
            crate::systems::SEED,
        );
        sim.step().unwrap_or_else(|v| panic!("{v}"));
        sim.world().income.clone()
    };
    let (off, on) = (income(&[]), income(&["section.capital"]));
    let w = invest(&[]);
    for pops in &w.layout.country_pops {
        let left = |&k: &u32| on[k as usize] / off[k as usize];
        let first = left(&pops[0]);
        assert!(first < 0.95, "{first}");
        for k in pops {
            assert!(
                (left(k) - first).abs() < 0.005,
                "pop {k}: {} of {first}",
                left(k)
            );
        }
    }
}

/// An enterprise whose base surplus does not cover what it invests gets the rest from its country's owners, and every
/// sector's accounts close.
#[test]
fn owners_pay_for_what_a_surplus_does_not_cover() {
    let run = |own: f64| {
        let mut w = invest(&["section.capital"]);
        let account = w.layout.accounts.enterprise[0];
        w.capital.as_mut().unwrap().own[0] = own;
        let mut view = LedgerView::new(&w);
        let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        sim.step().unwrap_or_else(|v| panic!("{v}"));
        assert!(view.tick(sim.world()).unwrap().iter().all(|m| m.closes()));
        let c = sim.world().capital.as_ref().unwrap().external(0);
        (c, to_numeraire(sim.world().ledger.money(account)))
    };
    let (none, before) = run(2.0);
    let (part, after) = run(0.25);
    assert_eq!((none, part), (0.0, 0.75));
    assert!(after > before, "{after} against {before}");
}
