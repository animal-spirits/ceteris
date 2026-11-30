//! Variance-based sensitivity indices (Sobol 1993): first-order indices by the Saltelli et al.
//! (2010) estimator and total indices by Jansen's (1999), from the radial matrices A, B and
//! A_B^i on Philox draws. Outputs are centred on their mean first: the first-order estimator
//! multiplies raw values, so a mean large against the spread (a price index near 1) swamps it
//! (Sobol 2001). Cost: `n (d + 2)` evaluations.

use ceteris_core::reduce::fixed_sum;
use rayon::prelude::*;

use super::Bounds;
use super::design::{SOBOL, stream};
use super::digest::digest;

#[derive(Clone, Debug, PartialEq)]
pub struct Indices {
    pub first: Vec<f64>,
    pub total: Vec<f64>,
    /// Variance of the output over the box.
    pub variance: f64,
}

impl Indices {
    pub fn digest(&self) -> String {
        digest(&[&self.first, &self.total, &[self.variance]])
    }
}

/// Sobol indices of `f` over the uniform distribution on `bounds`, from `n` base samples.
pub fn indices<F: Fn(&[f64]) -> f64 + Sync>(f: F, bounds: &Bounds, n: usize, seed: u64) -> Indices {
    let d = bounds.dim();
    let base = |stage: u32| -> Vec<Vec<f64>> {
        (0..n)
            .map(|i| {
                let mut s = stream(seed, SOBOL, stage, i as u32);
                let u: Vec<f64> = (0..d).map(|_| s.uniform()).collect();
                bounds.from_unit(&u)
            })
            .collect()
    };
    let (a, b) = (base(0), base(1));
    let raw = |xs: &[Vec<f64>]| -> Vec<f64> { xs.par_iter().map(|x| f(x)).collect() };
    let (ra, rb) = (raw(&a), raw(&b));
    let all: Vec<f64> = ra.iter().chain(&rb).copied().collect();
    let mean = fixed_sum(&all) / all.len() as f64;
    let eval = |xs: &[Vec<f64>]| -> Vec<f64> { raw(xs).iter().map(|v| v - mean).collect() };
    let fa: Vec<f64> = ra.iter().map(|v| v - mean).collect();
    let fb: Vec<f64> = rb.iter().map(|v| v - mean).collect();
    let sq: Vec<f64> = fa.iter().chain(&fb).map(|v| v * v).collect();
    let variance = fixed_sum(&sq) / all.len() as f64;
    let (mut first, mut total) = (vec![0.0; d], vec![0.0; d]);
    for j in 0..d {
        let abj: Vec<Vec<f64>> = a
            .iter()
            .zip(&b)
            .map(|(ra, rb)| {
                let mut r = ra.clone();
                r[j] = rb[j];
                r
            })
            .collect();
        let fab = eval(&abj);
        let s: Vec<f64> = (0..n).map(|i| fb[i] * (fab[i] - fa[i])).collect();
        let t: Vec<f64> = (0..n)
            .map(|i| (fa[i] - fab[i]) * (fa[i] - fab[i]))
            .collect();
        first[j] = fixed_sum(&s) / n as f64 / variance;
        total[j] = fixed_sum(&t) / (2.0 * n as f64) / variance;
    }
    Indices {
        first,
        total,
        variance,
    }
}
