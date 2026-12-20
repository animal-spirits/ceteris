//! Misspecification check by maximum mean discrepancy (Gretton et al. 2012; Schmitt et al. 2023;
//! the `sbi` package's `calc_misspecification_mmd`): an observation is compared with simulated
//! summaries by the biased MMD under a Gaussian kernel whose bandwidth is the median distance
//! from the observation to the simulations (Garreau et al. 2018). The null distribution is the
//! same statistic with one simulation in the observation's place, over random subsets, so one
//! null serves every observation. The level is fixed at [`LEVEL`] (ADRs 0649 to 0651).

use rayon::prelude::*;

use ceteris_core::reduce::fixed_sum;
use ceteris_core::rng::Stream;

use super::design::{MMD, stream};
use super::digest::digest;

/// The test's level: an observation whose p-value is below it is flagged as outside what the
/// model produces. Fixed before the first run (`specs/inference/SPEC.md`).
pub const LEVEL: f64 = 0.05;

/// Null settings; the defaults are `sbi`'s.
#[derive(Clone, Debug)]
pub struct Config {
    /// Draws of the statistic under the null.
    pub shuffles: usize,
    /// Simulations compared with the observation in each statistic, at most all but one.
    pub samples: usize,
    /// Seed of the subset streams.
    pub seed: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            shuffles: 1000,
            samples: 1000,
            seed: 0,
        }
    }
}

/// The statistic's null distribution over a set of simulated summaries, and the subset an
/// observation is compared with.
#[derive(Clone, Debug)]
pub struct Null {
    reference: Vec<Vec<f64>>,
    mmds: Vec<f64>,
}

/// One observation's result.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Check {
    /// The squared MMD between the observation and the reference subset.
    pub mmd: f64,
    /// `(1 + #{null >= mmd}) / (1 + shuffles)`: the observation counts as one null draw, so the
    /// p-value is never 0.
    pub p_value: f64,
}

impl Check {
    /// Whether the p-value is below [`LEVEL`].
    pub fn misspecified(&self) -> bool {
        self.p_value < LEVEL
    }
}

impl Null {
    /// Draw `j` of the null takes `samples + 1` rows of `rows` without replacement (stage 0,
    /// index `j`) and puts the first in the observation's place; the reference subset is
    /// `samples` rows from stage 1, index 0.
    pub fn new(rows: &[Vec<f64>], cfg: &Config) -> Result<Self, String> {
        let n = rows.len();
        let m = cfg.samples.min(n.saturating_sub(1));
        if 1.0 / (1 + cfg.shuffles) as f64 >= LEVEL || m < 2 {
            return Err(format!(
                "need a p-value below {LEVEL} to be possible and 2 or more samples below the {n} \
                 simulations"
            ));
        }
        let width = rows[0].len();
        if rows
            .iter()
            .any(|r| r.len() != width || r.iter().any(|v| !v.is_finite()))
        {
            return Err(format!("simulations are not {width} finite values each"));
        }
        let mut mmds: Vec<f64> = (0..cfg.shuffles)
            .into_par_iter()
            .map(|j| {
                let idx = subset(n, m + 1, &mut stream(cfg.seed, MMD, 0, j as u32));
                let ys: Vec<&[f64]> = idx[1..].iter().map(|&i| rows[i].as_slice()).collect();
                mmd(&rows[idx[0]], &ys)
            })
            .collect();
        if mmds.iter().any(|v| !v.is_finite()) {
            return Err("an MMD under the null is not finite: the median distance is 0".into());
        }
        mmds.sort_by(f64::total_cmp);
        let reference = subset(n, m, &mut stream(cfg.seed, MMD, 1, 0))
            .iter()
            .map(|&i| rows[i].clone())
            .collect();
        Ok(Self { reference, mmds })
    }

    /// The check of observation `z`, in the units of the rows.
    pub fn test(&self, z: &[f64]) -> Result<Check, String> {
        let width = self.reference[0].len();
        if z.len() != width || z.iter().any(|v| !v.is_finite()) {
            return Err(format!("observation is not {width} finite values"));
        }
        let ys: Vec<&[f64]> = self.reference.iter().map(Vec::as_slice).collect();
        let mmd = mmd(z, &ys);
        if !mmd.is_finite() {
            return Err("the observation's MMD is not finite: the median distance is 0".into());
        }
        let below = self.mmds.partition_point(|v| *v < mmd);
        let n = self.mmds.len();
        Ok(Check {
            mmd,
            p_value: (1 + n - below) as f64 / (1 + n) as f64,
        })
    }

    /// Digest of the reference subset and the null draws.
    pub fn digest(&self) -> String {
        let flat: Vec<f64> = self.reference.iter().flatten().copied().collect();
        digest(&[&flat, &self.mmds])
    }
}

/// The first `k` of a uniform random order of `0..n` (Fisher and Yates, stopped after `k`).
fn subset(n: usize, k: usize, s: &mut Stream) -> Vec<usize> {
    let mut v: Vec<usize> = (0..n).collect();
    for i in 0..k {
        let j = (i + (s.uniform() * (n - i) as f64) as usize).min(n - 1);
        v.swap(i, j);
    }
    v.truncate(k);
    v
}

fn distance(a: &[f64], b: &[f64]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b) * (a - b))
        .sum::<f64>()
        .sqrt()
}

/// The biased squared MMD between the single point `x` and the set `ys`,
/// `k(x, x) + mean k(y, y') - 2 mean k(x, y)`, the diagonal `k(y, y) = 1` included, with
/// `k(a, b) = exp(-|a - b|^2 / (2 h^2))` and `h` the lower median of the distances from `x`
/// to `ys`.
pub fn mmd(x: &[f64], ys: &[&[f64]]) -> f64 {
    let m = ys.len();
    let d_xy: Vec<f64> = ys.iter().map(|y| distance(x, y)).collect();
    let mut sorted = d_xy.clone();
    sorted.sort_by(f64::total_cmp);
    let h = sorted[(m - 1) / 2];
    let k = |d: f64| libm::exp(-d * d / (2.0 * h * h));
    let k_xy: Vec<f64> = d_xy.iter().map(|&d| k(d)).collect();
    let rows: Vec<f64> = (0..m)
        .map(|i| {
            let row: Vec<f64> = ys[i + 1..].iter().map(|y| k(distance(ys[i], y))).collect();
            fixed_sum(&row)
        })
        .collect();
    let mm = (m * m) as f64;
    1.0 + (m as f64 + 2.0 * fixed_sum(&rows)) / mm - 2.0 * fixed_sum(&k_xy) / m as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mmd_matches_the_kernel_sums_by_hand() {
        // x = 0; ys = 1, 2, 4: distances 1, 2, 4, lower median 2, so h = 2.
        let ys: [&[f64]; 3] = [&[1.0], &[2.0], &[4.0]];
        let k = |d: f64| libm::exp(-d * d / 8.0);
        let k_yy = (3.0 + 2.0 * (k(1.0) + k(3.0) + k(2.0))) / 9.0;
        let k_xy = (k(1.0) + k(2.0) + k(4.0)) / 3.0;
        let want = 1.0 + k_yy - 2.0 * k_xy;
        assert!((mmd(&[0.0], &ys) - want).abs() < 1e-15);
    }

    #[test]
    fn subset_draws_distinct_indices() {
        let v = subset(10, 10, &mut stream(1, MMD, 0, 0));
        let mut s = v.clone();
        s.sort_unstable();
        assert_eq!(s, (0..10).collect::<Vec<_>>());
        assert_eq!(subset(10, 3, &mut stream(1, MMD, 0, 0)).len(), 3);
    }

    #[test]
    fn null_refuses_too_few_rows_and_ties() {
        let cfg = Config::default();
        assert!(Null::new(&[vec![0.0], vec![1.0]], &cfg).is_err());
        let same = vec![vec![1.0]; 10];
        assert!(Null::new(&same, &cfg).unwrap_err().contains("median"));
        let rows: Vec<Vec<f64>> = (0..10).map(|i| vec![f64::from(i)]).collect();
        let null = Null::new(&rows, &cfg).unwrap();
        assert!(null.test(&[0.0, 1.0]).is_err());
        assert!(null.test(&[f64::NAN]).is_err());
    }
}
