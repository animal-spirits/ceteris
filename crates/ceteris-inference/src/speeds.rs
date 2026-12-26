//! Moment statistics for the price and wage speeds (#242, P9 Branch E2), as pre-registered in
//! `specs/inference/PREREGISTRATION.md` section 3. Pure functions of simulated series; the runs
//! that produce the series and the calibration that moves the parameters are separate.

use crate::rho::slope;

/// Pass bands of section 3, fixed 2026-11-30 before any run.
pub mod band {
    /// P03a kappa1: Calvo-equivalent monthly frequency (Nakamura and Steinsson 2008).
    pub const KAPPA1_FREQUENCY: (f64, f64) = (0.09, 0.12);
    /// P03b kappa2: inventory-gap half-life, months (structural bound, labelled estimate).
    pub const KAPPA2_MAX_HALF_LIFE: f64 = 24.0;
    /// P39 kappa_w: Phillips slope on the unemployment gap, negative with this magnitude.
    pub const KAPPA_W_SLOPE_MAGNITUDE: (f64, f64) = (0.03, 0.67);
    /// P40 delta_w: share of notional nominal wage cuts still realised as cuts.
    pub const DELTA_W_CUT_SHARE: (f64, f64) = (0.05, 0.10);
    /// P41 eta: US Okun coefficient.
    pub const ETA_OKUN_US: (f64, f64) = (-0.55, -0.30);
    /// P41 eta: band for the advanced economies, at least `ETA_OKUN_SHARE` of them inside.
    pub const ETA_OKUN_ADVANCED: (f64, f64) = (-0.54, -0.23);
    pub const ETA_OKUN_SHARE: f64 = 0.70;
    /// HP smoothing for annual data, as in Ball, Leigh and Loungani (2017).
    pub const HP_LAMBDA_ANNUAL: f64 = 100.0;

    pub fn inside((lo, hi): (f64, f64), x: f64) -> bool {
        (lo..=hi).contains(&x)
    }
}

/// Half-life in months of a decaying gap `g_0, g_1, ...` (shocked minus baseline branch), from
/// the least-squares AR(1) coefficient through the origin, `rho = sum g_t g_{t+1} / sum g_t^2`.
/// `None` when `rho` is not in (0, 1): the gap does not decay monotonically.
pub fn half_life(gap: &[f64]) -> Option<f64> {
    let (num, den) = gap
        .windows(2)
        .fold((0.0, 0.0), |(n, d), w| (n + w[0] * w[1], d + w[0] * w[0]));
    let rho = num / den;
    (rho > 0.0 && rho < 1.0).then(|| libm::log(0.5f64) / libm::log(rho))
}

/// Monthly price-change frequency whose Calvo price level closes a gap with half-life `h`:
/// `f = 1 - 0.5^(1/h)`, the share of the gap closed each month.
pub fn calvo_frequency(h: f64) -> f64 {
    1.0 - libm::pow(0.5f64, 1.0 / h)
}

/// Hodrick-Prescott cycle `y - tau`, where `tau` solves `(I + lambda D'D) tau = y` with `D` the
/// second-difference operator. Dense elimination; the series are a few decades long.
pub fn hp_cycle(y: &[f64], lambda: f64) -> Vec<f64> {
    let n = y.len();
    assert!(n >= 3, "need at least three points");
    let mut a = vec![vec![0.0; n]; n];
    for (i, row) in a.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    for k in 0..n - 2 {
        let d = [(k, 1.0), (k + 1, -2.0), (k + 2, 1.0)];
        for &(i, di) in &d {
            for &(j, dj) in &d {
                a[i][j] += lambda * di * dj;
            }
        }
    }
    let mut b = y.to_vec();
    for c in 0..n {
        let (top, rest) = a.split_at_mut(c + 1);
        let pivot = &top[c];
        for (i, row) in rest.iter_mut().enumerate() {
            let f = row[c] / pivot[c];
            if f != 0.0 {
                for (x, p) in row[c..].iter_mut().zip(&pivot[c..]) {
                    *x -= f * p;
                }
                b[c + 1 + i] -= f * b[c];
            }
        }
    }
    let mut tau = vec![0.0; n];
    for r in (0..n).rev() {
        let s: f64 = (r + 1..n).map(|k| a[r][k] * tau[k]).sum();
        tau[r] = (b[r] - s) / a[r][r];
    }
    y.iter().zip(&tau).map(|(v, t)| v - t).collect()
}

/// Okun coefficient: the slope of the unemployment gap (percentage points) on the output gap
/// (percent), both HP cycles of annual series at lambda 100: `output` in levels, `unemployment`
/// as a rate in percent.
pub fn okun(output: &[f64], unemployment: &[f64]) -> Option<(f64, f64)> {
    let lny: Vec<f64> = output.iter().map(|v| 100.0 * libm::log(*v)).collect();
    let ygap = hp_cycle(&lny, band::HP_LAMBDA_ANNUAL);
    let ugap = hp_cycle(unemployment, band::HP_LAMBDA_ANNUAL);
    slope(&ygap, &ugap)
}

/// Phillips slope: annual inflation less expected inflation (percent) on the unemployment gap
/// (percentage points, HP cycle at lambda 100 of the rate in percent).
pub fn phillips(inflation_gap: &[f64], unemployment: &[f64]) -> Option<(f64, f64)> {
    let ugap = hp_cycle(unemployment, band::HP_LAMBDA_ANNUAL);
    slope(&ugap, inflation_gap)
}

/// Share of the observations whose `notional` annual nominal wage change (the paired
/// `delta_w = 0` branch) is a cut and whose `actual` change is still a cut. `None` with no
/// notional cut.
pub fn realised_cut_share(notional: &[f64], actual: &[f64]) -> Option<f64> {
    assert_eq!(notional.len(), actual.len());
    let (cuts, kept) = notional
        .iter()
        .zip(actual)
        .filter(|(n, _)| **n < 0.0)
        .fold((0usize, 0usize), |(c, k), (_, a)| {
            (c + 1, k + usize::from(*a < 0.0))
        });
    (cuts > 0).then(|| kept as f64 / cuts as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calvo_frequency_of_an_ar1_gap_is_one_minus_rho() {
        let gap: Vec<f64> = (0..60).map(|t| 0.9f64.powi(t)).collect();
        let h = half_life(&gap).unwrap();
        assert!((h - libm::log(0.5f64) / libm::log(0.9f64)).abs() < 1e-12);
        assert!((calvo_frequency(h) - 0.1).abs() < 1e-12);
    }

    #[test]
    fn a_gap_that_does_not_decay_has_no_half_life() {
        assert_eq!(half_life(&[1.0, 1.0, 1.0]), None);
        assert_eq!(half_life(&[1.0, -0.5, 0.25]), None);
    }

    #[test]
    fn hp_cycle_of_a_linear_trend_is_zero() {
        let y: Vec<f64> = (0..20).map(|t| 3.0 + 0.5 * t as f64).collect();
        for c in hp_cycle(&y, 100.0) {
            assert!(c.abs() < 1e-9, "{c}");
        }
    }

    #[test]
    fn hp_cycle_sums_to_zero() {
        let y: Vec<f64> = (0..25).map(|t| ((t * 7) % 5) as f64).collect();
        let s: f64 = hp_cycle(&y, 100.0).iter().sum();
        assert!(s.abs() < 1e-9, "{s}");
    }

    #[test]
    fn okun_recovers_a_planted_coefficient() {
        let years = 30;
        let trend: Vec<f64> = (0..years).map(|t| 0.02 * t as f64).collect();
        let cycle: Vec<f64> = (0..years)
            .map(|t| 0.02 * libm::sin(t as f64 * 0.9) + 0.01 * libm::cos(t as f64 * 2.3))
            .collect();
        let output: Vec<f64> = trend
            .iter()
            .zip(&cycle)
            .map(|(a, b)| libm::exp(a + b))
            .collect();
        // HP is linear and removes linear trends, so the gap of u is -0.4 times the output gap.
        let unemployment: Vec<f64> = output
            .iter()
            .enumerate()
            .map(|(t, v)| 5.0 + 0.1 * t as f64 - 0.4 * 100.0 * libm::log(*v))
            .collect();
        let (b, se) = okun(&output, &unemployment).unwrap();
        assert!((b + 0.4).abs() < 1e-9, "{b}");
        assert!(se < 1e-9);
    }

    #[test]
    fn phillips_recovers_a_planted_slope() {
        let u: Vec<f64> = (0..20).map(|t| 5.0 + libm::sin(t as f64 * 0.8)).collect();
        let ugap = hp_cycle(&u, 100.0);
        let pi: Vec<f64> = ugap.iter().map(|g| -0.3 * g).collect();
        let (b, _) = phillips(&pi, &u).unwrap();
        assert!((b + 0.3).abs() < 1e-9, "{b}");
    }

    #[test]
    fn realised_cut_share_counts_only_notional_cuts() {
        let notional = [-0.02, -0.01, 0.03, -0.04, 0.0];
        let actual = [-0.001, 0.005, 0.03, 0.002, -0.01];
        assert_eq!(realised_cut_share(&notional, &actual), Some(1.0 / 3.0));
        assert_eq!(realised_cut_share(&[0.01], &[0.01]), None);
    }

    #[test]
    fn bands_match_the_pre_registration() {
        assert!(band::inside(band::KAPPA1_FREQUENCY, 0.108));
        assert!(!band::inside(band::KAPPA1_FREQUENCY, 0.05));
        assert!(band::inside(band::ETA_OKUN_US, -0.41));
    }
}
