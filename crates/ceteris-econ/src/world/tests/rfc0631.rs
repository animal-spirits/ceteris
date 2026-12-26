//! The tests of RFC 0631: households borrow less against their homes where the real mortgage rate is higher.

use super::rfc0597::run;
use super::rfc0612::{mortgaged, owed};
use crate::banks::{HOME_RATE, HOME_RATE_SPEED};

/// Where the real mortgage rate is a point above that of the first month for good, and home prices are as before, households owe
/// less by a year's part of the way to where the rate brings them. The neighbour's stay.
#[test]
fn dearer_mortgages_are_fewer() {
    let calm = run(mortgaged(), 6);
    let mut w = calm.clone();
    let c = |i: usize| w.inputs.country_of(i);
    let home: Vec<usize> = (0..w.inputs.n_provinces()).filter(|&i| c(i) == 0).collect();
    let housing = w.housing.as_mut().unwrap();
    for &i in &home {
        housing.rate[i] -= 0.01;
    }
    let (dear, usual) = (run(w, 12), run(calm, 12));
    let gap = |c| owed(&dear, c) as f64 / owed(&usual, c) as f64;
    let fall = 1.0 - gap(0);
    let due = HOME_RATE_SPEED * HOME_RATE * 0.01;
    assert!((due * 0.95..due * 1.4).contains(&fall), "{fall} of {due}");
    assert!((gap(1) - 1.0).abs() < 1e-3);
}
