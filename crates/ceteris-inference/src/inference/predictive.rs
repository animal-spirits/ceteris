//! Prior-predictive moments of a simulator's summaries.

use ceteris_core::reduce::fixed_sum;
use ceteris_core::rng::Stream;
use rayon::prelude::*;

use super::Bounds;
use super::design::{PREDICTIVE, stream};

/// Mean and variance of each summary over `n` draws from the uniform prior on `prior`, draw `i`
/// on its own Philox streams (stage 0 for the parameters, 1 for the simulator).
pub fn prior_predictive<S>(
    simulate: S,
    prior: &Bounds,
    n: u32,
    seed: u64,
) -> Result<(Vec<f64>, Vec<f64>), String>
where
    S: Fn(&[f64], &mut Stream) -> Vec<f64> + Sync,
{
    if n < 2 {
        return Err("need 2 or more prior draws".into());
    }
    let sims: Vec<Vec<f64>> = (0..n)
        .into_par_iter()
        .map(|i| {
            let mut s = stream(seed, PREDICTIVE, 0, i);
            let u: Vec<f64> = (0..prior.dim()).map(|_| s.uniform()).collect();
            simulate(&prior.from_unit(&u), &mut stream(seed, PREDICTIVE, 1, i))
        })
        .collect();
    let k = sims[0].len();
    if sims.iter().any(|v| v.len() != k) {
        return Err("simulator returned summaries of differing lengths".into());
    }
    let (mut mean, mut var) = (Vec::with_capacity(k), Vec::with_capacity(k));
    for j in 0..k {
        let col: Vec<f64> = sims.iter().map(|v| v[j]).collect();
        let m = fixed_sum(&col) / f64::from(n);
        let sq: Vec<f64> = col.iter().map(|x| (x - m) * (x - m)).collect();
        mean.push(m);
        var.push(fixed_sum(&sq) / f64::from(n - 1));
    }
    Ok((mean, var))
}
