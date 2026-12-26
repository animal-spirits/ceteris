//! The tests of RFC 0591: banks short of capital lend at a premium, which enterprises' investment reads.

use super::rfc0589::united_states;
use super::*;
use crate::banks::{N_ARCHETYPE, PREMIUM};
use crate::sections::switch;

fn world() -> EconWorld {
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

/// Country 0's orders a year and a half after its banks lost `share` of their capital, in month 6 when the order rule has
/// its references. The money goes to the government's idle account, so nobody spends it.
fn orders(share: f64) -> (EconWorld, f64) {
    let run = |w: EconWorld, ticks: u32| {
        let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        s.run_until(ticks).unwrap_or_else(|v| panic!("{v}"));
        s.world().clone()
    };
    let mut w = run(world(), 6);
    let c = 0;
    let account = w.banks.as_ref().unwrap().account[c];
    let book = w.banks.as_mut().unwrap().books[c].as_mut().unwrap();
    let mut lost = 0;
    for x in &mut book.equity {
        let part = (*x as f64 * share) as i128;
        *x -= part;
        lost += part;
    }
    let idle = w.layout.accounts.government[c];
    w.ledger
        .transfer(DIVIDEND, account, idle, i64::try_from(lost).unwrap());
    let w = run(w, 18); // on from month 6
    let capital = w.capital.as_ref().unwrap();
    let mine = |j: usize| {
        let e = j / capital.classes;
        w.inputs
            .country_of(w.inputs.enterprises.province[e] as usize)
            == c
    };
    let total = (capital.order.iter().enumerate())
        .filter(|(j, _)| mine(*j))
        .map(|(_, x)| x)
        .sum();
    (w, total)
}

/// RFC 0591 test 1: enterprises invest less where the banks are short of capital than in a twin
/// whose banks are not.
#[test]
fn weak_banks_lend_dearer_and_enterprises_invest_less() {
    let (strong, more) = orders(0.0);
    let (weak, less) = orders(0.3);
    let book = |w: &EconWorld| w.banks.as_ref().unwrap().books[0].clone().unwrap();
    // loans that grow leave a sound bank a little short of its target too (RFC 0597)
    let sound = book(&strong).loan_premium();
    assert!((0.0..5e-4).contains(&sound), "{sound}");
    let b = book(&weak);
    for a in 0..N_ARCHETYPE {
        let lacks = b.terms[a].capital - b.equity[a] as f64 / b.loans[a].max(1) as f64;
        // the month's new loans come after its premium
        assert!(b.loans[a] == 0 || (b.premium[a] - PREMIUM * lacks).abs() < 5e-5);
    }
    // the banks rebuild their capital out of profit
    let gap = book(&weak).loan_premium();
    assert!(
        gap > 5.0 * sound && gap < 0.3 * 0.124 * PREMIUM * 0.7,
        "{gap}"
    );
    let fall = less / more - 1.0;
    // dearer loans reach orders after a year, then within quarters (RFC 0633)
    assert!((-0.05..-0.0005).contains(&fall), "{fall}");
}
