//! The tests of RFC 0603: banks lose part of their loans in ordinary months.

use super::rfc0589::{book, on, paid, united_states};
use super::rfc0597::{run, world};
use super::*;
use crate::banks::{Book, CHARGE_OFFS, MINIMUM};
use crate::sections::switch;
use crate::sfc::{BANKS, LOANS, LedgerView};
use crate::world::WRITE_OFF;

/// `w` after a month, with the month's matrices of country 0.
fn month(w: EconWorld) -> (EconWorld, crate::sfc::TickMatrices) {
    let mut view = LedgerView::new(&w);
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    sim.step().unwrap_or_else(|v| panic!("{v}"));
    let m = view.tick(sim.world()).unwrap()[0];
    (sim.world().clone(), m)
}

/// The part of country 0's loans that the month took.
fn lost(before: &EconWorld, after: &EconWorld) -> f64 {
    let loans = |w: &EconWorld| book(w, 0).loans.iter().sum::<i128>() as f64;
    1.0 - loans(after) / loans(before)
}

/// In a month in which nobody fails, banks lose a twelfth of P230 of their loans out of capital, and no money moves.
#[test]
fn an_ordinary_month_costs_a_twelfth_of_the_charge_off_rate() {
    let before = on(united_states());
    let (after, m) = month(before.clone());
    let account = after.banks.as_ref().unwrap().account[0];
    assert_eq!(paid(&after, WRITE_OFF, account), 0);
    let rate = lost(&before, &after);
    assert!((rate / (CHARGE_OFFS / 12.0) - 1.0).abs() < 1e-4, "{rate}");
    assert!(m.closes());
    let taken =
        book(&before, 0).loans.iter().sum::<i128>() - book(&after, 0).loans.iter().sum::<i128>();
    assert_eq!(m.revalued[LOANS][BANKS], -taken);
    let b = book(&after, 0);
    assert_eq!(after.ledger.money_wide(account), b.account());
    assert_eq!(b.zombie_share(), 0.0);
}

/// Twice the closures, twice the loss.
#[test]
fn losses_follow_the_firms_that_close() {
    let rate = |closures: f64| {
        let mut w = on(united_states());
        switch(&mut w, "section.entry_exit", 1.0).unwrap();
        for cell in &mut w.firms.as_mut().unwrap().cells {
            assert_eq!(cell.closures, 1.0);
            cell.closures = closures;
        }
        lost(&w, &month(w.clone()).0)
    };
    let (base, twice) = (rate(1.0), rate(2.0));
    assert!((twice / base - 2.0).abs() < 1e-4, "{base} {twice}");
}

/// A bank at its minimum keeps the loans it cannot write off.
#[test]
fn a_bank_at_its_minimum_rolls_ordinary_losses_over() {
    let mut start = united_states();
    for t in start.archetypes.iter_mut().filter(|t| t.share > 0.0) {
        (t.capital, t.loan_rate) = (MINIMUM, 0.0);
    }
    let before = on(start);
    let (after, m) = month(before.clone());
    assert_eq!(lost(&before, &after), 0.0);
    assert!(book(&after, 0).zombie_share() > 0.99);
    assert!(m.closes());
}

/// Banks pay deposits back with the dividends they keep back after a loss, so losses take no money out of use: without that
/// five years of them would leave the banks holding up to 3.7% of their loans.
#[test]
fn losses_do_not_pile_up_as_idle_money() {
    let w = run(world(), 60);
    let b = book(&w, 0);
    let loans: i128 = b.loans.iter().sum();
    assert!(b.account().abs() * 1000 < loans, "{} {loans}", b.account());
}

/// What a bank holds beyond its loans goes back to its depositors in the month's lending.
#[test]
fn idle_money_goes_back_to_depositors() {
    let mut b = Book::open(united_states().archetypes, 1_000_000);
    let start = b.account();
    for a in 0..b.loans.len() {
        b.loans[a] -= b.loans[a] / 100;
    }
    let deposits: i128 = b.deposits.iter().sum();
    let (lent, back) = b.lend(0, 0, 0);
    assert_eq!(lent, 0);
    assert!((back - start - 10_000).abs() <= 5, "{back}");
    assert_eq!(b.deposits.iter().sum::<i128>(), deposits - back);
    assert!(b.account() <= 0);
}
