//! The tests of RFC 0656: banks lose their part of the public debt that their government does not pay back.

use super::*;
use crate::banks::{Book, OWN_BONDS};
use crate::fiscal::HAIRCUT;
use crate::sections::switch;

/// The world of RFC 0587 with banks and a public debt, a tick in.
fn world() -> EconWorld {
    let mut w = rfc0587::off();
    let inputs = Arc::make_mut(&mut w.inputs);
    inputs.banks = Some(Arc::new(vec![
        Some(rfc0589::united_states());
        inputs.n_countries()
    ]));
    for s in ["section.capital", "section.banks", "section.fiscal"] {
        switch(&mut w, s, 1.0).unwrap();
    }
    w.open_debt(&vec![100_000_000_000_000; w.inputs.n_countries()]);
    if w.monetary.is_none() {
        let rule = crate::monetary::Rule {
            r_star: 0.02,
            a_pi: 1.5,
            a_y: 0.5,
            pi_star: 0.02,
            lower_bound: 0.0,
        };
        let n = w.inputs.n_countries();
        w = w.with_monetary(crate::monetary::Policy::floating(n, rule));
    }
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    sim.step().unwrap();
    sim.world().clone()
}

/// `w` after the tick in which every poor government of it defaults.
fn defaulted(mut w: EconWorld) -> EconWorld {
    for r in &mut w.fiscal.as_mut().unwrap().rule {
        (r.rich, r.owed) = (false, 1e3);
    }
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    sim.step().unwrap();
    sim.world().clone()
}

fn book(w: &EconWorld) -> &Book {
    w.banks.as_ref().unwrap().books[0].as_ref().unwrap()
}

/// Each bank loses the haircut on its bonds, in proportion to its capital, and all of them together no more than the debt loses.
#[test]
fn banks_lose_by_their_capital() {
    let mut b = book(&world()).clone();
    let before = b.equity;
    let all: i128 = before.iter().sum();
    let lost = b.lose_bonds(OWN_BONDS[1], HAIRCUT, i128::MAX);
    assert!((lost as f64 / all as f64 - 0.6 * HAIRCUT).abs() < 1e-6);
    for (x, y) in before.iter().zip(&b.equity) {
        assert!((*y as f64 - (1.0 - 0.6 * HAIRCUT) * *x as f64).abs() <= 1.0);
    }
    assert_eq!(b.lose_bonds(OWN_BONDS[0], HAIRCUT, 7), 7);
}

/// In a default the banks of a poor country lose 41% of their capital, and the other holders of the debt that much less than all of
/// the haircut. The ledger's own checks run in the tick.
#[test]
fn a_default_reaches_the_banks() {
    let before = world();
    let after = defaulted(before.clone());
    let events = after.events().events().iter();
    let default = events
        .filter(|e| e.kind == crate::events::SOVEREIGN_DEFAULT)
        .any(|e| e.subject.0 == 0);
    assert!(default);
    let capital = |w: &EconWorld| book(w).equity.iter().sum::<i128>() as f64;
    let left = capital(&after) / capital(&before);
    assert!(
        (left - (1.0 - OWN_BONDS[0] * HAIRCUT)).abs() < 0.05,
        "{left}"
    );
    let holders = before.fiscal.as_ref().unwrap().debt_holders[0];
    let gov = before.layout.accounts.government[0];
    let owed = before
        .fiscal
        .as_ref()
        .unwrap()
        .debt(&[before.ledger.money_wide(gov)])[0];
    let theirs = before.ledger.money_wide(holders) - after.ledger.money_wide(holders);
    let banks = OWN_BONDS[0] * HAIRCUT * capital(&before);
    let rest = HAIRCUT * owed as f64 - theirs as f64;
    assert!((rest / banks - 1.0).abs() < 0.05, "{rest} {banks}");
}

/// Banks that lost 40% of their capital lend about 2.1% less in a year per point that they lack, on their loans to
/// enterprises: dearer loans and those that they do not renew together. Sound banks renew nearly all.
#[test]
fn banks_short_of_capital_shrink() {
    let calm = rfc0597::run(rfc0597::world(), 12);
    let loans = |w: &EconWorld| book(w).loans.iter().sum::<i128>() as f64;
    // loans that grow leave a sound bank a little short too (RFC 0597)
    let sound = book(&calm).called().iter().sum::<i128>() as f64 / loans(&calm);
    assert!(sound < 5e-4, "{sound}");
    let mut w = calm.clone();
    let banks = w.banks.as_mut().unwrap();
    let account = banks.account[0];
    let lost = (banks.books[0].as_mut().unwrap()).lose_bonds(0.4, 1.0, i128::MAX);
    let idle = w.layout.accounts.government[0];
    (w.ledger).transfer(DIVIDEND, account, idle, i64::try_from(lost).unwrap());
    let lack = |w: &EconWorld| 100.0 * book(w).loan_premium() / crate::banks::PREMIUM;
    let (mut short, mut twin, mut lacks) = (w, calm, 0.0);
    for _ in 0..12 {
        (short, twin) = (rfc0597::run(short, 1), rfc0597::run(twin, 1));
        lacks += lack(&short) / 12.0;
    }
    let fall = 100.0 * (1.0 - loans(&short) / loans(&twin));
    println!("{fall}% less for {lacks} points");
    assert!((1.6..2.6).contains(&(fall / lacks)), "{fall} {lacks}");
}
