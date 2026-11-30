//! Simulation-based calibration (Talts et al. 2018). Each trial draws parameters from the prior,
//! simulates data from them and asks the inference procedure for posterior draws; the rank of the
//! true parameter among the draws is uniform on `0..=draws` for every dimension exactly when the
//! procedure returns the prior-averaged true posterior. Trials run in parallel, each on its own
//! Philox streams, so the ranks do not depend on the thread count.

use ceteris_core::rng::Stream;
use rayon::prelude::*;

use super::design::{SBC, stream};
use super::digest::digest;

/// Rank of the true value per trial, one vector per parameter dimension.
#[derive(Clone, Debug, PartialEq)]
pub struct Ranks {
    pub draws: u32,
    pub ranks: Vec<Vec<u32>>,
}

/// Pearson's chi-square test of uniform ranks over equal bins.
#[derive(Clone, Copy, Debug)]
pub struct Uniformity {
    pub statistic: f64,
    pub dof: u32,
    pub p_value: f64,
}

impl Ranks {
    /// Chi-square test for dimension `dim` with `bins` equal bins, which must divide `draws + 1`.
    pub fn uniformity(&self, dim: usize, bins: u32) -> Result<Uniformity, String> {
        let values = self.draws + 1;
        if bins < 2 || !values.is_multiple_of(bins) {
            return Err(format!("{bins} bins do not divide {values} rank values"));
        }
        let mut counts = vec![0u64; bins as usize];
        for &r in &self.ranks[dim] {
            counts[(r / (values / bins)) as usize] += 1;
        }
        let expected = self.ranks[dim].len() as f64 / f64::from(bins);
        let terms: Vec<f64> = counts
            .iter()
            .map(|&c| (c as f64 - expected) * (c as f64 - expected) / expected)
            .collect();
        let statistic = ceteris_core::reduce::fixed_sum(&terms);
        let dof = bins - 1;
        let p_value = statrs::function::gamma::gamma_ur(f64::from(dof) / 2.0, statistic / 2.0);
        Ok(Uniformity {
            statistic,
            dof,
            p_value,
        })
    }

    pub fn digest(&self) -> String {
        let flat: Vec<f64> = self.ranks.iter().flatten().map(|&r| f64::from(r)).collect();
        digest(&[&[f64::from(self.draws)], &flat])
    }
}

/// Ranks over `trials` of: `theta = prior(stream)`, `y = simulate(theta, stream)`,
/// `posterior(y, draws, stream)` returning `draws` parameter vectors. The rank is the number of
/// posterior draws below the true value.
pub fn run<P, S, Q>(
    prior: P,
    simulate: S,
    posterior: Q,
    trials: u32,
    draws: u32,
    seed: u64,
) -> Result<Ranks, String>
where
    P: Fn(&mut Stream) -> Vec<f64> + Sync,
    S: Fn(&[f64], &mut Stream) -> Vec<f64> + Sync,
    Q: Fn(&[f64], u32, &mut Stream) -> Result<Vec<Vec<f64>>, String> + Sync,
{
    if trials == 0 || draws == 0 {
        return Err("need one or more trials and posterior draws".into());
    }
    let per_trial: Vec<Vec<u32>> = (0..trials)
        .into_par_iter()
        .map(|i| {
            let theta = prior(&mut stream(seed, SBC, 0, i));
            let y = simulate(&theta, &mut stream(seed, SBC, 1, i));
            let post = posterior(&y, draws, &mut stream(seed, SBC, 2, i))?;
            if post.len() != draws as usize || post.iter().any(|p| p.len() != theta.len()) {
                return Err(format!(
                    "trial {i}: posterior is not {draws} draws of the prior's shape"
                ));
            }
            Ok((0..theta.len())
                .map(|d| post.iter().filter(|p| p[d] < theta[d]).count() as u32)
                .collect())
        })
        .collect::<Result<_, String>>()?;
    let dims = per_trial[0].len();
    Ok(Ranks {
        draws,
        ranks: (0..dims)
            .map(|d| per_trial.iter().map(|t| t[d]).collect())
            .collect(),
    })
}
