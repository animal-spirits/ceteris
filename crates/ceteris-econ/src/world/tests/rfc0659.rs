//! The tests of RFC 0659: the IMF lends to a government that lenders shut out, and is paid back.

use super::*;
use crate::fund::{Loan, PAID_BACK, PAID_OUT, SIZE};
use crate::sections::switch;
use crate::sfc::{GOVERNMENT, LOANS, LedgerView, ROW};

/// The country that lenders shut out; the first has the numeraire.
const C: usize = 1;

/// The world of RFC 0587 with a currency, a bank and a public debt in each country, a tick in.
fn world() -> EconWorld {
    let mut w = rfc0587::off();
    let inputs = Arc::make_mut(&mut w.inputs);
    inputs.monetary = Some(vec![crate::fixture::TAYLOR_1993; 4]);
    for s in ["currencies", "fx", "monetary", "fiscal"] {
        switch(&mut w, &format!("section.{s}"), 1.0).unwrap();
    }
    w.open_debt(&vec![100_000_000_000; w.inputs.n_countries()]);
    after(&w, 1)
}

fn after(w: &EconWorld, months: u32) -> EconWorld {
    let mut sim = Sim::new(w.clone(), crate::systems::schedule(), crate::systems::SEED);
    for _ in 0..months {
        sim.step().unwrap_or_else(|v| panic!("{v}"));
    }
    sim.world().clone()
}

/// Lenders stay away from `C`.
fn shut_out(w: &mut EconWorld) {
    let rule = &mut w.fiscal.as_mut().unwrap().rule[C];
    (rule.rich, rule.shut_out) = (false, true);
}

fn reserves(w: &EconWorld) -> i128 {
    w.ledger
        .money_wide(w.currencies.as_ref().unwrap().reserve[C])
}

fn spending(w: &EconWorld) -> i128 {
    w.scratch.fiscal.budgets[C].spending
}

/// What the Fund lends a month goes to the central bank's reserves, and the government spends as much more in its own money.
#[test]
fn what_the_fund_lends_is_spent_and_held() {
    let mut alone = world();
    shut_out(&mut alone);
    let mut helped = alone.clone();
    // plans past what interest leaves of the revenue
    for w in [&mut alone, &mut helped] {
        for share in &mut w.fiscal.as_mut().unwrap().spending_share[C] {
            *share *= 2.0;
        }
    }
    let part = 1_000_000;
    let mut loans = vec![Loan::default(); 4];
    loans[C] = Loan::new(part * i128::from(PAID_OUT));
    helped.fiscal.as_mut().unwrap().fund = loans;
    let (alone, helped) = (after(&alone, 1), after(&helped, 1));
    assert_eq!(reserves(&helped) - reserves(&alone), part);
    let rate = alone.currencies.as_ref().unwrap().e[C];
    let more = (spending(&helped) - spending(&alone)) as f64 * rate;
    assert!((more / part as f64 - 1.0).abs() < 1e-3, "{more}");
    assert_eq!(helped.fiscal.as_ref().unwrap().fund[C].owed, part);
}

/// A government that defaults gets a programme of P294 of its GDP, one at a time.
#[test]
fn a_default_opens_a_programme() {
    let mut w = world();
    for r in &mut w.fiscal.as_mut().unwrap().rule {
        (r.rich, r.owed) = (false, 1e3);
    }
    let gov = w.layout.accounts.government[C];
    let debt = w
        .fiscal
        .as_ref()
        .unwrap()
        .debt(&[w.ledger.money_wide(gov); 4])[C];
    let want = SIZE * debt as f64 / 1e3 * w.currencies.as_ref().unwrap().e[C];
    let w = after(&w, 1);
    let loan = w.fiscal.as_ref().unwrap().fund[C];
    assert_eq!(loan.left, PAID_OUT + PAID_BACK - 1);
    let total = (loan.part * i128::from(PAID_OUT)) as f64;
    assert!((total / want - 1.0).abs() < 0.05, "{total} {want}");
}

/// Over a whole programme every sheet closes, the government owes the loan abroad, and nothing is left of it at the end.
#[test]
fn a_programme_closes_the_books() {
    let mut w = world();
    shut_out(&mut w);
    let mut loans = vec![Loan::default(); 4];
    loans[C] = Loan::new(36_000_000);
    w.fiscal.as_mut().unwrap().fund = loans;
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    let mut view = LedgerView::new(sim.world());
    for month in 1..=PAID_OUT + PAID_BACK {
        sim.step().unwrap_or_else(|v| panic!("{v}"));
        let matrices = view.tick(sim.world()).expect("no account opened");
        assert!(matrices.iter().all(|m| m.closes()), "month {month}");
        let owed = view.sheets()[C].positions[LOANS];
        assert!(owed[ROW] == -owed[GOVERNMENT] && (owed[ROW] > 0) == (month < 60));
        if month == PAID_OUT {
            let w = sim.world();
            assert_eq!(round_trip(w).1.fiscal, w.fiscal);
        }
    }
    let loan = sim.world().fiscal.as_ref().unwrap().fund[C];
    assert_eq!((loan.left, loan.owed), (0, 0));
}
