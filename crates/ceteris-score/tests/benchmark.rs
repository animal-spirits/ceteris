//! The macro benchmarks and the log score against hand values and closed forms (spec 15.4; RFC
//! 0511; ADRs 0792 to 0795). Pass numbers fixed before the first run.

use ceteris_score::benchmark::{Var1, ar1, combination, point_crps, random_walk, weo};
use ceteris_score::metrics::{crps, log_score};
use ceteris_score::predictive::{Mixture, Normal};

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

/// A fixed stream of standard normals: SplitMix64 for uniforms, Box-Muller for normals.
struct Draws(u64);

impl Draws {
    fn uniform(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        ((z >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }

    fn normal(&mut self) -> f64 {
        let (u, v) = (self.uniform(), self.uniform());
        libm::sqrt(-2.0 * libm::log(u)) * libm::cos(std::f64::consts::TAU * v)
    }
}

/// Fair ensemble CRPS of `batches` independent ensembles of `m` draws from `draw`: the mean and
/// its Monte Carlo standard error.
fn ensemble_crps(batches: usize, m: usize, y: f64, mut draw: impl FnMut() -> f64) -> (f64, f64) {
    let values: Vec<f64> = (0..batches)
        .map(|_| {
            let members: Vec<f64> = (0..m).map(|_| draw()).collect();
            crps(&members, y)
        })
        .collect();
    let n = batches as f64;
    let mean = values.iter().sum::<f64>() / n;
    let var = values.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / (n - 1.0);
    (mean, (var / n).sqrt())
}

#[test]
fn gaussian_crps_and_log_score_match_hand_values() {
    // CRPS(N(0, 1), 0) = 2 phi(0) - 1 / sqrt(pi) = sqrt(2 / pi) - 1 / sqrt(pi).
    let n01 = Normal::new(0.0, 1.0);
    assert!(close(n01.crps(0.0), 0.233_694_977_255_109_13, 1e-15));
    // -ln phi(0) = ln sqrt(2 pi).
    assert!(close(n01.log_score(0.0), 0.918_938_533_204_672_7, 1e-15));
    // N(0.5, 2^2) at 1: z = 0.25.
    let n = Normal::new(0.5, 2.0);
    assert!(close(n.crps(1.0), 0.516_999_625_798_808_3, 1e-14));
    assert!(close(n.log_score(1.0), 1.643_335_713_764_618, 1e-14));
    // PIT and the 90% band.
    assert_eq!(n01.cdf(0.0), 0.5);
    assert!(close(n01.quantile(0.95), 1.644_853_626_951_472_2, 1e-14));
    let (lo, hi) = n.central_interval(0.9);
    assert!(close(lo, 0.5 - 2.0 * 1.644_853_626_951_472_2, 1e-13));
    assert!(close(hi, 0.5 + 2.0 * 1.644_853_626_951_472_2, 1e-13));
}

#[test]
fn gaussian_crps_matches_a_large_ensemble_within_monte_carlo_error() {
    let n = Normal::new(1.0, 1.5);
    let mut draws = Draws(7);
    for y in [1.0, -0.5, 4.0] {
        let (mean, se) = ensemble_crps(16, 4000, y, || 1.0 + 1.5 * draws.normal());
        assert!(se < 0.01, "standard error {se}");
        assert!(
            (mean - n.crps(y)).abs() < 3.0 * se,
            "y {y}: ensemble {mean} +- {se}, closed form {}",
            n.crps(y)
        );
    }
}

#[test]
fn point_crps_is_the_absolute_error() {
    assert_eq!(point_crps(2.0, 3.5), 1.5);
    assert_eq!(point_crps(3.5, 2.0), 1.5);
    // a Gaussian shrinking to the point tends to it
    assert!(close(Normal::new(2.0, 1e-9).crps(3.5), 1.5, 1e-8));
}

/// The five-point series of the hand fit: pairs (1, 2), (2, 4), (4, 3), (3, 5).
const SERIES: [f64; 5] = [1.0, 2.0, 4.0, 3.0, 5.0];

#[test]
fn ar1_matches_the_hand_ols_fit() {
    // x mean 2.5, y mean 3.5, Sxx 5, Sxy 2: phi 0.4, c 2.5. Residuals -0.9, 0.7, -1.1, 1.3,
    // RSS 4.2 over T - k = 2: s^2 = 2.1. X'X = [[4, 10], [10, 30]], inverse [[1.5, -0.5],
    // [-0.5, 0.2]].
    let fit = Var1::fit(&[&SERIES]).unwrap();
    assert!(close(fit.intercept()[0], 2.5, 1e-12));
    assert!(close(fit.coefficients()[0][0], 0.4, 1e-12));
    assert!(close(fit.residual_covariance()[0][0], 2.1, 1e-12));
    // One step from 5: mean 2.5 + 0.4 * 5 = 4.5; x' (X'X)^-1 x = 1.5 - 5 + 5 = 1.5, so the
    // variance is 2.1 (1 + 1.5) = 5.25, the OLS prediction variance.
    let one = ar1(&SERIES, 1).unwrap();
    assert!(close(one.mean, 4.5, 1e-12));
    assert!(close(one.sd * one.sd, 5.25, 1e-12));
    // Two steps: mean 2.5 + 0.4 * 4.5 = 4.3. Innovations 2.1 (1 + 0.16) = 2.436. Gradient of
    // c (1 + phi) + phi^2 y_T: (1.4, c + 2 phi y_T) = (1.4, 6.5); g' (X'X)^-1 g = 2.94 - 9.1 +
    // 8.45 = 2.29, times 2.1 is 4.809. Total 7.245.
    let two = ar1(&SERIES, 2).unwrap();
    assert!(close(two.mean, 4.3, 1e-12));
    assert!(close(two.sd * two.sd, 7.245, 1e-12));
}

#[test]
fn the_ar1_is_the_var1_of_one_variable() {
    let fit = Var1::fit(&[&SERIES]).unwrap();
    for h in 1..=3 {
        assert_eq!(ar1(&SERIES, h).unwrap(), fit.forecast(h).marginal(0));
    }
}

#[test]
fn var1_recovers_its_generating_process() {
    // z_t = c + A z_{t-1} + e_t, e ~ N(0, diag(1, 0.25)), 20,000 years: OLS standard errors are
    // under 0.01, so a 0.05 band is more than five of them.
    let c = [1.0, 0.5];
    let a = [[0.5, 0.1], [-0.2, 0.3]];
    let mut draws = Draws(11);
    let n = 20_000;
    let (mut u, mut v) = (vec![0.0; n], vec![0.0; n]);
    for t in 1..n {
        u[t] = c[0] + a[0][0] * u[t - 1] + a[0][1] * v[t - 1] + draws.normal();
        v[t] = c[1] + a[1][0] * u[t - 1] + a[1][1] * v[t - 1] + 0.5 * draws.normal();
    }
    let fit = Var1::fit(&[&u, &v]).unwrap();
    let (ci, ai, sigma) = (
        fit.intercept(),
        fit.coefficients(),
        fit.residual_covariance(),
    );
    for i in 0..2 {
        assert!(close(ci[i], c[i], 0.05), "c {ci:?}");
        for l in 0..2 {
            assert!(close(ai[i][l], a[i][l], 0.05), "A {ai:?}");
        }
    }
    assert!(close(sigma[0][0], 1.0, 0.05) && close(sigma[1][1], 0.25, 0.05));
    assert!(close(sigma[0][1], 0.0, 0.05) && sigma[0][1] == sigma[1][0]);
    // one step ahead the parameter term is of order k / T, so the variance is about Sigma
    let one = fit.forecast(1);
    assert!(close(one.cov[0][0], sigma[0][0], 0.01));
    // at three steps the innovation variance alone is Sigma + A Sigma A' + A^2 Sigma A^2'
    let three = fit.forecast(3);
    assert!(three.cov[0][0] > one.cov[0][0] && three.cov[0][1] == three.cov[1][0]);
}

#[test]
fn reordering_a_var_permutes_its_forecasts() {
    let u = [2.1, 2.9, 1.2, 0.4, 1.8, 2.6, 3.1, 2.2, 1.5, 2.0, 2.4];
    let v = [4.0, 3.6, 5.1, 6.2, 5.5, 4.8, 4.1, 4.4, 5.0, 4.9, 4.6];
    let w = [1.9, 2.3, 2.0, 1.1, 0.9, 1.6, 2.4, 2.8, 2.1, 1.7, 1.8];
    let fwd = Var1::fit(&[&u, &v, &w]).unwrap().forecast(3);
    let rev = Var1::fit(&[&w, &v, &u]).unwrap().forecast(3);
    for i in 0..3 {
        assert!(close(fwd.mean[i], rev.mean[2 - i], 1e-12));
        for j in 0..3 {
            assert!(close(fwd.cov[i][j], rev.cov[2 - i][2 - j], 1e-12));
            assert_eq!(fwd.cov[i][j], fwd.cov[j][i]);
        }
    }
}

#[test]
fn unusable_samples_are_errors() {
    // T - k must be at least one: an AR(1) needs four years
    assert!(ar1(&SERIES[..3], 1).is_err());
    assert!(ar1(&SERIES[..4], 1).is_ok());
    // a constant series is collinear with the intercept
    assert!(ar1(&[2.0; 6], 1).is_err());
    // two copies of one series are collinear
    assert!(Var1::fit(&[&SERIES, &SERIES]).is_err());
    // y_t = 2 + 0.5 y_{t-1} exactly has no residual variance
    assert!(ar1(&[0.0, 2.0, 3.0, 3.5, 3.75, 3.875], 1).is_err());
    // lengths differ, a value is not finite
    assert!(Var1::fit(&[&SERIES, &SERIES[..4]]).is_err());
    assert!(ar1(&[1.0, 2.0, f64::NAN, 3.0, 4.0], 1).is_err());
}

#[test]
fn random_walk_matches_hand_values() {
    // differences 1, 2, -1, 2: sigma^2 = 10 / 4 = 2.5; two steps 5.0
    let two = random_walk(&SERIES, 2).unwrap();
    assert_eq!(two.mean, 5.0);
    assert!(close(two.sd * two.sd, 5.0, 1e-12));
    assert!(random_walk(&[1.0], 1).is_err());
    assert!(random_walk(&[1.0, 1.0, 1.0], 1).is_err());
}

#[test]
fn weo_gaussian_takes_the_root_mean_square_of_past_errors() {
    // errors 1, -1, 2: mean square 6 / 3 = 2, about zero, so a bias is kept
    let g = weo(3.0, &[1.0, -1.0, 2.0]).unwrap();
    assert_eq!(g.mean, 3.0);
    assert!(close(g.sd, 2f64.sqrt(), 1e-15));
    assert!(close(weo(0.0, &[1.0, 1.0]).unwrap().sd, 1.0, 1e-15));
    assert!(weo(3.0, &[]).is_err());
    assert!(weo(3.0, &[0.0, 0.0]).is_err());
}

#[test]
fn a_one_component_mixture_is_its_gaussian() {
    let n = Normal::new(0.3, 0.7);
    let m = Mixture::equal(&[n]);
    for y in [-2.0, 0.3, 1.1] {
        assert!(close(m.crps(y), n.crps(y), 1e-14));
        assert!(close(m.log_score(y), n.log_score(y), 1e-14));
        assert!(close(m.cdf(y), n.cdf(y), 1e-15));
    }
}

#[test]
fn mixture_crps_matches_a_large_ensemble_within_monte_carlo_error() {
    let parts = [
        Normal::new(-1.0, 0.5),
        Normal::new(2.0, 1.0),
        Normal::new(0.5, 2.0),
    ];
    let w = [0.5, 0.3, 0.2];
    let mix = Mixture::new(&w, &parts);
    let mut draws = Draws(3);
    for y in [0.0, 2.5, -3.0] {
        let (mean, se) = ensemble_crps(16, 4000, y, || {
            let u = draws.uniform();
            let c = if u < 0.5 {
                parts[0]
            } else if u < 0.8 {
                parts[1]
            } else {
                parts[2]
            };
            c.mean + c.sd * draws.normal()
        });
        assert!(se < 0.01, "standard error {se}");
        assert!(
            (mean - mix.crps(y)).abs() < 3.0 * se,
            "y {y}: ensemble {mean} +- {se}, closed form {}",
            mix.crps(y)
        );
    }
}

#[test]
fn mixture_log_score_pit_and_band_match_direct_evaluation() {
    let parts = [Normal::new(-1.0, 0.5), Normal::new(2.0, 1.0)];
    let mix = Mixture::new(&[3.0, 1.0], &parts);
    assert_eq!(mix.weights(), &[0.75, 0.25]);
    for y in [-1.0, 0.4, 2.0] {
        let f: f64 = parts
            .iter()
            .zip(mix.weights())
            .map(|(c, w)| w * libm::exp(-c.log_score(y)))
            .sum();
        assert!(close(mix.log_score(y), -libm::log(f), 1e-13));
    }
    // a miss 40 sds out is finite
    assert!(mix.log_score(60.0).is_finite());
    let (lo, hi) = mix.central_interval(0.9);
    assert!(close(mix.cdf(lo), 0.05, 1e-12) && close(mix.cdf(hi), 0.95, 1e-12));
}

#[test]
fn the_combination_weighs_each_benchmark_equally() {
    let rw = random_walk(&SERIES, 1).unwrap();
    let ar = ar1(&SERIES, 1).unwrap();
    let w = weo(4.0, &[1.0, -1.0, 2.0]).unwrap();
    let mix = combination(&[rw, ar, w]);
    assert_eq!(mix.components(), &[rw, ar, w]);
    for wi in mix.weights() {
        assert!(close(*wi, 1.0 / 3.0, 1e-15));
    }
}

#[test]
fn ensemble_log_score_matches_the_hand_value_at_two_and_three_members() {
    // Two members -1, 1: s = sqrt 2, quartiles -0.5 and 0.5, so h = 1.06 (1 / 1.34) 2^(-1/5) =
    // 0.68864; a = sqrt(2 (1 - h^2 / 2)) = 1.23522; at y = 0.3 the density is the mean of the two
    // kernels at +-a.
    assert!(close(
        log_score(&[-1.0, 1.0], 0.3),
        1.970_972_438_663_358_5,
        1e-12
    ));
    // Three members 0, 1, 3: s = 1.5275, IQR / 1.34 = 1.1194, h = 0.95251, a = 0.95747.
    assert!(close(
        log_score(&[0.0, 1.0, 3.0], 0.5),
        1.380_840_151_819_096_5,
        1e-12
    ));
}

#[test]
fn ensemble_log_score_does_not_depend_on_member_order_and_is_equivariant() {
    let x = [0.3, -1.2, 2.2, 0.9, 1.4, -0.1, 0.0, 3.3];
    let mut r = x;
    r.reverse();
    assert_eq!(log_score(&x, 0.7), log_score(&r, 0.7));
    // log score of a x + b at a y + b is the log score plus ln a
    let scaled: Vec<f64> = x.iter().map(|v| 2.0 * v + 3.0).collect();
    assert!(close(
        log_score(&scaled, 2.0 * 0.7 + 3.0),
        log_score(&x, 0.7) + libm::log(2.0),
        1e-12
    ));
}

#[test]
fn ensemble_log_score_of_a_gaussian_ensemble_tends_to_the_gaussian_log_score() {
    // 4000 members at the normal's quantiles: the variance-corrected density is within 2e-3 of
    // the normal's log score; without the correction it would be 0.5 ln(1 + h^2) = 0.02 high at
    // the centre.
    let n = Normal::new(0.0, 1.0);
    let m = 4000;
    let members: Vec<f64> = (0..m)
        .map(|i| n.quantile((i as f64 + 0.5) / m as f64))
        .collect();
    for y in [0.0, 1.0, -2.0] {
        assert!(
            close(log_score(&members, y), n.log_score(y), 2e-3),
            "y {y}: {} vs {}",
            log_score(&members, y),
            n.log_score(y)
        );
    }
    // a far miss scores finite, by log-sum-exp
    let far = log_score(&members, 1e3);
    assert!(far.is_finite() && far > 1e4);
}

#[test]
#[should_panic(expected = "do not spread")]
fn ensemble_log_score_refuses_members_with_no_spread() {
    log_score(&[1.0, 1.0, 1.0], 1.0);
}

fn rel_close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol * b.abs()
}

#[test]
fn ordinary_values_are_pinned_to_the_bit() {
    // Values of the first implementation (fe9081da); the guards for extreme scales leave them
    // unchanged.
    assert_eq!(random_walk(&SERIES, 2).unwrap().sd, 2.236_067_977_499_79);
    assert_eq!(
        random_walk(&[0.3, -1.7, 2.9, 0.1], 1).unwrap().sd,
        3.316_624_790_355_399_4
    );
    assert_eq!(
        weo(3.0, &[1.0, -1.0, 2.0]).unwrap().sd,
        std::f64::consts::SQRT_2
    );
    assert_eq!(
        weo(0.4, &[0.7, -1.3, 0.2, 2.9]).unwrap().sd,
        1.630_184_038_690_110_7
    );
    let x = [0.3, -1.2, 2.2, 0.9, 1.4, -0.1, 0.0, 3.3];
    assert_eq!(log_score(&x, 0.7), 1.288_399_634_297_725_7);
    assert_eq!(log_score(&[-1.0, 1.0], 0.3), 1.970_972_438_663_358_3);
    let n = Normal::new(0.5, 2.0);
    assert_eq!(n.crps(1.0), 0.516_999_625_798_808_1);
    assert_eq!(Normal::new(-0.3, 0.7).crps(2.9), 2.805_067_975_056_143_6);
    assert_eq!(
        n.central_interval(0.9),
        (-2.789_707_253_902_945_7, 3.789_707_253_902_944)
    );
    assert_eq!(
        n.central_interval(0.99),
        (-4.651_658_607_097_801, 5.651_658_607_097_794)
    );
    let parts = [
        Normal::new(-1.0, 0.5),
        Normal::new(2.0, 1.0),
        Normal::new(0.5, 2.0),
    ];
    let mix = Mixture::new(&[0.2, 0.7, 0.1], &parts);
    assert_eq!(
        mix.weights(),
        &[
            0.200_000_000_000_000_04,
            0.700_000_000_000_000_1,
            0.100_000_000_000_000_02
        ]
    );
    assert_eq!(mix.crps(0.4), 0.679_874_840_148_019);
    assert_eq!(mix.crps(-2.5), 2.849_207_646_182_877_7);
    assert_eq!(mix.log_score(0.4), 2.295_282_217_882_492_8);
    assert_eq!(mix.quantile(0.95), 3.536_425_049_700_976);
    assert_eq!(
        mix.central_interval(0.9),
        (-1.479_909_480_330_664_7, 3.536_425_049_700_976)
    );
}

#[test]
fn benchmark_spreads_far_from_one_stay_representable() {
    // CodeRabbit 4965005247: squaring 1e160 overflows, though the sd is representable.
    let rw = random_walk(&[0.0, 1e160], 1).unwrap();
    assert!(rel_close(rw.sd, 1e160, 1e-15), "{}", rw.sd);
    assert!(rel_close(
        random_walk(&[0.0, 1e160], 4).unwrap().sd,
        2e160,
        1e-15
    ));
    assert!(rel_close(weo(0.0, &[1e160]).unwrap().sd, 1e160, 1e-15));
    // and squaring 1e-170 underflows to zero, though the series moves
    let tiny = random_walk(&[0.0, 1e-170, 0.0], 1).unwrap();
    assert!(rel_close(tiny.sd, 1e-170, 1e-15), "{}", tiny.sd);
    assert!(rel_close(
        weo(0.0, &[1e-170, -1e-170]).unwrap().sd,
        1e-170,
        1e-15
    ));
    // a spread beyond f64 is an error, not a panic
    assert!(random_walk(&[0.0, 1e308], 4).is_err());
    assert!(random_walk(&[-1e308, 1e308], 1).is_err());
    // zero spread is still refused
    assert!(random_walk(&[2.0, 2.0], 1).is_err());
    assert!(weo(1.0, &[0.0]).is_err());
}

#[test]
fn ensemble_log_score_shifts_by_the_log_of_the_scale() {
    // CodeRabbit 4965005261: at 1e-200 the variance underflows, at 1e200 it overflows.
    let base = log_score(&[-1.0, 1.0], 0.3);
    for c in [1e-200, 1e200, 1e-300, 1e300] {
        let got = log_score(&[-c, c], 0.3 * c);
        let want = base + libm::log(c);
        assert!(
            (got - want).abs() <= 1e-12 * want.abs().max(1.0),
            "scale {c}: {got} vs {want}"
        );
    }
    let x = [0.3, -1.2, 2.2, 0.9, 1.4, -0.1, 0.0, 3.3];
    let big: Vec<f64> = x.iter().map(|v| v * 1e250).collect();
    assert!(close(
        log_score(&big, 0.7e250),
        log_score(&x, 0.7) + libm::log(1e250),
        1e-10
    ));
}

#[test]
fn a_miss_beyond_f64_scores_infinite_not_nan() {
    // CodeRabbit 4965005275: every log-sum-exp term is -inf.
    let n = Normal::new(0.0, 1.0);
    assert_eq!(n.log_score(1e200), f64::INFINITY);
    assert_eq!(Mixture::equal(&[n]).log_score(1e200), f64::INFINITY);
    assert_eq!(log_score(&[-1.0, 1.0], 1e200), f64::INFINITY);
}

#[test]
fn gaussian_crps_with_a_subnormal_sd_is_the_absolute_error() {
    // CodeRabbit 4965005290: z = 1 / 1e-310 overflows; the CRPS rounds to 1.
    let n = Normal::new(0.0, 1e-310);
    assert_eq!(n.crps(1.0), 1.0);
    assert_eq!(n.crps(-2.0), 2.0);
}

#[test]
fn central_bands_near_full_level_have_interior_ends() {
    // CodeRabbit 4965005303: 1 - tail rounds to 1 at level 1 - 2^-53.
    let level = 0.999_999_999_999_999_9;
    let n = Normal::new(0.0, 1.0);
    let (lo, hi) = n.central_interval(level);
    assert!(
        lo.is_finite() && hi.is_finite() && lo < -8.0 && hi > 8.0,
        "{lo} {hi}"
    );
    assert_eq!(hi, -lo);
    let shifted = Normal::new(1.0, 2.0).central_interval(level);
    assert!(close(shifted.0, 1.0 + 2.0 * lo, 1e-13) && close(shifted.1, 1.0 + 2.0 * hi, 1e-13));
    let (mlo, mhi) = Mixture::equal(&[n]).central_interval(level);
    assert!(
        close(mlo, lo, 1e-12) && close(mhi, hi, 1e-12),
        "{mlo} {mhi}"
    );
    let two = Mixture::equal(&[Normal::new(-1.0, 0.5), Normal::new(2.0, 1.0)]);
    let (a, b) = two.central_interval(level);
    assert!(
        a.is_finite() && b.is_finite() && a < -5.0 && b > 9.0,
        "{a} {b}"
    );
}

#[test]
fn mixture_weights_far_above_one_normalise() {
    // CodeRabbit 4965005309: the total of 1e308 and 1e308 overflows.
    let n = Normal::new(0.0, 1.0);
    let big = Mixture::new(&[1e308, 1e308], &[n, n]);
    assert_eq!(big.weights(), &[0.5, 0.5]);
    assert_eq!(big.weights(), Mixture::new(&[1.0, 1.0], &[n, n]).weights());
    assert!(close(big.crps(0.3), n.crps(0.3), 1e-15));
    let uneven = Mixture::new(&[1.5e308, 0.5e308], &[n, n]);
    assert!(close(uneven.weights()[0], 0.75, 1e-15) && close(uneven.weights()[1], 0.25, 1e-15));
}

#[test]
fn mixture_crps_with_extreme_sds_matches_its_gaussian() {
    // CodeRabbit 4965005321: sd^2 underflows at 1e-200 and overflows at 1e155.
    for sd in [1e-200, 1e155, 1e-160, 1e200] {
        let n = Normal::new(0.0, sd);
        let m = Mixture::equal(&[n]);
        for y in [0.0, 0.5 * sd, -2.0 * sd] {
            let (got, want) = (m.crps(y), n.crps(y));
            assert!(
                rel_close(got, want, 1e-13),
                "sd {sd} y {y}: {got} vs {want}"
            );
        }
    }
    // two components on different scales: the pair's sd is their hypot
    let parts = [Normal::new(0.0, 1e-200), Normal::new(1e-200, 2e-200)];
    let small = Mixture::equal(&parts);
    let unit = Mixture::equal(&[Normal::new(0.0, 1.0), Normal::new(1.0, 2.0)]);
    assert!(rel_close(
        small.crps(0.5e-200),
        1e-200 * unit.crps(0.5),
        1e-13
    ));
}

#[test]
fn mixture_quantile_with_a_huge_sd_is_finite() {
    // CodeRabbit 4965005342: the bracket mean +- 40 sd overflows at sd 1e307.
    let m = Mixture::equal(&[Normal::new(0.0, 1e307)]);
    let q = m.quantile(0.95);
    assert!(rel_close(q, 1.644_853_626_951_472e307, 1e-12), "{q}");
    assert!(rel_close(
        m.quantile(0.05),
        -1.644_853_626_951_472e307,
        1e-12
    ));
    let (lo, hi) = m.central_interval(0.9);
    assert!(lo.is_finite() && hi.is_finite());
}
