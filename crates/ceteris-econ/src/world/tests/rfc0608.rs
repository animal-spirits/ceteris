//! The tests of RFC 0608: depositors run on weak banks, the central bank lends what they take out, and the bank pays it back
//! with loans it does not renew.

use super::rfc0589::{book, lose, on, united_states};
use super::*;
use crate::banks::{Book, LOAN_MONTHS, N_ARCHETYPE, RUN_SIZE, RUN_THRESHOLD};
use crate::events::BANK_RUN;
use crate::sfc::{CENTRAL_BANK, DEPOSITS, LOANS, LedgerView};
use ceteris_core::rng::Seed;

/// Depositors may run once a bank's capital net of its bad loans is 36% below its target, and not again before it has paid its
/// central bank back.
#[test]
fn a_bank_is_weak_below_the_threshold() {
    let mut b = Book::open(united_states().archetypes, 1_000_000);
    let loans = b.loans[0];
    let floor = (1.0 - RUN_THRESHOLD) * b.terms[0].capital;
    // the bad loans at which (E - x) / (L - x) is the floor
    let x = ((b.equity[0] as f64 - floor * loans as f64) / (1.0 - floor)) as i128;
    assert!(!b.is_weak(0, loans, 0));
    assert!(!b.is_weak(0, loans, x - 2));
    assert!(b.is_weak(0, loans, x + 2));
    b.withdrawn[0] = 1;
    assert!(!b.is_weak(0, loans, x + 2));
    // the state's bank lends nothing here
    assert!(!b.is_weak(3, b.loans[3], 0));
}

/// Banks whose bad loans exceed their capital in country 0, and none elsewhere.
fn weak() -> EconWorld {
    let mut w = on(united_states());
    lose(&mut w, 0, 40);
    w
}

fn runs(w: &EconWorld) -> Vec<(u32, usize)> {
    (w.events().events().iter())
        .filter(|e| e.kind == BANK_RUN)
        .map(|e| {
            assert_eq!(e.subject.0, 0, "a run on a sound bank");
            (e.tick, e.value as usize)
        })
        .collect()
}

/// The part of its deposits that a run takes out of a bank is a fifth, the central bank lends it as much, and no money
/// moves. Only the weak country's banks are run, all of them at once, and over seeds about as often as P233 says.
#[test]
fn depositors_run_on_weak_banks_alone() {
    let (mut drawn, mut months) = (0, 0);
    for seed in 0..24 {
        let mut sim = Sim::new(weak(), crate::systems::schedule(), Seed(seed));
        let mut view = LedgerView::new(sim.world());
        for month in 0..12 {
            let before = book(sim.world(), 0).clone();
            sim.step().unwrap_or_else(|v| panic!("{v}"));
            let w = sim.world();
            assert!(view.tick(w).unwrap().iter().all(|m| m.closes()));
            let (after, ran) = (book(w, 0), runs(w));
            assert_eq!(after.deposits, before.deposits);
            let weak = |a: &usize| before.withdrawn[*a] == 0 && before.deposits[*a] > 0;
            let weak: Vec<usize> = (0..N_ARCHETYPE).filter(weak).collect();
            let hit: Vec<usize> = ran.iter().filter(|r| r.0 == month).map(|r| r.1).collect();
            months += u32::from(!weak.is_empty());
            drawn += u32::from(!hit.is_empty());
            assert!(hit.is_empty() || hit == weak, "{hit:?} of {weak:?}");
            for a in 0..N_ARCHETYPE {
                if hit.contains(&a) {
                    let part = after.withdrawn[a] as f64 / after.deposits[a] as f64;
                    assert!((part - RUN_SIZE).abs() < 1e-6);
                } else {
                    assert_eq!(after.withdrawn[a], before.withdrawn[a]);
                }
            }
            let run: i128 = after.withdrawn.iter().sum();
            let sheet = &view.sheets()[0].positions;
            assert_eq!(sheet[LOANS][CENTRAL_BANK], run);
            assert_eq!(sheet[DEPOSITS][CENTRAL_BANK], -run);
        }
    }
    let rate = f64::from(drawn) / f64::from(months);
    assert!((0.01..0.04).contains(&rate), "{drawn} of {months}");
}

/// A bank that its central bank funds renews no loan that matures and makes no new one until the loans have paid for the run.
#[test]
fn a_bank_pays_for_a_run_with_its_loans() {
    let mut b = Book::open(united_states().archetypes, 1_000_000);
    let start = b.clone();
    let taken = (b.deposits[0] as f64 * RUN_SIZE) as i128;
    b.withdrawn[0] = taken;
    let mut months = 0;
    while b.withdrawn[0] > 0 {
        let (lent, idle) = b.lend(1000, 0);
        assert!(lent < 500 && idle == 0, "{lent} {idle}");
        let called = b.called();
        assert_eq!(called[1..], [0; N_ARCHETYPE - 1]);
        assert!(called[0] as f64 <= b.loans[0] as f64 / LOAN_MONTHS);
        b.repay(0, called[0]);
        months += 1;
    }
    assert_eq!(start.loans[0] - b.loans[0], taken);
    assert_eq!(start.deposits[0] - b.deposits[0], taken);
    assert!(b.loans[1] > start.loans[1]);
    // 17% of its loans at one part in 12.8 a month
    assert_eq!(months, 3);
    assert!(b.lend(1000, 0).0 > 500);
    assert!(start.loans[0] - b.loans[0] < taken);
}

/// In a run with investment, enterprises pay the loans that the bank does not renew, and order less than their twins until
/// they borrow again.
#[test]
fn a_run_shrinks_credit_and_investment() {
    // the order rule cuts nothing in its first four quarters
    let calm = super::rfc0597::run(super::rfc0597::world(), 12);
    let mut w = calm.clone();
    let b = w.banks.as_mut().unwrap().books[0].as_mut().unwrap();
    b.withdrawn[0] = (b.deposits[0] as f64 * RUN_SIZE) as i128;
    let after = |w: &EconWorld, months: u32| super::rfc0597::run(w.clone(), 6 + months);
    let loans = |w: &EconWorld| book(w, 0).loans.iter().sum::<i128>() as f64;
    let orders = |w: &EconWorld| {
        let c = w.capital.as_ref().unwrap();
        let of = &w.inputs.enterprises.province;
        (c.order.iter().enumerate())
            .filter(|(j, _)| w.inputs.country_of(of[j / c.classes] as usize) == 0)
            .map(|(_, x)| x)
            .sum::<f64>()
    };
    let (year, quiet) = (after(&w, 12), after(&calm, 12));
    assert_eq!(book(&year, 0).withdrawn, [0; N_ARCHETYPE]);
    let gap = loans(&year) / loans(&quiet) - 1.0;
    let quarter = |w: &EconWorld| orders(&super::rfc0597::run(w.clone(), 3));
    let fall = quarter(&w) / quarter(&calm) - 1.0;
    println!("loans {gap}, orders {fall}");
    // 17% of the 52% of loans that the largest archetype holds, less what enterprises borrowed again
    assert!((-0.095..-0.05).contains(&gap), "{gap}");
    assert!(fall < 0.0, "{fall}");
}

/// What a run took out, and the log of runs, survive a snapshot.
#[test]
fn a_run_survives_a_snapshot() {
    let mut w = weak();
    w.banks.as_mut().unwrap().books[0]
        .as_mut()
        .unwrap()
        .withdrawn[2] = 77;
    let (_, back) = round_trip(&w);
    assert_eq!(back.banks, w.banks);
}

/// Branches share the events of a hazard that no edit touches: country 0's banks are run in the same months whether or not
/// country 1's banks are weak too, and only the branch with both weak has runs there (ADR 0242).
#[test]
fn branches_share_events_of_untouched_hazards() {
    let mut there = 0;
    for seed in 0..12 {
        let events = |both: bool| {
            let mut w = weak();
            if both {
                lose(&mut w, 1, 40);
            }
            let mut sim = Sim::new(w, crate::systems::schedule(), Seed(seed));
            for _ in 0..12 {
                sim.step().unwrap_or_else(|v| panic!("{v}"));
            }
            let of = |c: u32| {
                let log = sim.world().events().events();
                (log.iter()
                    .filter(|e| e.kind == BANK_RUN && e.subject.0 == c))
                .map(|e| (e.tick, e.value.to_bits()))
                .collect::<Vec<_>>()
            };
            (of(0), of(1))
        };
        let (one, two) = (events(false), events(true));
        assert_eq!(one.0, two.0);
        assert!(one.1.is_empty());
        there += two.1.len();
    }
    assert!(there > 0);
}
