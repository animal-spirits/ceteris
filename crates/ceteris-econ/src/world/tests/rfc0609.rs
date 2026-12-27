//! The tests of RFC 0609: interest on public debt follows the policy rate as governments renew their debt.

use super::*;
use crate::fiscal::{DEBT_RENEWAL, Government};

fn blank() -> Government {
    let mut g = government(2);
    g.interest_rate = vec![0.06 / 12.0, 0.01 / 12.0];
    g
}

/// A lasting rise of the policy rate reaches the debt by P236 a year; a rate that does not change leaves it alone.
#[test]
fn interest_on_the_debt_follows_the_policy_rate_as_debt_is_renewed() {
    let mut g = blank();
    let start = g.interest_rate.clone();
    g.renew_debt(&[0.05, 0.03], &[]);
    assert_eq!(g.interest_rate, start);
    for _ in 0..12 {
        g.renew_debt(&[0.07, 0.03], &[]);
    }
    let rise = (g.interest_rate[0] - start[0]) * 12.0;
    assert!((rise - 0.02 * DEBT_RENEWAL).abs() < 1e-12, "{rise}");
    assert_eq!(g.interest_rate[1], start[1]);
    // a cut below what the debt paid stops at 0
    for _ in 0..1200 {
        g.renew_debt(&[0.05, 0.0], &[]);
    }
    assert!((g.interest_rate[0] - start[0]).abs() < 1e-12);
    assert!((0.0..1e-12).contains(&g.interest_rate[1]));
}

/// The path of the United States from January 2000 to September 2004: with the federal funds rate of those months, the average rate on
/// federal debt held by the public, 6.4% in fiscal 2000, ends within half a point of the 4.1% of fiscal 2004.
#[test]
fn the_united_states_debt_of_2000_to_2004() {
    // Federal Reserve, FEDFUNDS, percent
    const FUNDS: [f64; 57] = [
        5.45, 5.73, 5.85, 6.02, 6.27, 6.53, 6.54, 6.50, 6.52, 6.51, 6.51, 6.40, 5.98, 5.49, 5.31,
        4.80, 4.21, 3.97, 3.77, 3.65, 3.07, 2.49, 2.09, 1.82, 1.73, 1.74, 1.73, 1.75, 1.75, 1.75,
        1.73, 1.74, 1.75, 1.75, 1.34, 1.24, 1.24, 1.26, 1.25, 1.26, 1.26, 1.22, 1.01, 1.03, 1.01,
        1.01, 1.00, 0.98, 1.00, 1.01, 1.00, 1.00, 1.00, 1.03, 1.26, 1.43, 1.61,
    ];
    // Budget of the United States 2006, Analytical Perspectives, Table 16-1: interest over the mean debt of the fiscal year
    const PAID: [f64; 4] = [6.17, 5.07, 4.27, 4.09];
    let mut g = government(1);
    g.interest_rate = vec![6.41 / 1200.0];
    let path: Vec<f64> = (FUNDS.iter())
        .map(|x| {
            g.renew_debt(&[x / 100.0], &[]);
            g.interest_rate[0] * 1200.0
        })
        .collect();
    for (year, paid) in PAID.iter().enumerate() {
        let months = &path[9 + 12 * year..21 + 12 * year];
        let mean = months.iter().sum::<f64>() / 12.0;
        assert!((mean - paid).abs() < 0.6, "{}: {mean} {paid}", 2001 + year);
    }
}

/// In a run a higher policy rate raises the interest that a government in debt pays, and nothing moves without monetary policy.
#[test]
fn a_rate_rise_costs_a_government_in_debt() {
    let run = |shock: f64, monetary: bool| {
        let w = monetary_sim().world().clone();
        let nc = w.inputs().n_countries();
        let mut w = w.with_fiscal(government(nc));
        w.fiscal.as_mut().unwrap().interest_rate = vec![0.05 / 12.0; nc];
        if !monetary {
            w.monetary = None;
        }
        let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        s.step().unwrap_or_else(|v| panic!("{v}"));
        let mut w = s.world().clone();
        if let Some(m) = &mut w.monetary {
            m.shock(0, shock);
        }
        let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        s.run_until(12).unwrap_or_else(|v| panic!("{v}"));
        s.world().clone()
    };
    let rate = |w: &EconWorld| w.fiscal.as_ref().unwrap().interest_rate[0];
    assert_eq!(rate(&run(0.0, false)), 0.05 / 12.0);
    let (calm, high) = (run(0.0, true), run(0.02, true));
    let rise = (rate(&high) - rate(&calm)) * 12.0;
    assert!((0.001..0.007).contains(&rise), "{rise}");
    let (_, back) = round_trip(&high);
    assert_eq!(back.fiscal, high.fiscal);
}
