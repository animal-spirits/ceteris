//! Inference diagnostics of ADR 0053 (#754, #764): simulation-based calibration, Bayesian
//! stacking, the causal-validation runner, path signatures, the discrepancy scale and regime
//! scans, on toy models whose answer is known. Pass numbers were fixed in
//! `specs/inference/SPEC.md` before the first run.

use ceteris_calibrate::inference::Bounds;
use ceteris_calibrate::inference::causal::{self, Estimator, Panel, ShiftShare};
use ceteris_calibrate::inference::design::stream;
use ceteris_calibrate::inference::history::Target;
use ceteris_calibrate::inference::predictive::prior_predictive;
use ceteris_calibrate::inference::regime::{self, Regime};
use ceteris_calibrate::inference::sbc::{self, Ranks};
use ceteris_calibrate::inference::signature::signature;
use ceteris_calibrate::inference::stacking::{self, Stacking};
use ceteris_core::rng::Stream;

/// Test-local stream namespace for simulated data.
const DATA: u16 = 0xC1F0;

fn on_threads<T: Send>(n: usize, f: impl FnOnce() -> T + Send) -> T {
    rayon::ThreadPoolBuilder::new()
        .num_threads(n)
        .build()
        .unwrap()
        .install(f)
}

/// Observations per dimension of the conjugate normal model in the SBC tests.
const OBS: [u32; 2] = [10, 3];

fn normal_prior(s: &mut Stream) -> Vec<f64> {
    vec![s.normal(), s.normal()]
}

/// Sample means of `OBS[d]` draws from N(theta_d, 1).
fn sample_means(theta: &[f64], s: &mut Stream) -> Vec<f64> {
    OBS.iter()
        .zip(theta)
        .map(|(&n, &t)| (0..n).map(|_| t + s.normal()).sum::<f64>() / f64::from(n))
        .collect()
}

/// Draws from the exact posterior N(n ybar / (n + 1), 1 / (n + 1)) with its sd times `scale`.
fn conjugate_posterior(
    scale: f64,
) -> impl Fn(&[f64], u32, &mut Stream) -> Result<Vec<Vec<f64>>, String> + Sync {
    move |y, draws, s| {
        Ok((0..draws)
            .map(|_| {
                OBS.iter()
                    .zip(y)
                    .map(|(&n, &m)| {
                        let n = f64::from(n);
                        n * m / (n + 1.0) + scale * libm::sqrt(1.0 / (n + 1.0)) * s.normal()
                    })
                    .collect()
            })
            .collect())
    }
}

fn sbc_ranks(scale: f64, seed: u64) -> Ranks {
    sbc::run(
        normal_prior,
        sample_means,
        conjugate_posterior(scale),
        1000,
        99,
        seed,
    )
    .unwrap()
}

#[test]
fn sbc_on_a_toy_model_with_known_posterior_has_uniform_ranks() {
    let ranks = sbc_ranks(1.0, 1);
    for d in 0..2 {
        let u = ranks.uniformity(d, 20).unwrap();
        assert!(u.p_value >= 0.01, "dim {d}: {u:?}");
    }
}

#[test]
fn sbc_flags_an_overconfident_posterior() {
    let ranks = sbc_ranks(0.5, 1);
    for d in 0..2 {
        let u = ranks.uniformity(d, 20).unwrap();
        assert!(u.p_value < 1e-6, "dim {d}: {u:?}");
    }
}

/// Held-out log densities of `n` targets drawn from `truth`, under each variant N(mu, 1) in
/// `variants` represented by `k` ensemble members per target and a kernel density.
fn holdout_lpd(
    truth: impl Fn(&mut Stream) -> f64,
    variants: &[f64],
    k: u32,
    n: u32,
    seed: u64,
) -> Vec<Vec<f64>> {
    let y: Vec<f64> = (0..n)
        .map(|t| truth(&mut stream(seed, DATA, 0, t)))
        .collect();
    variants
        .iter()
        .enumerate()
        .map(|(m, mu)| {
            let members: Vec<Vec<f64>> = (0..n)
                .map(|t| {
                    let mut s = stream(seed, DATA, 10 + m as u32, t);
                    (0..k).map(|_| mu + s.normal()).collect()
                })
                .collect();
            stacking::kde_lpd(&members, &y).unwrap()
        })
        .collect()
}

fn mixture_of_two(s: &mut Stream) -> f64 {
    let mu = if s.uniform() < 0.3 { -2.0 } else { 2.0 };
    mu + s.normal()
}

#[test]
fn stacking_recovers_the_weights_of_a_mixture() {
    let lpd = holdout_lpd(mixture_of_two, &[-2.0, 2.0], 400, 2000, 3);
    let Stacking { weights, se, .. } = stacking::stack(&lpd, 50, 4).unwrap();
    assert!((weights[0] + weights[1] - 1.0).abs() < 1e-12);
    for (j, want) in [0.3, 0.7].into_iter().enumerate() {
        assert!((weights[j] - want).abs() <= 0.03, "{weights:?}");
        assert!(se[j] > 0.0 && se[j] < 0.05, "{se:?}");
    }
}

/// Data from the first of two variants, N(0, 1) and N(1, 1), ensembles of 32 members.
#[test]
fn stacking_puts_most_weight_on_the_true_model_in_a_toy_mixture() {
    let lpd = holdout_lpd(|s| s.normal(), &[0.0, 1.0], 32, 200, 5);
    let w = stacking::stack(&lpd, 20, 6).unwrap().weights;
    assert!(w[0] >= 0.9, "{w:?}");
}

/// 40 units over 20 periods, even units treated from period 10: unit and period effects, one
/// common factor with loadings in [0.5, 1.5], noise sd 0.1 and a constant `effect`. Returns the
/// panel and its counterfactual outcomes.
fn toy_panel(seed: u64, effect: f64) -> (Panel, Vec<f64>) {
    let (units, periods, start) = (40, 20, 10);
    let mut s = stream(seed, DATA, 1, 0);
    let period: Vec<f64> = (0..periods)
        .map(|t| 0.1 * t as f64 + 0.2 * s.normal())
        .collect();
    let factor: Vec<f64> = (0..periods).map(|_| s.normal()).collect();
    let treated: Vec<bool> = (0..units).map(|i| i % 2 == 0).collect();
    let mut y = Vec::with_capacity(units * periods);
    let mut counterfactual = Vec::with_capacity(units * periods);
    for (i, &tr) in treated.iter().enumerate() {
        let mut u = stream(seed, DATA, 2, i as u32);
        let (level, loading) = (u.normal(), 0.5 + u.uniform());
        for t in 0..periods {
            let base = level + period[t] + loading * factor[t] + 0.1 * u.normal();
            counterfactual.push(base);
            y.push(if tr && t >= start {
                base + effect
            } else {
                base
            });
        }
    }
    let panel = Panel {
        periods,
        y,
        treated,
        start,
    };
    (panel, counterfactual)
}

/// 300 regions, 12 sectors, shares normalised from exponential draws, standard normal shocks,
/// outcome `0.2 + 0.8 x + N(0, 0.1^2)`.
fn toy_shift_share(seed: u64) -> ShiftShare {
    let mut s = stream(seed, DATA, 3, 0);
    let shocks: Vec<f64> = (0..12).map(|_| s.normal()).collect();
    let mut shares = Vec::new();
    let mut outcome = Vec::new();
    for i in 0..300 {
        let mut r = stream(seed, DATA, 4, i);
        let e: Vec<f64> = (0..12).map(|_| -libm::log(1.0 - r.uniform())).collect();
        let total: f64 = e.iter().sum();
        let sh: Vec<f64> = e.iter().map(|v| v / total).collect();
        let x: f64 = sh.iter().zip(&shocks).map(|(a, g)| a * g).sum();
        outcome.push(0.2 + 0.8 * x + 0.1 * r.normal());
        shares.push(sh);
    }
    ShiftShare {
        shares,
        shocks,
        outcome,
    }
}

/// Each estimator's check against the known effect of the toy panel and shift-share data.
fn causal_checks(effect: f64) -> Vec<causal::Check> {
    let (panel, counterfactual) = toy_panel(7, effect);
    let truth = panel.att(&counterfactual);
    assert!((truth - effect).abs() < 1e-12);
    let mut checks = causal::validate_panel(&panel, truth, 12).unwrap();
    checks.push(causal::validate_shift_share(&toy_shift_share(8), 0.8).unwrap());
    let names: Vec<Estimator> = checks.iter().map(|c| c.estimator).collect();
    assert_eq!(
        names,
        [
            Estimator::DifferenceInDifferences,
            Estimator::SyntheticControl,
            Estimator::ShiftShare
        ]
    );
    checks
}

#[test]
fn causal_validation_runner_recovers_a_planted_effect_in_a_toy_panel() {
    for c in &causal_checks(1.0) {
        assert!(c.recovered(2.0), "{c:?}");
    }
}

fn assert_informative(c: &causal::Check) {
    assert!(
        c.se > 0.0 && c.se <= c.truth.abs() / 4.0,
        "uninformative: {c:?}"
    );
}

#[test]
fn causal_runner_standard_errors_are_informative() {
    for c in causal_checks(0.5) {
        if c.estimator != Estimator::SyntheticControl {
            assert_informative(&c);
        }
    }
}

/// Same pass rule, for synthetic control. First run, with the SE the root mean square of in-space
/// placebos: 0.179 against the bound 0.125, a miss. A 5x pre-MSPE placebo screen kept 0 of 20
/// placebos (the treated mean fits far tighter than single units). Unit bootstrap (#763): 0.016.
#[test]
fn synthetic_control_standard_error_is_informative() {
    assert_informative(&causal_checks(0.5)[1]);
}

#[test]
fn diagnostics_reproduce_their_digests_across_runs_and_thread_counts() {
    let lpd = holdout_lpd(mixture_of_two, &[-2.0, 2.0], 32, 500, 9);
    let digests = |threads: usize| {
        on_threads(threads, || {
            [
                sbc::run(
                    normal_prior,
                    sample_means,
                    conjugate_posterior(1.0),
                    200,
                    19,
                    10,
                )
                .unwrap()
                .digest(),
                stacking::stack(&lpd, 20, 11).unwrap().digest(),
            ]
        })
    };
    let one = digests(1);
    assert_eq!(one, digests(1));
    assert_eq!(one, digests(4));
}

#[test]
fn signature_terms_match_the_closed_form_on_a_linear_path() {
    let steps = 10;
    let series: Vec<Vec<f64>> = [(3.0, 0.5), (-1.0, -2.0)]
        .iter()
        .map(|&(a, b)| (0..=steps).map(|t| a + b * f64::from(t)).collect())
        .collect();
    let s = signature(&series, &[3.5, 0.0], &[2.0, 4.0]).unwrap();
    let t = f64::from(steps);
    let b = [0.25, -0.5, 1.0 / t];
    let level2 = b
        .iter()
        .flat_map(|bi| b.iter().map(move |bj| bi * bj * t * (t - 1.0) / 2.0));
    let want: Vec<f64> = b.iter().map(|bi| bi * t).chain(level2).collect();
    assert_eq!(s.len(), 12);
    for (got, want) in s.iter().zip(&want) {
        assert!(
            (got - want).abs() <= 1e-12 * want.abs().max(1.0),
            "{s:?} vs {want:?}"
        );
    }
}

#[test]
fn prior_predictive_matches_the_analytic_moments() {
    let prior = Bounds::new(vec![0.0], vec![2.0]).unwrap();
    let (mean, var) = prior_predictive(
        |th: &[f64], s: &mut Stream| vec![th[0] + s.normal()],
        &prior,
        4000,
        13,
    )
    .unwrap();
    assert!((mean[0] - 1.0).abs() <= 0.05, "{mean:?}");
    assert!((var[0] - 4.0 / 3.0).abs() <= 0.1, "{var:?}");
}

#[test]
fn target_scale_adds_observation_and_discrepancy_variance() {
    let t = Target {
        observed: 0.0,
        var_obs: 9.0,
        var_md: 16.0,
    };
    assert_eq!(t.scale(), 5.0);
}

/// 100 years of annual output on a 2 percent trend, times `wiggle(t)` and lognormal noise.
fn output(wiggle: impl Fn(f64) -> f64, noise: f64, seed: u64) -> Vec<f64> {
    let mut s = stream(seed, DATA, 5, 0);
    (0..100)
        .map(|t| {
            let t = f64::from(t);
            libm::exp(0.02 * t + wiggle(t) + noise * s.normal())
        })
        .collect()
}

#[test]
fn regime_scan_classifies_planted_paths() {
    let flat = |_: f64| 0.0;
    let cycle = |t: f64| 0.05 * libm::sin(2.0 * core::f64::consts::PI * t / 8.0);
    assert_eq!(
        regime::classify(15, &output(flat, 0.01, 14), 1.0).unwrap(),
        Regime::CrisisProne
    );
    assert_eq!(
        regime::classify(0, &output(cycle, 0.005, 15), 1.0).unwrap(),
        Regime::Cyclical
    );
    assert_eq!(
        regime::classify(0, &output(flat, 0.01, 16), 1.0).unwrap(),
        Regime::Stable
    );
}

#[test]
fn regime_scan_flags_posterior_mass_near_a_boundary() {
    let design: Vec<Vec<f64>> = (0..=10).map(|i| vec![f64::from(i) / 10.0]).collect();
    let regimes: Vec<Regime> = design
        .iter()
        .map(|x| {
            if x[0] < 0.5 {
                Regime::Stable
            } else {
                Regime::Cyclical
            }
        })
        .collect();
    let mass = regime::boundary_mass(
        &design,
        &regimes,
        &[0.1],
        &[vec![0.2], vec![0.48]],
        &[0.6, 0.4],
    );
    assert_eq!(mass, 0.4);
}
