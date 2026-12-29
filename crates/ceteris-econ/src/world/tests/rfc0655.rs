//! The tests of RFC 0655: a government closes a large deficit.

use super::*;
use crate::fiscal::{
    BudgetRule, CONSOLIDATION, Government, LARGE_DEFICIT, N_REVENUE, PERSONAL_INCOME,
};

/// GDP a month, minor units.
const GDP: i128 = 1_000_000_000;

/// One government that takes a quarter of GDP and would spend `deficit` of GDP more.
fn one(deficit: f64) -> Government {
    let mut g = government(1);
    let f = &mut g.fiscal[0];
    (f.compliance, f.depreciation, f.build_rate) = (1.0, 0.0, 0.0);
    for x in &mut f.instruments {
        x.rate = 0.0;
    }
    let tax = &mut f.instruments[PERSONAL_INCOME];
    (tax.rate, tax.informality, tax.capacity) = (0.25, 0.0, 1.0);
    g.reference_rate = vec![g.fiscal[0].instruments.map(|x| x.rate)];
    let total: f64 = g.spending_share[0].iter().sum();
    g.spending_share[0] = g.spending_share[0].map(|s| s / total * (0.25 + deficit) / 0.25);
    g.rule = vec![BudgetRule::new(0.25, 1.0, 1.0)];
    g
}

/// The primary deficits over GDP of `months` months without debt, output at its potential.
fn deficits(g: &mut Government, months: usize) -> Vec<f64> {
    let mut bases = [None; N_REVENUE];
    bases[PERSONAL_INCOME] = Some(GDP);
    (0..months)
        .map(|_| {
            let b = &g.step(&[bases], &[], &[0], &[0.0], &[0.0], &[])[0];
            (b.spending - b.revenue.iter().sum::<i128>()) as f64 / GDP as f64
        })
        .collect()
}

/// A deficit of 8% of GDP falls by a point and a half a year once a year's mean shows it, until it is no longer large. One of 4%
/// stays.
#[test]
fn a_large_deficit_closes_as_in_the_data() {
    let mut g = one(0.08);
    let path = deficits(&mut g, 120);
    let begins = path.iter().position(|d| *d < 0.0799).unwrap();
    assert!((6..18).contains(&begins), "{begins}");
    let year = path[begins] - path[begins + 12];
    assert!((year - CONSOLIDATION).abs() < 1e-3, "{year}");
    let end = path[119];
    assert!(end < LARGE_DEFICIT && end > LARGE_DEFICIT - 0.02, "{end}");
    let small = deficits(&mut one(0.04), 120);
    assert!((small[119] - 0.04).abs() < 1e-6);
}

/// Interest counts: a government without a primary deficit that pays a tenth of GDP on its debt cuts its spending.
#[test]
fn interest_is_part_of_the_deficit() {
    let mut g = one(0.0);
    g.interest_rate = vec![0.01];
    let mut bases = [None; N_REVENUE];
    bases[PERSONAL_INCOME] = Some(GDP);
    let owed = 10 * GDP;
    let first = g.step(&[bases], &[], &[owed], &[0.0], &[0.0], &[])[0].spending;
    let mut last = first;
    for _ in 0..36 {
        last = g.step(&[bases], &[], &[owed], &[0.0], &[0.0], &[])[0].spending;
    }
    assert!(last < first, "{last} {first}");
}

/// In surplus a government gives its effort up again.
#[test]
fn the_effort_ends_in_surplus() {
    let mut g = one(-0.01);
    g.rule[0].effort = 0.02;
    let path = deficits(&mut g, 60);
    assert!((path[0] + 0.03).abs() < 1e-6, "{}", path[0]);
    assert!((path[59] + 0.01).abs() < 1e-6, "{}", path[59]);
}
