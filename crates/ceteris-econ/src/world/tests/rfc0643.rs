//! The test of RFC 0643: a loan to buy a home is not income.

use super::rfc0597::run;
use super::rfc0612::{mortgaged, owed};
use super::*;
use crate::banks::HOME_CASH;
use crate::sections::switch;

/// A month after the real mortgage rate has risen by a point, households have borrowed less, and of that only P275 is missing from
/// what the consumption rule counts as received.
#[test]
fn households_spend_only_the_cash_of_what_the_rate_moves() {
    let mut calm = mortgaged();
    switch(&mut calm, "section.consumption", 1.0).unwrap();
    let calm = run(calm, 6);
    let mut w = calm.clone();
    let home: Vec<usize> = (0..w.inputs.n_provinces())
        .filter(|&i| w.inputs.country_of(i) == 0)
        .collect();
    let housing = w.housing.as_mut().unwrap();
    for &i in &home {
        housing.rate[i] -= 0.01;
    }
    let received = |w: &EconWorld| -> i128 {
        let after = &w.consumption.as_ref().unwrap().after;
        (home.iter().flat_map(|&i| w.layout.pops(i)))
            .map(|k| i128::from(w.ledger.money(w.layout.accounts.pop[k]) - after[k]))
            .sum()
    };
    let (dear, usual) = (run(w, 1), run(calm, 1));
    let borrowed = (owed(&dear, 0) - owed(&usual, 0)) as f64;
    let missing = (received(&dear) - received(&usual)) as f64;
    assert!(borrowed < 0.0);
    let part = missing / borrowed;
    assert!((part - HOME_CASH).abs() < 0.02, "{part}");
}
