//! The tests of RFC 0597: enterprises borrow for their capital, pops' deposits pay for it, and banks stop at their
//! minimum capital.

use super::rfc0589::united_states;
use super::*;
use crate::banks::{Book, DEBT_ADJUSTMENT, MINIMUM};
use crate::sections::switch;
use crate::sfc::{BANKS, DEPOSITS, ENTERPRISES, HOUSEHOLDS, LOANS, LedgerView};

pub(crate) fn world() -> EconWorld {
    let mut inputs = crate::fixture::invest_world();
    inputs.goods.name[8] = "Construction".into();
    inputs.banks = Some(Arc::new(vec![Some(united_states()); inputs.n_countries()]));
    let (params, trade) = (EconParams::default(), TradeParams::default());
    let mut w = EconWorld::new(Arc::new(inputs), params, trade);
    for s in [
        "section.capital",
        "section.investment_rule",
        "section.banks",
    ] {
        switch(&mut w, s, 1.0).unwrap();
    }
    w
}

pub(crate) fn run(w: EconWorld, ticks: u32) -> EconWorld {
    let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    s.run_until(ticks).unwrap_or_else(|v| panic!("{v}"));
    s.world().clone()
}

/// Country 0's enterprises.
fn mine(w: &EconWorld) -> Vec<usize> {
    let inp = &w.inputs;
    (0..inp.n_enterprises())
        .filter(|&e| inp.country_of(inp.enterprises.province[e] as usize) == 0)
        .collect()
}

fn owed(w: &EconWorld) -> i128 {
    let banks = w.banks.as_ref().unwrap();
    mine(w).iter().map(|&e| i128::from(banks.loans[e])).sum()
}

fn book(w: &EconWorld) -> &Book {
    w.banks.as_ref().unwrap().books[0].as_ref().unwrap()
}

/// Doubles or halves the leverage that country 0's enterprises aim for.
fn aim(w: &mut EconWorld, times: f64) {
    for e in mine(w) {
        w.banks.as_mut().unwrap().leverage[e] *= times;
    }
}

/// Loans close a quarter of the gap to their target in a year, the matrices close every month with the loans and the
/// deposits in them, and the money of the world does not change.
#[test]
fn deposits_fund_the_loans_that_enterprises_take() {
    for times in [2.0, 0.5] {
        let before = run(world(), 6);
        let mut w = before.clone();
        aim(&mut w, times);
        let calm = owed(&run(before.clone(), 12));
        let accounts = w.ledger.n_accounts();
        let money = |w: &EconWorld| -> i128 {
            (0..accounts)
                .map(|a| w.ledger.money_wide(AccountId(a as u32)))
                .sum()
        };
        let had = money(&w);
        let mut view = LedgerView::new(&w);
        let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        for _ in 0..12 {
            sim.step().unwrap_or_else(|v| panic!("{v}"));
            for m in view.tick(sim.world()).unwrap() {
                assert!(m.closes());
                let lent = m.acquired[LOANS][BANKS];
                assert_eq!(lent, -m.acquired[LOANS][ENTERPRISES]);
                // banks pay deposits back with money they hold idle (RFC 0603)
                assert!(m.acquired[DEPOSITS][HOUSEHOLDS] <= lent);
                // the loans that banks lose in an ordinary month (RFC 0603)
                assert!(m.revalued[LOANS][BANKS] <= 0);
                assert_eq!(m.revalued[LOANS][BANKS], -m.revalued[LOANS][ENTERPRISES]);
            }
        }
        let w = sim.world();
        assert_eq!(money(w), had);
        assert_eq!(owed(w), book(w).loans.iter().sum::<i128>());
        let moved = owed(w) as f64 / calm as f64 - 1.0;
        let expected = DEBT_ADJUSTMENT * (times - 1.0);
        assert!((moved / expected - 1.0).abs() < 0.15, "{times}: {moved}");
    }
}

/// Banks lend as far as their capital stays at the minimum, in the archetypes' shares of 2000.
#[test]
fn banks_at_their_minimum_capital_do_not_lend() {
    let terms = united_states().archetypes;
    let mut full = Book::open(terms, 1_000_000);
    let mut poor = full.clone();
    for a in 0..poor.equity.len() {
        poor.equity[a] = (poor.loans[a] as f64 * MINIMUM) as i128;
    }
    assert_eq!(full.lend(10_000, 0).0, 10_000);
    let kept = poor.account();
    assert!(poor.lend(10_000, 0).0 < 10);
    // what is paid back can be lent again
    poor.repay(5_000, 0);
    let (again, _) = poor.lend(10_000, 0);
    assert!((4_000..=5_000).contains(&again), "{again}");
    assert_eq!(poor.account(), kept);
    for (l, e) in poor.loans.iter().zip(&poor.equity) {
        assert!(*l as f64 * MINIMUM <= *e as f64 + 1.0);
    }
}

/// An enterprise that ends its months overdrawn places smaller orders the next quarter, and its neighbours do not.
#[test]
fn an_enterprise_that_cannot_pay_orders_less() {
    let orders = |hit: bool| {
        let mut w = run(world(), 15);
        let e = mine(&w)[0];
        if hit {
            let to = w.layout.accounts.government[0];
            let from = w.layout.accounts.enterprise[e];
            let amount = w.layout.ent_loss_cap[e];
            w.ledger.transfer(SALE, from, to, amount);
        }
        let w = run(w, 3);
        let c = w.capital.as_ref().unwrap();
        let of = |e: usize| {
            c.order[e * c.classes..(e + 1) * c.classes]
                .iter()
                .sum::<f64>()
        };
        (of(e), of(e + 1))
    };
    let (calm, hit) = (orders(false), orders(true));
    assert!(hit.0 < 0.9 * calm.0, "{calm:?} {hit:?}");
    assert!((hit.1 / calm.1 - 1.0).abs() < 0.02, "{calm:?} {hit:?}");
}

#[test]
fn lending_survives_a_snapshot() {
    for ticks in [2, 14] {
        let w = run(world(), ticks);
        let (_, back) = round_trip(&w);
        assert_eq!(back.banks, w.banks);
    }
}
