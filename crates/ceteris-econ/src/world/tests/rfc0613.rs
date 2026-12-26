//! The tests of RFC 0613: a limit that a scenario sets on what banks may lend on a home.

use super::rfc0597::{run, world};
use super::rfc0612::{mortgaged, owed, worth};
use super::*;
use crate::edit::{EditError, apply_edit};
use crate::sections::switch;

fn limit(w: &mut EconWorld, target: &str, v: f64) -> Result<(), EditError> {
    apply_edit(w, &one_off_edit(target, v))
}

/// A limit 10 points tighter takes 4.6% off mortgages in a year and more later, in its country alone. Lifted, they come back.
#[test]
fn a_limit_shrinks_mortgages() {
    let calm = run(mortgaged(), 6);
    let mut w = calm.clone();
    limit(&mut w, "mortgage_limit.0", 0.1).unwrap();
    let gap = |w: &EconWorld, calm: &EconWorld, c| owed(w, c) as f64 / owed(calm, c) as f64 - 1.0;
    let (year, calm_year) = (run(w, 12), run(calm, 12));
    let first = gap(&year, &calm_year, 0);
    println!("first year {first}");
    assert!((-0.050..-0.043).contains(&first), "{first}");
    assert!(gap(&year, &calm_year, 1).abs() < 0.001);
    let (_, back) = round_trip(&year);
    assert_eq!(back.banks, year.banks);
    let (later, calm_later) = (run(year.clone(), 48), run(calm_year.clone(), 48));
    let price = |w: &EconWorld| w.housing.as_ref().unwrap().price[0];
    println!(
        "five years {}, price {}",
        gap(&later, &calm_later, 0),
        price(&later) - price(&calm_later)
    );
    assert!(gap(&later, &calm_later, 0) < 2.0 * first);
    assert!(price(&later) < price(&calm_later) - 0.05);
    let mut lifted = year;
    limit(&mut lifted, "mortgage_limit.0", 0.0).unwrap();
    let lifted = gap(&run(lifted, 48), &calm_later, 0);
    assert!(lifted > 0.5 * first, "{lifted}");
}

/// In a boom that ends, a limit set before it lowers the peak of prices and of credit, and what banks lose after it.
#[test]
fn a_limit_tames_a_boom() {
    let boom = |cut: f64| {
        let mut w = run(mortgaged(), 6);
        limit(&mut w, "mortgage_limit.0", cut).unwrap();
        worth(&mut w, 1.3);
        let up = run(w, 36);
        let mut down = up.clone();
        worth(&mut down, 0.6);
        let down = run(down, 12);
        let fall = down.banks.as_ref().unwrap().homes.fall[0];
        (up.housing.as_ref().unwrap().price[0], owed(&up, 0), fall)
    };
    let (free, tight) = (boom(0.0), boom(0.15));
    println!("{free:?} {tight:?}");
    assert!(tight.0 < free.0 && tight.1 < free.1);
    assert!(tight.2 < 0.8 * free.2);
}

#[test]
fn a_limit_needs_banks_and_homes() {
    let mut w = world();
    let refused = |w: &mut EconWorld, v| limit(w, "mortgage_limit.0", v).unwrap_err();
    assert!(
        matches!(refused(&mut w, 0.1), EditError::NeedsSection { needs, .. } if needs == "section.housing")
    );
    switch(&mut w, "section.housing", 1.0).unwrap();
    assert!(matches!(refused(&mut w, -0.1), EditError::OutOfRange(_)));
    assert!(matches!(refused(&mut w, 0.3), EditError::OutOfRange(_)));
    w.banks = None;
    assert!(
        matches!(refused(&mut w, 0.1), EditError::NeedsSection { needs, .. } if needs == "section.banks")
    );
}
