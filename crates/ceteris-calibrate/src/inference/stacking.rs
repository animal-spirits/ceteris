//! Bayesian stacking of predictive distributions (Yao, Vehtari, Simpson and Gelman 2018): the
//! simplex weights that maximise the summed log of the weighted holdout predictive densities,
//! with Monte Carlo standard errors from the Bayesian bootstrap over held-out points (Rubin 1981).

use ceteris_core::reduce::fixed_sum;
use rayon::prelude::*;

use super::design::{STACKING, stream};
use super::digest::digest;

const MAX_ITER: usize = 10_000;
const TOL: f64 = 1e-10;

#[derive(Clone, Debug)]
pub struct Stacking {
    pub weights: Vec<f64>,
    /// Bayesian-bootstrap standard error of each weight.
    pub se: Vec<f64>,
    /// `sum_i ln sum_k w_k p_k(y_i)` at the weights.
    pub score: f64,
}

impl Stacking {
    pub fn digest(&self) -> String {
        digest(&[&self.weights, &self.se, &[self.score]])
    }
}

/// Weights maximising `sum_i a_i ln sum_k w_k p[i][k]` by the EM fixed point
/// `w_k <- sum_i a_i w_k p[i][k] / sum_j w_j p[i][j]`, which stays on the simplex and never
/// lowers the objective (Dempster, Laird and Rubin 1977). `a` sums to 1.
fn em(p: &[Vec<f64>], a: &[f64], k: usize) -> Vec<f64> {
    let mut w = vec![1.0 / k as f64; k];
    for _ in 0..MAX_ITER {
        let mix: Vec<f64> = p.iter().map(|pi| mixture(&w, pi)).collect();
        let next: Vec<f64> = (0..k)
            .map(|j| {
                let r: Vec<f64> = (0..p.len())
                    .map(|i| a[i] * w[j] * p[i][j] / mix[i])
                    .collect();
                fixed_sum(&r)
            })
            .collect();
        let change = next
            .iter()
            .zip(&w)
            .map(|(x, y)| (x - y).abs())
            .fold(0.0, f64::max);
        w = next;
        if change < TOL {
            break;
        }
    }
    w
}

fn mixture(w: &[f64], p: &[f64]) -> f64 {
    let v: Vec<f64> = w.iter().zip(p).map(|(w, p)| w * p).collect();
    fixed_sum(&v)
}

/// Stacking weights for `lpd[k][i]`, the log predictive density of held-out point `i` under
/// model `k`, with `replicates` Bayesian-bootstrap draws for the standard errors.
pub fn stack(lpd: &[Vec<f64>], replicates: u32, seed: u64) -> Result<Stacking, String> {
    let k = lpd.len();
    let n = lpd.first().map_or(0, Vec::len);
    if k < 2 || n == 0 || lpd.iter().any(|m| m.len() != n) || replicates < 2 {
        return Err(
            "need 2 or more models scored on the same points and 2 or more replicates".into(),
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
        .map(|i| (0..k).map(|j| lpd[j][i]).fold(f64::NEG_INFINITY, f64::max))
        .collect();
    if shift.contains(&f64::NEG_INFINITY) {
        return Err("a point has zero density under every model".into());
    }
    let p: Vec<Vec<f64>> = (0..n)
        .map(|i| (0..k).map(|j| libm::exp(lpd[j][i] - shift[i])).collect())
        .collect();
    let even = vec![1.0 / n as f64; n];
    let weights = em(&p, &even, k);
    let logs: Vec<f64> = (0..n)
        .map(|i| shift[i] + libm::log(mixture(&weights, &p[i])))
        .collect();
    let boot: Vec<Vec<f64>> = (0..replicates)
        .into_par_iter()
        .map(|r| {
            let mut s = stream(seed, STACKING, 0, r);
            let e: Vec<f64> = (0..n).map(|_| -libm::log(1.0 - s.uniform())).collect();
            let total = fixed_sum(&e);
            let a: Vec<f64> = e.iter().map(|x| x / total).collect();
            em(&p, &a, k)
        })
        .collect();
    let se = (0..k)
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
