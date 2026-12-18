//! The macro benchmarks of the scorecard (spec 15.4; PREREGISTRATION.md section 4): random walk,
//! AR(1) and a small VAR(1) with Gaussian predictive distributions that carry their parameter
//! uncertainty (ADR 0793), the IMF WEO point as a Gaussian scaled by its past real-time errors
//! (ADR 0794), and their equal-weight mixture (ADR 0795); the VAR's joint forecast is scored by
//! the energy score (ADR 0819) and the variogram score (ADR 0820). Each is fitted to the series a run
//! from the origin may read ([`crate::vintage::Vintages::as_of`]), oldest year first, and
//! forecasts `h` years past the last one. Sums run in time and index order.

use ceteris_core::entity::{EntityId, Kind};
use ceteris_core::rng::Seed;
use ceteris_core::schedule::SystemId;

use crate::predictive::{Mixture, Normal};

/// CRPS of a point forecast: its absolute error (Gneiting and Raftery 2007, section 4.2), the
/// WEO point's own score beside its Gaussian (ADR 0794).
pub fn point_crps(point: f64, y: f64) -> f64 {
    (point - y).abs()
}

/// Why a root mean square cannot be a Gaussian's standard deviation.
enum Spread {
    /// Every value is zero.
    Zero,
    /// The result, or a value, is beyond the finite positive range of f64.
    Unrepresentable,
}

/// `sqrt(factor * sum_i v_i^2 / n)`, in index order. Where the plain sum of squares is finite
/// and well above the subnormal range it is used as is, so ordinary values are unchanged; otherwise, when a square overflows or underflows though the
/// result is representable, every value is first divided by the largest magnitude, which keeps
/// the squares within (0, 1], and the root is multiplied back.
fn scaled_rms(values: &[f64], factor: f64) -> Result<f64, Spread> {
    let n = values.len() as f64;
    let sum_sq: f64 = values.iter().map(|v| v * v).sum();
    if sum_sq.is_finite() && sum_sq >= 1e-290 {
        let sd = (factor * (sum_sq / n)).sqrt();
        if sd.is_finite() {
            return Ok(sd);
        }
    }
    let top = values.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
    if top == 0.0 {
        return Err(Spread::Zero);
    }
    if !top.is_finite() {
        return Err(Spread::Unrepresentable);
    }
    let scaled: f64 = values.iter().map(|v| (v / top) * (v / top)).sum();
    let sd = top * (factor * (scaled / n)).sqrt();
    if sd.is_finite() && sd > 0.0 {
        Ok(sd)
    } else {
        Err(Spread::Unrepresentable)
    }
}

fn check_series(history: &[f64]) -> Result<(), String> {
    match history.iter().position(|v| !v.is_finite()) {
        Some(t) => Err(format!("observation {t} is not finite")),
        None => Ok(()),
    }
}

/// Random walk without drift (ADR 0793): mean the last observation, variance `h sigma^2` with
/// `sigma^2` the mean squared first difference; nothing else is estimated.
pub fn random_walk(history: &[f64], h: usize) -> Result<Normal, String> {
    assert!(h >= 1, "horizon {h}");
    check_series(history)?;
    let n = history.len();
    if n < 2 {
        return Err(format!("a random walk needs two observations, got {n}"));
    }
    let diffs: Vec<f64> = history.windows(2).map(|w| w[1] - w[0]).collect();
    let sd = scaled_rms(&diffs, h as f64).map_err(|e| match e {
        Spread::Zero => "the series never changes, so a random walk has no spread".to_string(),
        Spread::Unrepresentable => {
            "the random walk's spread is beyond the range of f64".to_string()
        }
    })?;
    Ok(Normal::new(history[n - 1], sd))
}

/// AR(1) with intercept by OLS (ADR 0793): the VAR(1) of one variable.
pub fn ar1(history: &[f64], h: usize) -> Result<Normal, String> {
    Ok(Var1::fit(&[history])?.forecast(h).marginal(0))
}

/// The IMF WEO point forecast as a Gaussian (ADR 0794): centred on the point, standard deviation
/// the root mean square of `past_errors`, the WEO's real-time errors for the same country,
/// variable and horizon (forecasts from vintages published by the origin, for years whose first
/// release was published by then; ADRs 0460, 0462). About zero, so the WEO's own bias is kept.
pub fn weo(point: f64, past_errors: &[f64]) -> Result<Normal, String> {
    if past_errors.is_empty() {
        return Err("the WEO Gaussian needs at least one past error".into());
    }
    check_series(past_errors)?;
    if !point.is_finite() {
        return Err(format!("WEO point {point} is not finite"));
    }
    let sd = scaled_rms(past_errors, 1.0).map_err(|e| match e {
        Spread::Zero => "every past WEO error is zero, so the Gaussian has no spread".to_string(),
        Spread::Unrepresentable => {
            "the WEO Gaussian's spread is beyond the range of f64".to_string()
        }
    })?;
    Ok(Normal::new(point, sd))
}

/// The equal-weight combination of the benchmarks' predictive distributions (ADR 0795): the
/// linear pool of random walk, AR(1), the VAR's marginal and WEO. A benchmark missing for a
/// series is left out by the caller, the weight split among the rest, and the report names the
/// components.
pub fn combination(benchmarks: &[Normal]) -> Mixture {
    Mixture::equal(benchmarks)
}

/// A joint Gaussian forecast of several variables.
#[derive(Clone, Debug, PartialEq)]
pub struct JointNormal {
    /// Means, in variable order.
    pub mean: Vec<f64>,
    /// Covariance matrix, rows in variable order; symmetric.
    pub cov: Vec<Vec<f64>>,
}

/// Number of standard normal draws behind [`JointNormal::energy_score`] (ADR 0819).
pub const ENERGY_DRAWS: usize = 1 << 14;

/// Seed of those draws: the same draws for every forecast, so differences between forecasts
/// carry no Monte Carlo noise of their own (common random numbers, ADR 0819).
const ENERGY_SEED: u64 = 20_261_218;

/// Below this `mean^2 / (2 sd^2)`, [`abs_moment`] sums Kummer's series; above it, the chance of
/// a sign change is below `e^-700` and the moment is its expansion in `sd / mean`.
const KUMMER_LIMIT: f64 = 700.0;

impl JointNormal {
    /// The Gaussian of variable `i` alone.
    pub fn marginal(&self, i: usize) -> Normal {
        Normal::new(self.mean[i], self.cov[i][i].sqrt())
    }

    /// Energy score (exponent 1, Euclidean norm) of the forecast at `y` (ADR 0819):
    /// `E||X - y|| - E||X - X'|| / 2` for `X, X'` independent draws of the forecast. Neither
    /// term has a closed form for more than one variable, so both are means over
    /// [`ENERGY_DRAWS`] fixed draws `z_k` of a standard normal: `X = mean + L z` with `L` the
    /// Cholesky factor of the covariance, and `X - X' = sqrt(2) L z`. Each term is unbiased, so
    /// the score estimates the forecast's own, as the fair [`crate::metrics::energy_score`] of
    /// the model's members does; at one variable it is the CRPS within Monte Carlo error. An
    /// error where the covariance is not positive definite.
    pub fn energy_score(&self, y: &[f64]) -> Result<f64, String> {
        let d = self.mean.len();
        assert_eq!(y.len(), d, "the outcome has the forecast's {d} variables");
        let l = cholesky(&self.cov).ok_or("the forecast covariance is not positive definite")?;
        let mut draws = Seed(ENERGY_SEED).stream(0, SystemId(0), Kind(0), EntityId(0));
        let (mut to_y, mut spread) = (0.0, 0.0);
        let mut z = vec![0.0; d];
        let mut lz = vec![0.0; d];
        for _ in 0..ENERGY_DRAWS {
            for zi in z.iter_mut() {
                *zi = draws.normal();
            }
            for (i, v) in lz.iter_mut().enumerate() {
                *v = dot(&l[i][..=i], &z[..=i]);
            }
            to_y += (0..d)
                .map(|i| {
                    let e = self.mean[i] + lz[i] - y[i];
                    e * e
                })
                .sum::<f64>()
                .sqrt();
            spread += dot(&lz, &lz).sqrt();
        }
        let m = ENERGY_DRAWS as f64;
        Ok(to_y / m - core::f64::consts::FRAC_1_SQRT_2 * spread / m)
    }

    /// Variogram score of order `p` of the forecast at `y` (ADR 0820):
    /// `sum_ij w_ij (|y_i - y_j|^p - E|X_i - X_j|^p)^2` over every ordered pair, the expectation
    /// in closed form, since `X_i - X_j` is Gaussian ([`abs_moment`]). The same score as
    /// [`crate::metrics::variogram_score`], with the forecast's expectation in place of the
    /// members' mean.
    pub fn variogram_score(&self, y: &[f64], p: f64, weight: impl Fn(usize, usize) -> f64) -> f64 {
        let d = self.mean.len();
        assert_eq!(y.len(), d, "the outcome has the forecast's {d} variables");
        assert!(p > 0.0, "variogram order {p}");
        let mut score = 0.0;
        for i in 0..d {
            for j in 0..d {
                if i == j {
                    continue;
                }
                let var = self.cov[i][i] + self.cov[j][j] - 2.0 * self.cov[i][j];
                let forecast = abs_moment(self.mean[i] - self.mean[j], var.max(0.0).sqrt(), p);
                let gap = libm::pow((y[i] - y[j]).abs(), p) - forecast;
                score += weight(i, j) * gap * gap;
            }
        }
        score
    }
}

/// `E|D|^p` for `D ~ N(mean, sd^2)`, `p > 0` (Winkelbauer 2012, eq. 18):
/// `sd^p 2^(p/2) Gamma((p + 1) / 2) / sqrt(pi) M(-p/2, 1/2, -x)`, `x = mean^2 / (2 sd^2)`, with
/// Kummer's transformation `M(-p/2, 1/2, -x) = e^-x M((1 + p)/2, 1/2, x)`, a series of positive
/// terms. Above [`KUMMER_LIMIT`], `|mean|^p sum_k C(p, 2k) (2k - 1)!! (sd / mean)^(2k)`, the
/// moments of `mean + sd Z` with the sign change neglected. `|mean|^p` where `sd` is 0.
pub fn abs_moment(mean: f64, sd: f64, p: f64) -> f64 {
    assert!(p > 0.0 && sd >= 0.0, "order {p}, sd {sd}");
    if sd == 0.0 {
        return libm::pow(mean.abs(), p);
    }
    let r = mean / sd;
    let x = 0.5 * r * r;
    if x > KUMMER_LIMIT {
        let q = 1.0 / (r * r);
        // term k: C(p, 2k) (2k - 1)!! q^k
        let (mut term, mut sum) = (1.0, 1.0);
        for k in 1..=8 {
            let k2 = 2.0 * k as f64;
            term *= (p - k2 + 2.0) * (p - k2 + 1.0) / (k2 * (k2 - 1.0)) * (k2 - 1.0) * q;
            sum += term;
        }
        return libm::pow(mean.abs(), p) * sum;
    }
    let (a, b) = (0.5 * (1.0 + p), 0.5);
    let (mut term, mut sum) = (libm::exp(-x), libm::exp(-x));
    let mut n = 0.0;
    while n < x || term > 1e-17 * sum {
        term *= (a + n) / (b + n) * x / (n + 1.0);
        sum += term;
        n += 1.0;
    }
    libm::pow(sd, p) * libm::pow(2.0, 0.5 * p) * statrs::function::gamma::gamma(a)
        / core::f64::consts::PI.sqrt()
        * sum
}

/// A VAR(1) with intercepts, `z_t = c + A z_{t-1} + e_t`, fitted by OLS equation by equation
/// (ADR 0793). Its forecasts are Gaussian, with the innovation covariance and the delta-method
/// estimation term conditional on the last observation (Luetkepohl 2005, section 3.5).
#[derive(Clone, Debug, PartialEq)]
pub struct Var1 {
    /// Coefficients by equation: `b[i] = [c_i, a_i1, ..., a_id]`.
    b: Vec<Vec<f64>>,
    /// Residual covariance, cross-products over `T - k`.
    sigma: Vec<Vec<f64>>,
    /// `(X'X)^-1` of the common regressors `[1, z_{t-1}]`.
    xtx_inv: Vec<Vec<f64>>,
    /// The last observation, where forecasts start.
    last: Vec<f64>,
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(u, v)| u * v).sum()
}

/// The symmetric `d` by `d` matrix whose lower triangle is `f(i, j)`, `j <= i`, mirrored, so it
/// is symmetric to the bit.
fn symmetric(d: usize, f: impl Fn(usize, usize) -> f64) -> Vec<Vec<f64>> {
    let low: Vec<Vec<f64>> = (0..d).map(|i| (0..=i).map(|j| f(i, j)).collect()).collect();
    (0..d)
        .map(|i| {
            (0..d)
                .map(|j| if j <= i { low[i][j] } else { low[j][i] })
                .collect()
        })
        .collect()
}

/// Rows of the lower Cholesky factor `L`, `A = L L'`, each of length `k`; `None` when a pivot
/// is not positive relative to its diagonal.
fn cholesky(a: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let k = a.len();
    let mut l: Vec<Vec<f64>> = Vec::with_capacity(k);
    for (i, ai) in a.iter().enumerate() {
        let mut row = vec![0.0; k];
        for j in 0..i {
            row[j] = (ai[j] - dot(&row[..j], &l[j][..j])) / l[j][j];
        }
        let pivot = ai[i] - dot(&row[..i], &row[..i]);
        if pivot.is_nan() || pivot <= 1e-12 * ai[i].abs() {
            return None;
        }
        row[i] = pivot.sqrt();
        l.push(row);
    }
    Some(l)
}

/// Inverse of a symmetric positive definite matrix by Cholesky; `None` when a pivot is not
/// positive relative to its diagonal (collinear regressors).
fn spd_inverse(a: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let k = a.len();
    let l = cholesky(a)?;
    // rows of L^-1 by forward substitution, then A^-1 = L^-T L^-1
    let mut linv: Vec<Vec<f64>> = Vec::with_capacity(k);
    for (i, li) in l.iter().enumerate() {
        let row: Vec<f64> = (0..k)
            .map(|c| {
                if c > i {
                    return 0.0;
                }
                let unit = if c == i { 1.0 } else { 0.0 };
                let acc: f64 = (c..i).map(|p| li[p] * linv[p][c]).sum();
                (unit - acc) / li[i]
            })
            .collect();
        linv.push(row);
    }
    Some(symmetric(k, |i, j| {
        (i..k).map(|p| linv[p][i] * linv[p][j]).sum()
    }))
}

impl Var1 {
    /// Fits the VAR(1) to `series`, one slice per variable over the same years, oldest first.
    /// Errors when the lengths differ, a value is not finite, the residual degrees of freedom
    /// `T - k` (`T` = years - 1, `k` = variables + 1) are below one, the regressors are
    /// collinear, or a residual variance is zero.
    pub fn fit(series: &[&[f64]]) -> Result<Self, String> {
        let d = series.len();
        if d == 0 {
            return Err("a VAR needs at least one variable".into());
        }
        let n = series[0].len();
        if series.iter().any(|s| s.len() != n) {
            return Err("every variable of a VAR covers the same years".into());
        }
        for (i, s) in series.iter().enumerate() {
            check_series(s).map_err(|e| format!("variable {i}: {e}"))?;
        }
        let k = d + 1;
        let t_rows = n.saturating_sub(1);
        if t_rows < k + 1 {
            return Err(format!(
                "a VAR(1) of {d} variables needs at least {} years, got {n}",
                k + 2
            ));
        }
        let x = |t: usize, r: usize| if r == 0 { 1.0 } else { series[r - 1][t - 1] };
        let mut xtx = vec![vec![0.0; k]; k];
        let mut xty = vec![vec![0.0; d]; k];
        for t in 1..n {
            let xt: Vec<f64> = (0..k).map(|r| x(t, r)).collect();
            for (r, (xtx_r, xty_r)) in xtx.iter_mut().zip(xty.iter_mut()).enumerate() {
                for (cell, xs) in xtx_r.iter_mut().zip(&xt) {
                    *cell += xt[r] * xs;
                }
                for (cell, si) in xty_r.iter_mut().zip(series) {
                    *cell += xt[r] * si[t];
                }
            }
        }
        let xtx_inv = spd_inverse(&xtx).ok_or("the regressors are collinear")?;
        let b: Vec<Vec<f64>> = (0..d)
            .map(|i| {
                (0..k)
                    .map(|r| (0..k).map(|s| xtx_inv[r][s] * xty[s][i]).sum())
                    .collect()
            })
            .collect();
        // residuals by year, each a vector over variables
        let resid: Vec<Vec<f64>> = (1..n)
            .map(|t| {
                (0..d)
                    .map(|i| series[i][t] - (0..k).map(|r| b[i][r] * x(t, r)).sum::<f64>())
                    .collect()
            })
            .collect();
        let df = (t_rows - k) as f64;
        let sigma = symmetric(d, |i, j| {
            resid.iter().map(|e| e[i] * e[j]).sum::<f64>() / df
        });
        // zero up to rounding: below 1e-20 of the mean square of what the equation explains
        let exact = |i: usize| {
            let scale = series[i][1..].iter().map(|v| v * v).sum::<f64>() / t_rows as f64;
            sigma[i][i] <= 1e-20 * scale
        };
        if let Some(i) = (0..d).find(|&i| exact(i)) {
            return Err(format!(
                "variable {i} is fitted exactly, so its residual variance is zero"
            ));
        }
        let last = series.iter().map(|s| s[n - 1]).collect();
        Ok(Self {
            b,
            sigma,
            xtx_inv,
            last,
        })
    }

    /// Intercepts `c`, in variable order.
    pub fn intercept(&self) -> Vec<f64> {
        self.b.iter().map(|bi| bi[0]).collect()
    }

    /// Coefficient matrix `A`, rows by equation.
    pub fn coefficients(&self) -> Vec<Vec<f64>> {
        self.b.iter().map(|bi| bi[1..].to_vec()).collect()
    }

    /// Residual covariance `Sigma`, cross-products over `T - k`.
    pub fn residual_covariance(&self) -> &[Vec<f64>] {
        &self.sigma
    }

    /// The Gaussian forecast `h` >= 1 years past the last observation: mean
    /// `sum_{j<h} A^j c + A^h z_T`; covariance `sum_{j<h} A^j Sigma A^j'` plus `G V G'`, `G` the
    /// derivative of the mean with respect to the coefficients at the estimates and
    /// `V = Sigma (x) (X'X)^-1`. At `h` = 1 the variance is `s^2 (1 + x' (X'X)^-1 x)`.
    pub fn forecast(&self, h: usize) -> JointNormal {
        assert!(h >= 1, "horizon {h}");
        let d = self.last.len();
        let k = d + 1;
        let a = |i: usize, l: usize| self.b[i][l + 1];
        let mut z = self.last.clone();
        // dz/dtheta, theta = (b_0, ..., b_{d-1}) stacked, d rows of d k
        let mut g = vec![vec![0.0; d * k]; d];
        let mut p = vec![vec![0.0; d]; d];
        for _ in 0..h {
            let mut g_next = vec![vec![0.0; d * k]; d];
            for (i, row) in g_next.iter_mut().enumerate() {
                for (q, cell) in row.iter_mut().enumerate() {
                    *cell = (0..d).map(|l| a(i, l) * g[l][q]).sum();
                }
                row[i * k] += 1.0;
                for l in 0..d {
                    row[i * k + 1 + l] += z[l];
                }
            }
            let z_next: Vec<f64> = (0..d)
                .map(|i| self.b[i][0] + (0..d).map(|l| a(i, l) * z[l]).sum::<f64>())
                .collect();
            // P <- A P A' + Sigma
            let ap: Vec<Vec<f64>> = (0..d)
                .map(|i| {
                    (0..d)
                        .map(|j| (0..d).map(|l| a(i, l) * p[l][j]).sum())
                        .collect()
                })
                .collect();
            let p_next = symmetric(d, |i, j| {
                (0..d).map(|l| ap[i][l] * a(j, l)).sum::<f64>() + self.sigma[i][j]
            });
            g = g_next;
            z = z_next;
            p = p_next;
        }
        // G V G', V[(e, r), (f, s)] = Sigma[e][f] (X'X)^-1[r][s]
        let cov = symmetric(d, |u, v| {
            let mut q = 0.0;
            for e in 0..d {
                for f in 0..d {
                    let mut inner = 0.0;
                    for r in 0..k {
                        inner += g[u][e * k + r]
                            * (0..k)
                                .map(|s| self.xtx_inv[r][s] * g[v][f * k + s])
                                .sum::<f64>();
                    }
                    q += self.sigma[e][f] * inner;
                }
            }
            p[u][v] + q
        });
        JointNormal { mean: z, cov }
    }
}
