//! The tests of RFC 0617: a government's primary balance follows the output gap and its debt.

use super::*;
use crate::fiscal::{BUDGET_RULE, BudgetRule, Government, N_REVENUE, PERSONAL_INCOME};
use crate::settlement::HIGH_INCOME;
use crate::systems::{SEED, output_and_potential, schedule};

/// GDP a month, minor units.
const GDP: i128 = 1_000_000_000;

/// Two governments that take 25% of GDP and spend it, the first of a high-income country.
fn two() -> Government {
    let mut g = government(2);
    for f in &mut g.fiscal {
        (f.compliance, f.depreciation, f.build_rate) = (1.0, 0.0, 0.0);
        for x in &mut f.instruments {
            x.rate = 0.0;
        }
        let tax = &mut f.instruments[PERSONAL_INCOME];
        (tax.rate, tax.informality, tax.capacity) = (0.25, 0.0, 1.0);
    }
    g.reference_rate = (g.fiscal.iter())
        .map(|f| f.instruments.map(|x| x.rate))
        .collect();
    let total: f64 = g.spending_share[0].iter().sum();
    g.spending_share = vec![g.spending_share[0].map(|s| s / total); 2];
    g.rule = vec![
        BudgetRule::new(0.25, HIGH_INCOME, 1.0),
        BudgetRule::new(0.25, 0.99 * HIGH_INCOME, 1.0),
    ];
    g
}

/// The primary balance over GDP of a month with `debt` years of GDP owed and the output gap `gap`.
fn balances(g: &mut Government, debt: f64, gap: f64) -> [f64; 2] {
    let mut bases = [None; N_REVENUE];
    bases[PERSONAL_INCOME] = Some(GDP);
    let owed = (debt * 12.0 * GDP as f64) as i128;
    let budgets = g.step(&[bases; 2], &[], &[owed; 2], &[gap; 2], &[0.0; 2], &[]);
    let b: Vec<f64> = (budgets.iter())
        .map(|b| (b.revenue.iter().sum::<i128>() - b.spending) as f64 / GDP as f64)
        .collect();
    [b[0], b[1]]
}

/// The first month's debt asks nothing. A slump of 10% moves the primary balance by 10 times the estimate of each group of
/// countries, and debt higher by 20% of GDP by a fifth of it.
#[test]
fn the_primary_balance_moves_as_estimated() {
    let mut g = two();
    for x in balances(&mut g, 0.6, 0.0) {
        assert!(x.abs() < 1e-6, "{x}");
    }
    let slump = balances(&mut g, 0.6, -0.1);
    let indebted = balances(&mut g, 0.8, 0.0);
    for (c, group) in [1, 0].into_iter().enumerate() {
        let [gap, debt] = BUDGET_RULE[group];
        assert!((slump[c] + 0.1 * gap).abs() < 1e-6, "{slump:?}");
        assert!((indebted[c] - 0.2 * debt).abs() < 1e-6, "{indebted:?}");
    }
    // no debt is large enough to make spending negative
    let [x, _] = balances(&mut g, 1e3, 0.0);
    assert!((x - 0.25).abs() < 1e-6, "{x}");
}

/// With `section.fiscal` on, a world whose output falls below potential spends more than its share of revenue, by the rule of
/// each country's income.
#[test]
fn a_slump_opens_a_deficit_in_a_run() {
    let run = |ruled: bool| {
        let mut w = rfc0587::on();
        let rules = &mut w.fiscal.as_mut().unwrap().rule;
        assert_eq!(rules.len(), w.inputs.n_countries());
        if !ruled {
            rules.clear();
        }
        let mut sim = Sim::new(w, schedule(), SEED);
        sim.step().unwrap_or_else(|e| panic!("{e}"));
        let mut w = sim.world().clone();
        for l in &mut w.employment {
            *l *= 0.8;
        }
        let mut sim = Sim::new(w, schedule(), SEED);
        sim.step().unwrap_or_else(|e| panic!("{e}"));
        sim.world().clone()
    };
    let (with, without) = (run(true), run(false));
    let (output, potential) = output_and_potential(&with);
    let budgets = |w: &EconWorld| w.scratch.fiscal.budgets.clone();
    for (c, (a, b)) in budgets(&with).iter().zip(budgets(&without)).enumerate() {
        let rule = &with.fiscal.as_ref().unwrap().rule[c];
        let gap = libm::log(output[c] / potential[c]);
        assert!(gap < -0.01, "{gap}");
        let gdp = b.revenue.iter().sum::<i128>() as f64 / rule.revenue;
        let more = (a.spending - b.spending) as f64 / gdp;
        assert!((more + rule.gap * gap).abs() < 1e-3, "{c}: {more} {gap}");
    }
}

/// The rule and the debt it started from survive a snapshot.
#[test]
fn a_budget_rule_survives_a_snapshot() {
    let mut sim = Sim::new(rfc0587::on(), schedule(), SEED);
    sim.step().unwrap_or_else(|e| panic!("{e}"));
    let w = sim.world();
    let rules = &w.fiscal.as_ref().unwrap().rule;
    assert!(rules.iter().all(|r| r.opening_debt.is_finite()));
    let (_, back) = round_trip(w);
    assert_eq!(&back.fiscal.as_ref().unwrap().rule, rules);
}
