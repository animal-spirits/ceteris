//! The tests of RFC 0653: households buy less while money is dear.

use super::rfc0597::run;
use super::rfc0612::mortgaged;
use super::*;
use crate::monetary::{Policy, Rule};
use crate::sections::switch;

fn on() -> EconWorld {
    let w = mortgaged();
    let n = w.inputs.n_countries();
    let rule = Rule {
        r_star: 0.02,
        a_pi: 1.5,
        a_y: 0.5,
        pi_star: 0.02,
        lower_bound: 0.0,
    };
    let mut w = w.with_monetary(Policy::floating(n, rule));
    switch(&mut w, "section.consumption", 1.0).unwrap();
    switch(&mut w, "section.dear_money", 1.0).unwrap();
    w
}

/// What country `c`'s households hold.
fn held(w: &EconWorld, c: usize) -> i64 {
    let pops = (0..w.inputs.n_pops())
        .filter(|&k| w.inputs.country_of(w.inputs.pops.province[k] as usize) == c);
    pops.map(|k| w.ledger.money(w.layout.accounts.pop[k])).sum()
}

/// What they have bought this month.
fn bought(w: &EconWorld, c: usize) -> i64 {
    let mine: std::collections::BTreeSet<AccountId> = (0..w.inputs.n_pops())
        .filter(|&k| w.inputs.country_of(w.inputs.pops.province[k] as usize) == c)
        .map(|k| w.layout.accounts.pop[k])
        .collect();
    let journal = w.ledger.journal();
    let paid = journal.iter().filter(|x| {
        [crate::world::SALE, crate::world::PURCHASE].contains(&x.flow) && mine.contains(&x.from)
    });
    paid.map(|x| x.amount).sum()
}

/// There is no rate to hear of without a central bank, and no saving to do without the consumption rule.
#[test]
fn dear_money_needs_a_bank_and_the_consumption_rule() {
    let inputs = Arc::new(crate::fixture::invest_world());
    let mut w = EconWorld::new(inputs, EconParams::default(), TradeParams::default());
    assert!(switch(&mut w, "section.dear_money", 1.0).is_err());
    switch(&mut w, "section.consumption", 1.0).unwrap();
    assert!(switch(&mut w, "section.dear_money", 1.0).is_err());
}

/// Once households have heard that money is dear they buy less than without the section, and hold more. In the first month
/// another country's households get at most the goods that the first no longer order: a ten-thousandth of what they buy.
#[test]
fn households_buy_less_and_hold_more_while_money_is_dear() {
    let mut dear = run(on(), 3);
    let mut calm = dear.clone();
    let news = |w: &mut EconWorld, x: f64| {
        let heard = &mut w.dear_money.as_mut().unwrap().heard;
        heard.fill(0.0);
        heard[0] = x;
    };
    news(&mut calm, 0.0);
    news(&mut dear, 0.05);
    let (dear, calm) = (run(dear, 1), run(calm, 1));
    let fall = (bought(&dear, 0) as f64 / bought(&calm, 0) as f64).ln();
    // a month after they heard of 5% they remember 0.75^(1/3) of it, and a fifth of that is what they do not order; where
    // goods are short part of it was not to be had anyway
    let want = -0.2 * 0.05 * 0.75_f64.cbrt();
    assert!((want..0.7 * want).contains(&fall), "{fall} {want}");
    assert!(held(&dear, 0) > held(&calm, 0));
    let other = bought(&dear, 1) as f64 / bought(&calm, 1) as f64;
    assert!((1.0..1.0001).contains(&other), "{other}");
}

/// The state survives a snapshot.
#[test]
fn dear_money_survives_a_snapshot() {
    let mut w = run(on(), 2);
    w.dear_money.as_mut().unwrap().heard[1] = 0.01;
    let (_, back) = round_trip(&w);
    assert_eq!(back.dear_money, w.dear_money);
}
