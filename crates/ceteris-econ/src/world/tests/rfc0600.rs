//! The tests of RFC 0600: a bank loses part of the term loans of the firms that a write-off closes.

use super::rfc0589::{book, lose, on, paid, united_states};
use super::*;
use crate::banks::{LOSS_GIVEN_DEFAULT, MINIMUM, N_ARCHETYPE};
use crate::sfc::{BANKS, ENTERPRISES, LOANS, LedgerView};
use crate::world::WRITE_OFF;

/// One month after an enterprise of country 0 lost three times its loss cap, its banks at capital `capital`.
fn month(capital: Option<f64>) -> (EconWorld, EconWorld, crate::sfc::TickMatrices) {
    let mut start = united_states();
    if let Some(k) = capital {
        for t in start.archetypes.iter_mut().filter(|t| t.share > 0.0) {
            t.capital = k;
        }
    }
    let mut w = on(start);
    lose(&mut w, 0, 3);
    let before = w.clone();
    let mut view = LedgerView::new(&w);
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    sim.step().unwrap_or_else(|v| panic!("{v}"));
    let m = view.tick(sim.world()).unwrap()[0];
    (before, sim.world().clone(), m)
}

/// What each enterprise of country 0 owes less in `after`, and which one that is.
fn cut(before: &EconWorld, after: &EconWorld) -> (usize, i64) {
    let loans = |w: &EconWorld| w.banks.as_ref().unwrap().loans.clone();
    let falls: Vec<(usize, i64)> = (loans(before).iter().zip(loans(after)))
        .map(|(b, a)| b - a)
        .enumerate()
        .filter(|x| x.1 != 0)
        .collect();
    assert_eq!(falls.len(), 1, "{falls:?}");
    falls[0]
}

/// The loan falls by the loss rate times the part of the debt written off, out of the banks' capital, with no money moved.
#[test]
fn a_failed_borrower_takes_part_of_its_loan_along() {
    let (before, after, m) = month(None);
    let (e, lost) = cut(&before, &after);
    let account = after.banks.as_ref().unwrap().account[0];
    let gone = paid(&after, WRITE_OFF, account) as f64;
    assert!(gone > 0.0);
    let loan = before.banks.as_ref().unwrap().loans[e] as f64;
    let kept = -after
        .ledger
        .money(after.layout.accounts.enterprise[e])
        .min(0) as f64;
    let expected = LOSS_GIVEN_DEFAULT * loan * gone / (gone + kept + loan);
    assert!(
        (lost as f64 / expected - 1.0).abs() < 1e-6,
        "{lost} {expected}"
    );

    let b = book(&after, 0);
    let owed: i128 = b.loans.iter().sum();
    assert_eq!(
        book(&before, 0).loans.iter().sum::<i128>() - owed,
        i128::from(lost)
    );
    assert_eq!(after.ledger.money_wide(account), b.account());
    assert_eq!(b.deposits, book(&before, 0).deposits);
    // a loss that the bank takes on its own is a change in the claim, not a transaction
    assert!(m.closes());
    assert_eq!(m.revalued[LOANS][BANKS], -i128::from(lost));
    assert_eq!(m.revalued[LOANS][ENTERPRISES], i128::from(lost));
}

/// A bank near its minimum writes off as much of both as it can bear, in the same proportion.
#[test]
fn a_thin_bank_loses_no_more_than_it_can_bear() {
    let (before, after, m) = month(Some(MINIMUM + 1e-4));
    let (_, strong, _) = month(None);
    let (_, lost) = cut(&before, &after);
    let account = after.banks.as_ref().unwrap().account[0];
    let gone = |w: &EconWorld| paid(w, WRITE_OFF, account) as f64;
    let whole = cut(&before, &strong).1 as f64 / gone(&strong);
    assert!((lost as f64 / gone(&after) / whole - 1.0).abs() < 1e-3);
    assert!(gone(&after) < gone(&strong));
    assert!(m.closes());
    let b = book(&after, 0);
    assert!(b.zombie_share() > 0.0);
    for a in 0..N_ARCHETYPE {
        assert!(b.equity[a] as f64 >= MINIMUM * b.loans[a] as f64 - 1.0);
    }
}
