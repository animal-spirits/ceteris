//! The tests of RFC 0703: pay that grows with what workers make.

use super::rfc0681::{after, gap, with};
use super::*;

const ON: &str = "section.pay_growth";

/// The part of its workers who have work in each country, and pay in each province, after 25 years.
fn at_work(sections: &[&str]) -> (Vec<f64>, Vec<f64>) {
    let start = world();
    let mut params = start.params().clone();
    params.pigl.eps = 1e-3;
    let start = EconWorld::new(
        Arc::new(start.inputs().clone()),
        params,
        start.trade().clone(),
    );
    let w = after(with(start, sections), 300);
    let sums = |own: &Vec<u32>| {
        let jobs: f64 = (own.iter().flat_map(|&i| w.layout.enterprises(i as usize)))
            .map(|e| w.employment[e])
            .sum();
        jobs / own
            .iter()
            .map(|&i| w.labour_supply(i as usize))
            .sum::<f64>()
    };
    (
        w.layout.country_provinces.iter().map(sums).collect(),
        w.wage,
    )
}

/// In a world that grows, pay keeps up only where workers are short, by the growth over P39. With the section as many have work as
/// in a world that stands still, and pay ends as high.
#[test]
fn a_growing_world_needs_no_shortage_of_workers() {
    let growth = "section.growth";
    let (still, _) = at_work(&[]);
    let (short, pay) = at_work(&[growth]);
    let (kept, asked) = at_work(&[growth, ON]);
    let shortage = crate::growth::YEARLY / 12.0 / EconParams::default().kappa_w;
    for c in 0..still.len() {
        assert!(
            short[c] - still[c] > 0.7 * shortage,
            "{c}: {short:?} {still:?}"
        );
        assert!(
            (kept[c] - still[c]).abs() < 0.2 * shortage,
            "{c}: {kept:?} {still:?}"
        );
    }
    assert!(gap(&asked, &pay, 0.0) < 0.03, "{asked:?} {pay:?}");
}

/// People ask for the gains of the past where a worker makes no more, and for less each year as they see none.
#[test]
fn people_ask_for_the_gains_that_they_are_used_to() {
    use crate::pay_growth::{HEARD, KEPT, PayGrowth};
    let mut x = PayGrowth::open(&[0.03], vec![0.0], vec![0.0]);
    assert_eq!(x.asked, [0.03 / 12.0]);
    for _ in 0..12 {
        x.step(vec![0.0], vec![0.0], &[0.0]);
    }
    assert!((12.0 * x.asked[0] - (1.0 - HEARD) * KEPT * 0.03).abs() < 1e-12);
    // pay and what a worker makes grow alike: that growth is what they ask for in the end
    for m in 1..=240 {
        let now = 0.02 * f64::from(m) / 12.0;
        x.step(vec![now], vec![now], &[0.0]);
    }
    assert!((12.0 * x.asked[0] - 0.02).abs() < 1e-6);
}

/// A snapshot keeps what people are used to, before the first month is over and after.
#[test]
fn what_people_are_used_to_survives_a_snapshot() {
    for months in [0, 7] {
        let w = after(with(world(), &["section.growth", ON]), months);
        let (_, back) = round_trip(&w);
        assert_eq!(back.pay_growth, w.pay_growth);
        assert_eq!(back.pay_growth.unwrap().used_to.is_empty(), months == 0);
    }
}
