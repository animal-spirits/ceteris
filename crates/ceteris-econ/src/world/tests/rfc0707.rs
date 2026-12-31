//! The tests of RFC 0707: people who expect their central bank's target in part, and not only the inflation of the past.

use super::rfc0647::{SECTIONS, pegged};
use super::*;
use crate::sections::switch;

/// What people of each country expect after 60 years in which prices everywhere rise by `monthly` more than the banks aim at.
fn expected(anchored: bool, monthly: f64) -> Vec<f64> {
    let mut w = pegged(SECTIONS);
    if anchored {
        switch(&mut w, "section.anchored_expectations", 1.0).unwrap();
    }
    let n = w.inputs.n_countries();
    for month in 0..720 {
        for p in &mut w.price_index {
            *p *= libm::exp(monthly);
        }
        // the banks read the same prices, by which people know a currency that falls freely
        let level = vec![libm::exp(monthly * f64::from(month)); n];
        let bank = w.monetary.as_mut().unwrap();
        bank.step(&level, &vec![1.0; n], &vec![1.0; n]);
        w.update_expectation();
    }
    w.currencies.unwrap().expected_inflation
}

/// Prices that rise less than their target for ever are expected to go on so in full, or with the section by P351 of it, by those whose
/// currency floats and those whose bank pegs to one of them. Where a currency falls freely nobody expects the
/// target.
#[test]
fn people_expect_the_target_in_part() {
    let falling = -0.002;
    let near = |x: &[f64], want: f64| x.iter().all(|x| (x / want - 1.0).abs() < 1e-3);
    assert!(near(&expected(false, falling), falling));
    assert!(near(&expected(true, falling), PAST_INFLATION * falling));
    let free = 0.2;
    assert!(near(&expected(true, free), free));
}

/// Pay that rises as fast as prices were expected to gains nothing, however fast they rose, and pay that rises faster gains the rest. Without
/// the section pay is judged by prices as they are.
#[test]
fn people_judge_their_pay_by_the_prices_they_expect() {
    let used_to = |anchored: bool| {
        let mut w = pegged(SECTIONS);
        w.anchored_expectations = anchored;
        w.pay_growth = Some(Default::default());
        crate::systems::pay_growth(&mut w);
        w.pay_growth.as_mut().unwrap().used_to.fill(0.0);
        let expected = 0.004;
        w.currencies
            .as_mut()
            .unwrap()
            .expected_inflation
            .fill(expected);
        for _ in 0..600 {
            for p in &mut w.price_index {
                *p *= libm::exp(expected - 0.002);
            }
            for x in &mut w.wage {
                *x *= libm::exp(expected + 0.001);
            }
            crate::systems::pay_growth(&mut w);
        }
        w.pay_growth.unwrap().used_to[0]
    };
    assert!((used_to(true) - 0.001).abs() < 1e-9);
    assert!((used_to(false) - 0.003).abs() < 1e-9);
}

/// A year in which prices double in one month, as when a currency's peg ends, is no free fall; one in which they double over the months is.
/// Without the section both are.
#[test]
fn a_step_is_no_free_fall() {
    let falls = |anchored: bool, rises: [f64; 12]| {
        let mut w = pegged(SECTIONS);
        w.anchored_expectations = anchored;
        let n = w.inputs.n_countries();
        let mut level = 1.0;
        // two calm years, so that the year's prices start at any month
        for rise in [0.0; 25].into_iter().chain(rises) {
            level *= libm::exp(rise);
            let bank = w.monetary.as_mut().unwrap();
            bank.step(&vec![level; n], &vec![1.0; n], &vec![1.0; n]);
        }
        w.falls_freely(0)
    };
    let double = libm::log(2.0);
    for month in 0..12 {
        let step = std::array::from_fn(|k| if k == month { double } else { 0.0 });
        assert!(falls(false, step) && !falls(true, step));
    }
    assert!(falls(false, [double / 12.0; 12]) && falls(true, [double / 12.0; 12]));
}

/// The section needs central banks, whose targets people expect, and a snapshot keeps it.
#[test]
fn anchored_expectations_restore_exactly() {
    let name = "section.anchored_expectations";
    assert!(switch(&mut world(), name, 1.0).is_err());
    let mut w = pegged(SECTIONS);
    switch(&mut w, name, 1.0).unwrap();
    let (bytes, back) = round_trip(&w);
    assert_eq!(canonical(12, &back), bytes);
    assert!(back.anchored_expectations);
}
