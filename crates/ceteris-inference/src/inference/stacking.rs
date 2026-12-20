//! Bayesian stacking of predictive distributions (Yao, Vehtari, Simpson and Gelman 2018): the
//! simplex weights that maximise the summed log of the weighted predictive densities of held-out
//! targets, each variant's density a Gaussian kernel density over its ensemble members, with Monte
//! Carlo standard errors from the Bayesian bootstrap over targets (Rubin 1981).

use ceteris_core::reduce::fixed_sum;
use rayon::prelude::*;

use super::design::{STACKING, stream};
use super::digest::digest;
use super::nelder_mead;

#[derive(Clone, Debug)]
pub struct Stacking {
    pub weights: Vec<f64>,
    /// Bayesian-bootstrap standard error of each weight.
    pub se: Vec<f64>,
    /// `sum_t ln sum_m w_m p_m(y_t)` at the weights.
    pub score: f64,
}

impl Stacking {
    pub fn digest(&self) -> String {
        digest(&[&self.weights, &self.se, &[self.score]])
    }
}

fn quantile(sorted: &[f64], q: f64) -> f64 {
    let h = q * (sorted.len() - 1) as f64;
    let (i, frac) = (h as usize, h - libm::floor(h));
    if i + 1 < sorted.len() {
        sorted[i] + frac * (sorted[i + 1] - sorted[i])
    } else {
        sorted[i]
    }
}

/// Silverman's rule of thumb, `0.9 min(sd, IQR / 1.34) K^(-1/5)` (Silverman 1986, eq. 3.31).
fn silverman(x: &[f64]) -> f64 {
    let k = x.len() as f64;
    let mean = fixed_sum(x) / k;
    let sq: Vec<f64> = x.iter().map(|v| (v - mean) * (v - mean)).collect();
    let sd = libm::sqrt(fixed_sum(&sq) / (k - 1.0));
    let mut sorted = x.to_vec();
    sorted.sort_by(f64::total_cmp);
    let iqr = quantile(&sorted, 0.75) - quantile(&sorted, 0.25);
    let spread = if iqr > 0.0 { sd.min(iqr / 1.34) } else { sd };
    0.9 * spread * libm::pow(k, -0.2)
}

/// Log density of `targets[t]` under a Gaussian kernel density over `members[t]`, the ensemble's
/// values of that target, with Silverman's bandwidth.
pub fn kde_lpd(members: &[Vec<f64>], targets: &[f64]) -> Result<Vec<f64>, String> {
    if members.len() != targets.len() {
        return Err("need one member set per target".into());
    }
    members
        .iter()
        .zip(targets)
        .map(|(x, &y)| {
            let h = if x.len() >= 2 { silverman(x) } else { 0.0 };
            if h.is_nan() || h <= 0.0 {
                return Err("a target's members need 2 or more distinct values".into());
            }
            let z: Vec<f64> = x
                .iter()
                .map(|v| -0.5 * ((y - v) / h) * ((y - v) / h))
                .collect();
            let top = z.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let e: Vec<f64> = z.iter().map(|v| libm::exp(v - top)).collect();
            let norm = libm::log(x.len() as f64 * h * libm::sqrt(2.0 * core::f64::consts::PI));
            Ok(top + libm::log(fixed_sum(&e)) - norm)
        })
        .collect()
}

fn softmax(alpha: &[f64]) -> Vec<f64> {
    let full: Vec<f64> = alpha.iter().copied().chain([0.0]).collect();
    let top = full.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let e: Vec<f64> = full.iter().map(|a| libm::exp(a - top)).collect();
    let total = fixed_sum(&e);
    e.iter().map(|v| v / total).collect()
}

fn mixture(w: &[f64], p: &[f64]) -> f64 {
    let v: Vec<f64> = w.iter().zip(p).map(|(w, p)| w * p).collect();
    fixed_sum(&v)
}

/// Weights maximising `sum_t a_t ln sum_m w_m p[t][m]`, as the softmax of `M - 1` free parameters
/// (the last fixed at 0) found by Nelder-Mead from the uniform start.
fn optimise(p: &[Vec<f64>], a: &[f64], m: usize) -> Vec<f64> {
    let objective = |alpha: &[f64]| {
        let w = softmax(alpha);
        let v: Vec<f64> = p
            .iter()
            .zip(a)
            .map(|(pt, at)| at * libm::log(mixture(&w, pt)))
            .collect();
        -fixed_sum(&v)
    };
    let (alpha, _) = nelder_mead::minimise(objective, &vec![0.0; m - 1], 1.0, 400 * (m + 1));
    softmax(&alpha)
}

/// Stacking weights for `lpd[m][t]`, the log predictive density of target `t` under variant `m`
/// (from [`kde_lpd`]), with `replicates` Bayesian-bootstrap draws for the standard errors.
pub fn stack(lpd: &[Vec<f64>], replicates: u32, seed: u64) -> Result<Stacking, String> {
    let m = lpd.len();
    let n = lpd.first().map_or(0, Vec::len);
    if m < 2 || n == 0 || lpd.iter().any(|v| v.len() != n) || replicates < 2 {
        return Err(
            "need 2 or more variants scored on the same targets and 2 or more replicates".into(),
        );
    }
    if lpd
        .iter()
        .flatten()
        .any(|v| v.is_nan() || *v == f64::INFINITY)
    {
        return Err("log predictive densities must be finite or minus infinity".into());
    }
    let shift: Vec<f64> = (0..n)
        .map(|t| (0..m).map(|j| lpd[j][t]).fold(f64::NEG_INFINITY, f64::max))
        .collect();
    if shift.contains(&f64::NEG_INFINITY) {
        return Err("a target has zero density under every variant".into());
    }
    let p: Vec<Vec<f64>> = (0..n)
        .map(|t| (0..m).map(|j| libm::exp(lpd[j][t] - shift[t])).collect())
        .collect();
    let weights = optimise(&p, &vec![1.0; n], m);
    let logs: Vec<f64> = (0..n)
        .map(|t| shift[t] + libm::log(mixture(&weights, &p[t])))
        .collect();
    let boot: Vec<Vec<f64>> = (0..replicates)
        .into_par_iter()
        .map(|r| {
            let mut s = stream(seed, STACKING, 0, r);
            let e: Vec<f64> = (0..n).map(|_| -libm::log(1.0 - s.uniform())).collect();
            let total = fixed_sum(&e);
            let a: Vec<f64> = e.iter().map(|x| x * n as f64 / total).collect();
            optimise(&p, &a, m)
        })
        .collect();
    let se = (0..m)
        .map(|j| {
            let col: Vec<f64> = boot.iter().map(|b| b[j]).collect();
            let mean = fixed_sum(&col) / f64::from(replicates);
            let sq: Vec<f64> = col.iter().map(|x| (x - mean) * (x - mean)).collect();
            libm::sqrt(fixed_sum(&sq) / f64::from(replicates - 1))
        })
        .collect();
    Ok(Stacking {
        weights,
        se,
        score: fixed_sum(&logs),
    })
}
