//! The tests of RFC 0642: enterprises change what they pay out slowly and repay their banks with the rest.

use super::rfc0597::{run, world};
use super::*;
use crate::payout::WARM_UP;
use crate::sections::switch;
use crate::sfc::{BANKS, DEPOSITS, ENTERPRISES, HOUSEHOLDS, LOANS, LedgerView};

fn on(mut w: EconWorld) -> EconWorld {
    switch(&mut w, "section.payouts", 1.0).unwrap();
    w
}

fn owed(w: &EconWorld) -> f64 {
    let loans = &w.banks.as_ref().unwrap().loans;
    loans.iter().map(|&x| to_numeraire(x)).sum()
}

/// Without banks there is nothing to repay, and the section says so.
#[test]
fn payouts_need_banks() {
    let inputs = Arc::new(crate::fixture::invest_world());
    let mut w = EconWorld::new(inputs, EconParams::default(), TradeParams::default());
    assert!(switch(&mut w, "section.payouts", 1.0).is_err());
}

/// For a year enterprises pay out all they earn, as with the section off. After it, when they stop investing, their owners get
/// what that saves only slowly, and the rest repays their loans.
#[test]
fn what_firms_do_not_pay_out_repays_their_loans() {
    let after = |mut w: EconWorld| {
        w = run(w, WARM_UP);
        let capital = w.capital.as_mut().unwrap();
        capital.rule = None;
        capital.order.fill(0.0);
        let calm = owed(&w);
        calm - owed(&run(w, 6))
    };
    let (off, slow) = (after(world()), after(on(world())));
    let sales: f64 = world().sales.iter().sum();
    assert!(slow > off + 0.01 * sales, "{slow} {off} {sales}");
}

/// The sector matrices close every month with the repayments in them, which come back as deposits, and each bank's books hold
/// what its enterprises owe.
#[test]
fn repayments_keep_the_accounts_closed() {
    let mut w = run(on(world()), WARM_UP + 3);
    let usual = &mut w.payouts.as_mut().unwrap().usual;
    usual.iter_mut().for_each(|x| *x *= 0.5);
    let debt = owed(&w);
    let mut view = LedgerView::new(&w);
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    for _ in 0..4 {
        sim.step().unwrap_or_else(|v| panic!("{v}"));
        for m in view.tick(sim.world()).unwrap() {
            assert!(m.closes());
            assert_eq!(m.acquired[LOANS][BANKS], -m.acquired[LOANS][ENTERPRISES]);
            assert!(m.acquired[DEPOSITS][HOUSEHOLDS] <= m.acquired[LOANS][BANKS]);
        }
    }
    let w = sim.world();
    assert!(owed(w) < debt);
    let books = w.banks.as_ref().unwrap().books.iter().flatten();
    let held: i128 = books.map(|b| b.loans.iter().sum::<i128>()).sum();
    let loans = &w.banks.as_ref().unwrap().loans;
    assert_eq!(held, loans.iter().map(|&x| i128::from(x)).sum());
}

/// The state survives a snapshot.
#[test]
fn payouts_survive_a_snapshot() {
    let w = run(on(world()), WARM_UP + 2);
    let (_, back) = round_trip(&w);
    let (back, w) = (back.payouts.unwrap(), w.payouts.unwrap());
    assert_eq!((back.months, &back.usual), (WARM_UP + 2, &w.usual));
}
