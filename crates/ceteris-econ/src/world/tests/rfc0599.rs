//! The tests of RFC 0599: a government makes up the capital of banks that keep rolling bad loans over.

use super::rfc0589::{book, lose, on, paid, united_states};
use super::*;
use crate::banks::{Book, MINIMUM, N_ARCHETYPE, RESCUE_MONTHS};
use crate::sfc::LedgerView;
use crate::world::RESCUE;

/// Banks just above the minimum in every country but the last, and an enterprise of country 0 with a loss that they
/// cannot bear.
fn stricken(budget: bool) -> EconWorld {
    let mut thin = united_states();
    for t in &mut thin.archetypes {
        t.capital = if t.share > 0.0 { MINIMUM + 1e-4 } else { 0.0 };
    }
    let mut w = on(thin);
    if budget {
        let nc = w.inputs().n_countries();
        w = w.with_fiscal(government(nc));
    }
    lose(&mut w, 0, 20);
    w
}

/// After a year of rolled loans the government pays once for all of them, and never without a budget.
#[test]
fn a_government_rescues_its_banks_after_a_year() {
    for budget in [true, false] {
        let mut sim = Sim::new(
            stricken(budget),
            crate::systems::schedule(),
            crate::systems::SEED,
        );
        let mut view = LedgerView::new(sim.world());
        for month in 1..=RESCUE_MONTHS + 1 {
            sim.step().unwrap_or_else(|v| panic!("{v}"));
            let w = sim.world();
            assert!(view.tick(w).unwrap().iter().all(|m| m.closes()));
            let given = paid(w, RESCUE, w.layout.accounts.government[0]);
            let b = book(w, 0);
            assert_eq!(
                w.ledger.money_wide(w.banks.as_ref().unwrap().account[0]),
                b.account()
            );
            if budget && month > RESCUE_MONTHS {
                assert!(given > 0);
                assert_eq!(b.zombie_share(), 0.0);
                assert_eq!(b.rolling, [0; N_ARCHETYPE]);
                for a in 0..N_ARCHETYPE {
                    assert!(b.equity[a] as f64 >= MINIMUM * b.loans[a] as f64 - 1.0);
                }
            } else {
                assert_eq!(given, 0, "month {month}");
                assert!(b.zombie_share() > 0.0, "month {month}");
            }
            assert_eq!(book(w, 1).rolling, [0; N_ARCHETYPE]);
        }
    }
}

/// The rescue is the least that lets the bank write everything off and stay at the minimum.
#[test]
fn a_rescue_is_the_capital_that_the_write_off_lacks() {
    let b = Book::open(united_states().archetypes, 1_000_000);
    let (capital, assets, bad) = (45_000, 500_000, 40_000);
    let added = Book::rescue(capital, assets, bad, 1.0);
    assert!(b.room(capital + added, assets, 1.0) >= bad);
    assert!(b.room(capital + added - 3, assets, 1.0) < bad);
    assert_eq!(Book::rescue(90_000, assets, bad, 1.0), 0);
}

#[test]
fn a_wait_for_a_rescue_survives_a_snapshot() {
    let mut sim = Sim::new(
        stricken(true),
        crate::systems::schedule(),
        crate::systems::SEED,
    );
    sim.run_until(5).unwrap_or_else(|v| panic!("{v}"));
    let w = sim.world().clone();
    assert!(book(&w, 0).rolling.contains(&5));
    let (_, back) = round_trip(&w);
    assert_eq!(back.banks, w.banks);
}
