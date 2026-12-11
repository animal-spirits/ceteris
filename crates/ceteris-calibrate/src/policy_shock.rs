//! Scoring of P5a gate item 2, the policy-rate shock (RFC 0451, ADRs 0619 to 0621, #1099).
//!
//! Inputs are paired responses, branch minus baseline per ensemble member, at months
//! `h = 0..=HORIZON` after the shock. A sign criterion is met when the 90% bootstrap interval of
//! the members' window means lies wholly on its side of zero; a timing criterion is read on the
//! ensemble mean path, and so is the output depth band. Every response holds exactly
//! [`MEMBERS`] members. A run with no stock of private loans has
//! no credit response and does not meet the credit criterion.

use ceteris_core::rng::Seed;
use ceteris_run::effects::{BOOTSTRAP_LEVEL, BOOTSTRAP_REPS, bootstrap_mean};
use std::ops::RangeInclusive;

/// Months scored after the shock month.
pub const HORIZON: usize = 48;
/// Members of the gate ensemble, each response's exact size (ADR 0621).
pub const MEMBERS: usize = 32;

/// Months in which the output trough must fall.
pub const OUTPUT_TROUGH: RangeInclusive<usize> = 6..=30;
/// Months over which mean output must be below baseline.
pub const OUTPUT_MEAN: RangeInclusive<usize> = 6..=24;
/// Smallest and largest output trough depth, as a log difference.
pub const OUTPUT_DEPTH: RangeInclusive<f64> = 0.001..=0.03;
/// Months over which the mean price level must be below baseline.
pub const PRICES_MEAN: RangeInclusive<usize> = 24..=48;
/// Months over which the mean effective exchange rate must be appreciated.
pub const FX_IMPACT: RangeInclusive<usize> = 0..=2;
/// Months in which the largest appreciation must fall.
pub const FX_PEAK: RangeInclusive<usize> = 0..=36;
/// Months over which mean real private credit must be below baseline.
pub const CREDIT_MEAN: RangeInclusive<usize> = 12..=36;

/// Paired log responses, `[member][h]` with `h` in `0..=HORIZON`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Responses {
    /// Real value added of the shocked country.
    pub output: Vec<Vec<f64>>,
    /// Its consumer price level.
    pub prices: Vec<Vec<f64>>,
    /// Its nominal effective exchange rate, up is appreciation.
    pub fx: Vec<Vec<f64>>,
    /// Real stock of loans to its private non-financial agents; `None` when the run has none.
    pub credit: Option<Vec<Vec<f64>>>,
}

/// The criteria of item 2, in the order [`score`] returns them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Criterion {
    /// The ensemble mean output path is lowest in [`OUTPUT_TROUGH`].
    OutputTroughTiming,
    /// Mean output over [`OUTPUT_MEAN`] is below baseline.
    OutputBelow,
    /// The ensemble mean trough depth lies in [`OUTPUT_DEPTH`].
    OutputDepth,
    /// The mean price level over [`PRICES_MEAN`] is below baseline.
    PricesBelow,
    /// The mean effective rate over [`FX_IMPACT`] is appreciated.
    FxAppreciatesOnImpact,
    /// The ensemble mean appreciation is largest in [`FX_PEAK`].
    FxPeakTiming,
    /// Mean real private credit over [`CREDIT_MEAN`] is below baseline.
    CreditBelow,
    /// Every present response holds exactly [`MEMBERS`] members.
    Members,
}

/// One criterion's outcome: the statistic it was read on and whether it is met.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Check {
    /// Which criterion.
    pub criterion: Criterion,
    /// The window mean, the trough or peak month, or the depth.
    pub value: f64,
    /// Whether the criterion is met.
    pub met: bool,
}

/// Every criterion of item 2 on `r`, with the bootstrap keyed by `seed`.
///
/// # Panics
///
/// If a present response has no members or a member's path is not `HORIZON + 1` long.
pub fn score(r: &Responses, seed: Seed) -> Vec<Check> {
    let output_mean = mean_path(&r.output);
    let trough = argext(&output_mean, |a, b| a < b);
    let depth = -output_mean[trough];
    let fx_mean = mean_path(&r.fx);
    let peak = argext(&fx_mean, |a, b| a > b);
    let below = |x: &[Vec<f64>], w: &RangeInclusive<usize>| sign(x, w, seed, -1.0);
    let check = |criterion, (value, met)| Check {
        criterion,
        value,
        met,
    };
    vec![
        check(
            Criterion::OutputTroughTiming,
            (trough as f64, OUTPUT_TROUGH.contains(&trough)),
        ),
        check(Criterion::OutputBelow, below(&r.output, &OUTPUT_MEAN)),
        check(
            Criterion::OutputDepth,
            (depth, OUTPUT_DEPTH.contains(&depth)),
        ),
        check(Criterion::PricesBelow, below(&r.prices, &PRICES_MEAN)),
        check(
            Criterion::FxAppreciatesOnImpact,
            sign(&r.fx, &FX_IMPACT, seed, 1.0),
        ),
        check(
            Criterion::FxPeakTiming,
            (peak as f64, FX_PEAK.contains(&peak)),
        ),
        check(
            Criterion::CreditBelow,
            r.credit
                .as_ref()
                .map_or((f64::NAN, false), |c| below(c, &CREDIT_MEAN)),
        ),
        check(Criterion::Members, {
            let n = r.output.len();
            let same = [&r.prices, &r.fx]
                .into_iter()
                .chain(r.credit.as_ref())
                .all(|x| x.len() == n);
            (n as f64, same && n == MEMBERS)
        }),
    ]
}

/// Item 2 is met when every criterion is.
pub fn met(checks: &[Check]) -> bool {
    checks.iter().all(|c| c.met)
}

fn checked(x: &[Vec<f64>]) {
    assert!(!x.is_empty(), "a response needs at least one member");
    assert!(
        x.iter().all(|m| m.len() == HORIZON + 1),
        "each member's path covers months 0 to {HORIZON}"
    );
}

fn mean_path(x: &[Vec<f64>]) -> Vec<f64> {
    checked(x);
    (0..=HORIZON)
        .map(|h| x.iter().map(|m| m[h]).sum::<f64>() / x.len() as f64)
        .collect()
}

/// The first month whose value beats every earlier one under `better`.
fn argext(path: &[f64], better: impl Fn(f64, f64) -> bool) -> usize {
    (1..path.len()).fold(
        0,
        |best, h| {
            if better(path[h], path[best]) { h } else { best }
        },
    )
}

/// The window mean and whether its interval lies wholly on the side of `side` (+1 or -1).
fn sign(x: &[Vec<f64>], w: &RangeInclusive<usize>, seed: Seed, side: f64) -> (f64, bool) {
    checked(x);
    let n = (w.end() - w.start() + 1) as f64;
    let means: Vec<f64> = x
        .iter()
        .map(|m| m[w.clone()].iter().sum::<f64>() / n)
        .collect();
    let i = bootstrap_mean(&means, seed, BOOTSTRAP_REPS, BOOTSTRAP_LEVEL);
    let met = if side > 0.0 { i.lo > 0.0 } else { i.hi < 0.0 };
    (i.mean, met)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A textbook response: output troughs at 18 months at -0.5%, prices fall from month 12,
    /// the currency appreciates 1% on impact and decays, credit falls from month 6; members
    /// differ by small offsets.
    fn textbook(members: usize) -> Responses {
        let path = |f: &dyn Fn(f64) -> f64, k: usize| -> Vec<f64> {
            (0..=HORIZON)
                .map(|h| f(h as f64) * (1.0 + 0.01 * k as f64))
                .collect()
        };
        let each = |f: &dyn Fn(f64) -> f64| (0..members).map(|k| path(f, k)).collect();
        let hump = |h: f64| -0.005 * (h / 18.0) * (1.0 - h / 18.0).exp();
        let late = |h: f64| {
            if h < 12.0 {
                0.0
            } else {
                -0.001 * (h - 11.0) / 37.0
            }
        };
        let fx = |h: f64| 0.01 * 0.9_f64.powf(h);
        let credit = |h: f64| if h < 6.0 { 0.0005 } else { -0.002 };
        Responses {
            output: each(&hump),
            prices: each(&late),
            fx: each(&fx),
            credit: Some(each(&credit)),
        }
    }

    #[test]
    fn a_textbook_response_meets_every_criterion() {
        let checks = score(&textbook(32), Seed(1));
        assert!(met(&checks), "{checks:?}");
        assert_eq!(checks[0].value, 18.0);
        assert!((checks[2].value - 0.005).abs() < 1e-3);
    }

    #[test]
    fn a_run_without_private_loans_does_not_meet_item_2() {
        let mut r = textbook(MEMBERS);
        r.credit = None;
        let checks = score(&r, Seed(1));
        assert!(!met(&checks));
        assert_eq!(
            checks
                .iter()
                .filter(|c| !c.met)
                .map(|c| c.criterion)
                .collect::<Vec<_>>(),
            [Criterion::CreditBelow]
        );
    }

    #[test]
    fn an_early_trough_a_tiny_response_and_a_depreciation_each_fail() {
        let mut early = textbook(32);
        for m in &mut early.output {
            m[2] = -0.02;
        }
        let failed = |r: &Responses| -> Vec<Criterion> {
            score(r, Seed(1))
                .into_iter()
                .filter(|c| !c.met)
                .map(|c| c.criterion)
                .collect()
        };
        assert_eq!(failed(&early), [Criterion::OutputTroughTiming]);

        let mut tiny = textbook(32);
        for m in &mut tiny.output {
            m.iter_mut().for_each(|x| *x *= 0.1);
        }
        assert_eq!(failed(&tiny), [Criterion::OutputDepth]);

        let mut weak = textbook(32);
        for m in &mut weak.fx {
            m.iter_mut().for_each(|x| *x = -*x);
        }
        assert!(failed(&weak).contains(&Criterion::FxAppreciatesOnImpact));
    }

    #[test]
    fn a_price_puzzle_in_the_first_year_is_not_scored() {
        let mut r = textbook(32);
        for m in &mut r.prices {
            m[..12].iter_mut().for_each(|x| *x = 0.002);
        }
        assert!(met(&score(&r, Seed(1))));
    }

    #[test]
    fn a_zero_response_meets_no_sign_criterion() {
        let zero = vec![vec![0.0; HORIZON + 1]; 32];
        let r = Responses {
            output: zero.clone(),
            prices: zero.clone(),
            fx: zero.clone(),
            credit: Some(zero),
        };
        let checks = score(&r, Seed(1));
        for c in [1, 3, 4, 6] {
            assert!(!checks[c].met, "{:?}", checks[c]);
        }
    }

    /// One member's textbook response passes every other criterion with a zero-width interval,
    /// so the ensemble size is a criterion of its own.
    #[test]
    fn a_response_short_of_32_members_does_not_meet_item_2() {
        for n in [1, MEMBERS - 1] {
            let checks = score(&textbook(n), Seed(1));
            assert!(!met(&checks));
            let failed: Vec<_> = checks
                .iter()
                .filter(|c| !c.met)
                .map(|c| c.criterion)
                .collect();
            assert_eq!(failed, [Criterion::Members], "{n} members");
        }
        let mut uneven = textbook(MEMBERS);
        uneven.fx.pop();
        assert!(!met(&score(&uneven, Seed(1))));
    }
}
