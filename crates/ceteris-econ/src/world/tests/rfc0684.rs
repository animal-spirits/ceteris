//! The tests of RFC 0684: credit and investment while prices run away.

use super::*;
use crate::banks::{Book, DEAR_INFLATION};
use crate::monetary::{Policy, Rule};

/// Inflation lowers the real rate that borrowers see up to 15% a year, or up to the trend of a country whose bank aims for more.
#[test]
fn inflation_past_the_line_makes_no_loan_cheaper() {
    let real = |target: f64, expected: f64| {
        let w = invest_world();
        let rule = Rule {
            r_star: 0.02,
            a_pi: 0.5,
            a_y: 0.0,
            pi_star: target,
            lower_bound: 0.0,
        };
        let mut w = {
            let n = w.inputs.n_countries();
            w.with_monetary(Policy::floating(n, rule))
        };
        w.expected_inflation = (expected - target) / 12.0;
        let rate = w.monetary.as_ref().unwrap().rates[0];
        let counted = rate - crate::systems::real_policy_rate(&w)[0];
        let homes = rate - crate::systems::real_mortgage_rate(&w)[0];
        assert!((counted - homes).abs() < 1e-12);
        counted
    };
    for (target, expected, counted) in [
        (0.02, -0.05, -0.05),
        (0.02, 0.10, 0.10),
        (0.02, 0.50, DEAR_INFLATION),
        (0.02, 9.0, DEAR_INFLATION),
        (0.30, 0.20, 0.20),
        (0.30, 9.0, 0.30),
    ] {
        let got = real(target, expected);
        assert!((got - counted).abs() < 1e-12, "{target} {expected}: {got}");
    }
}

/// A country can pay all its mortgages back, whatever the rounding: no archetype is left with a unit too few.
#[test]
fn all_mortgages_can_be_repaid() {
    let terms = crate::fixture::united_states_banks().archetypes;
    for k in 1..400i128 {
        let mut book = Book::open(terms, 0);
        book.open_mortgages(k * k * k * 1_000_003 + k);
        for part in [3, 2, 1] {
            let owed: i128 = book.mortgages.iter().sum();
            book.repay_homes(owed / part);
            assert!(
                book.mortgages.iter().all(|&m| m >= 0),
                "{k}: {:?}",
                book.mortgages
            );
        }
        assert_eq!(book.mortgages.iter().sum::<i128>(), 0);
    }
}

/// A new unit of money can leave next to nothing of small mortgages: a province's round to none where the book's do not. No archetype
/// is left with less than none, and the book holds what the households owe.
#[test]
fn a_new_unit_leaves_no_bank_with_less_than_none() {
    let terms = crate::fixture::united_states_banks().archetypes;
    let mut book = Book::open(terms, 40_000);
    book.open_mortgages(40_000);
    let scale = |x: i128| crate::exact::scale(x, 1.0, 1000.0);
    let account = scale(book.account()).unwrap();
    for owed in [[0, 0], [3, 0], [0, 3], [40, 40], [90, 90]] {
        let new = book.scaled(scale, owed, account).unwrap();
        let held = [&new.loans, &new.mortgages];
        for (held, owed) in held.into_iter().zip(owed) {
            assert!(held.iter().all(|&x| x >= 0), "{held:?}");
            assert_eq!(held.iter().sum::<i128>(), owed);
        }
        assert_eq!(new.account(), account);
    }
}
