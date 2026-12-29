//! The tests of RFC 0654: new public debt costs more where there is more of it, and while lenders are wary.

use super::*;
use crate::fiscal::{
    BudgetRule, DEBT_PREMIUM, DEBT_RENEWAL, DEFAULTS, Government, HAIRCUT, N_REVENUE,
    PERSONAL_INCOME, SHUT_OUT,
};
use crate::settlement::HIGH_INCOME;

/// What a country whose debt has grown by 10% of GDP pays more on new debt, with lenders who ask `mood` of everyone.
fn asked(income: f64, own: bool, mood: f64) -> f64 {
    let rule = BudgetRule {
        opening_debt: 0.5,
        owed: 0.6,
        ..BudgetRule::new(0.25, income, 1.0)
    };
    rule.premium(own, mood)
}

/// 10% of GDP more debt costs 0.45 points in an emerging country, 0.26 in a rich one that shares its bank and 0.03 in a rich
/// one with its own, whose debt wary lenders do not leave.
#[test]
fn spreads_respond_to_debt_and_stress() {
    let poor = 0.5 * HIGH_INCOME;
    for (premium, income, own) in [
        (DEBT_PREMIUM[0], poor, true),
        (DEBT_PREMIUM[0], poor, false),
        (DEBT_PREMIUM[1], HIGH_INCOME, false),
        (DEBT_PREMIUM[2], HIGH_INCOME, true),
    ] {
        assert!((asked(income, own, 0.0) - 0.1 * premium).abs() < 1e-12);
        let stress = asked(income, own, 0.01) - asked(income, own, 0.0);
        let want = if income < HIGH_INCOME || !own {
            0.01
        } else {
            0.0
        };
        assert!((stress - want).abs() < 1e-12, "{stress}");
    }
    // the debt of the first month asks nothing
    assert_eq!(BudgetRule::new(0.25, poor, 1.0).premium(true, 0.0), 0.0);
}

/// The interest on the whole debt takes the premium as debt is renewed.
#[test]
fn the_premium_reaches_the_debt_as_it_is_renewed() {
    let mut g: Government = government(2);
    g.interest_rate = vec![0.06 / 12.0; 2];
    for _ in 0..12 {
        g.renew_debt(&[0.05; 2], &[0.01, 0.0]);
    }
    let rise = 12.0 * (g.interest_rate[0] - g.interest_rate[1]);
    assert!((rise - 0.01 * DEBT_RENEWAL).abs() < 1e-12, "{rise}");
}

/// A poor country that owes 45% of GDP defaults with the frequency of the data, 2.2% a year. More debt and wary lenders bring
/// it nearer. A rich country with its own bank never does.
#[test]
fn defaults_come_with_debt_and_stress() {
    let hazard = |income: f64, own: bool, owed: f64, mood: f64| {
        let rule = BudgetRule {
            owed,
            ..BudgetRule::new(0.25, income, 1.0)
        };
        rule.default_hazard(own, mood)
    };
    let poor = 0.5 * HIGH_INCOME;
    let usual = hazard(poor, true, 0.45, 0.0);
    assert!((usual - 0.022).abs() < 0.0005, "{usual}");
    let more = hazard(poor, true, 1.45, 0.0) - usual;
    assert!((more - DEFAULTS * DEBT_PREMIUM[0]).abs() < 1e-12);
    assert!((hazard(poor, true, 0.45, 0.01) - usual - 0.01 * DEFAULTS).abs() < 1e-12);
    assert_eq!(hazard(HIGH_INCOME, true, 3.0, 0.05), 0.0);
    assert!(hazard(HIGH_INCOME, false, 1.0, 0.0) > 0.0);
    assert_eq!(
        BudgetRule::new(0.25, poor, 1.0).default_hazard(true, 0.0),
        0.0
    );
}

/// Over many draws lenders stay away for the mean of the data.
#[test]
fn lenders_come_back_after_five_years_on_average() {
    let mut rule = BudgetRule::new(0.25, 1.0, 1.0);
    let n = 100_000;
    let (mut defaults, mut out) = (0, 0);
    let mut state = 1u64;
    for _ in 0..n {
        // xorshift
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let u = (state >> 11) as f64 / (1u64 << 53) as f64;
        defaults += u32::from(rule.meet_lenders(u, 0.5));
        out += u32::from(rule.shut_out);
    }
    let years = f64::from(out) / f64::from(defaults) / 12.0;
    assert!((years / SHUT_OUT - 1.0).abs() < 0.1, "{years}");
}

/// A government that lenders have left spends what its interest leaves of its revenue.
#[test]
fn a_government_that_is_shut_out_balances_its_budget() {
    let mut g = government(1);
    g.rule = vec![BudgetRule {
        shut_out: true,
        ..BudgetRule::new(0.25, 1.0, 1.0)
    }];
    g.interest_rate = vec![0.01];
    let mut bases = [None; N_REVENUE];
    bases[PERSONAL_INCOME] = Some(1_000_000_000);
    let shares: f64 = g.spending_share[0].iter().sum();
    g.spending_share[0] = g.spending_share[0].map(|s| 1.5 * s / shares);
    let b = &g.step(&[bases], &[], &[1_000_000_000], &[0.0], &[0.0], &[])[0];
    let balance = b.revenue.iter().sum::<i128>() - b.spending - b.interest;
    assert!(b.interest > 0 && balance.abs() < 10, "{balance}");
}

/// In a run a default takes the haircut off what the government owes its savers, whose claims fall by as much, and is logged.
#[test]
fn a_default_takes_the_haircut_off_the_debt() {
    let mut w = rfc0587::on();
    let debt = vec![1_000_000_000_000; w.inputs.n_countries()];
    w.open_debt(&debt);
    if w.monetary.is_none() {
        let n = w.inputs.n_countries();
        let rule = crate::monetary::Rule {
            r_star: 0.02,
            a_pi: 1.5,
            a_y: 0.5,
            pi_star: 0.02,
            lower_bound: 0.0,
        };
        w = w.with_monetary(crate::monetary::Policy::floating(n, rule));
    }
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    sim.step().unwrap();
    let mut w = sim.world().clone();
    for r in &mut w.fiscal.as_mut().unwrap().rule {
        // a debt that no one lends to again
        (r.rich, r.owed) = (false, 1e3);
    }
    let gov = w.layout.accounts.government[0];
    let holders = w.fiscal.as_ref().unwrap().debt_holders[0];
    let before = [gov, holders].map(|a| w.ledger.money_wide(a));
    let owed = w.fiscal.as_ref().unwrap().debt(&[before[0]])[0];
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    sim.step().unwrap();
    let w = sim.world();
    let events = w.events().events().iter();
    let default = events
        .filter(|e| e.kind == crate::events::SOVEREIGN_DEFAULT && e.system.0 == 232)
        .find(|e| e.subject.0 == 0)
        .expect("a default");
    let lost = before[1] - w.ledger.money_wide(holders);
    assert!((default.value - HAIRCUT).abs() < 0.02, "{}", default.value);
    assert!(
        (lost as f64 / owed as f64 - HAIRCUT).abs() < 0.02,
        "{lost} {owed}"
    );
    assert!(w.fiscal.as_ref().unwrap().rule[0].shut_out);
}
