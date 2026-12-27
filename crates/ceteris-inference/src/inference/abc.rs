//! ABC-SMC (Toni et al. 2009; Beaumont et al. 2009) with a uniform prior on a box, a Gaussian
//! perturbation kernel of twice the weighted variance per dimension, and each tolerance the
//! `quantile` of the previous generation's accepted distances (Del Moral et al. 2012). Particles
//! are drawn in parallel; each owns its Philox streams, so the result does not depend on the
//! thread count.

use ceteris_core::reduce::fixed_sum;
use ceteris_core::rng::Stream;
use rayon::prelude::*;

use super::Bounds;
use super::design::{ABC, ABC_SIM, stream};
use super::digest::digest;

#[derive(Clone, Debug)]
pub struct Config {
    pub particles: usize,
    /// Generations after the prior draw.
    pub generations: usize,
    pub quantile: f64,
    /// Proposals a particle may make in one generation before the run fails.
    pub max_attempts: u32,
    pub seed: u64,
}

#[derive(Clone, Debug)]
pub struct Posterior {
    pub particles: Vec<Vec<f64>>,
    /// Normalised importance weights.
    pub weights: Vec<f64>,
    /// Tolerance of each generation, the prior draw's first (infinite).
    pub epsilons: Vec<f64>,
    /// Simulator calls over all generations.
    pub simulations: u64,
}

impl Posterior {
    pub fn mean(&self) -> Vec<f64> {
        let d = self.particles[0].len();
        (0..d)
            .map(|j| {
                let v: Vec<f64> = self
                    .particles
                    .iter()
                    .zip(&self.weights)
                    .map(|(p, w)| w * p[j])
                    .collect();
                fixed_sum(&v)
            })
            .collect()
    }

    pub fn variance(&self) -> Vec<f64> {
        let mean = self.mean();
        (0..mean.len())
            .map(|j| {
                let v: Vec<f64> = self
                    .particles
                    .iter()
                    .zip(&self.weights)
                    .map(|(p, w)| w * (p[j] - mean[j]) * (p[j] - mean[j]))
                    .collect();
                fixed_sum(&v)
            })
            .collect()
    }

    /// Effective sample size, `1 / sum w^2`.
    pub fn ess(&self) -> f64 {
        let sq: Vec<f64> = self.weights.iter().map(|w| w * w).collect();
        1.0 / fixed_sum(&sq)
    }

    pub fn digest(&self) -> String {
        let flat: Vec<f64> = self.particles.concat();
        digest(&[&flat, &self.weights, &self.epsilons])
    }
}

fn distance(s: &[f64], observed: &[f64], scale: &[f64]) -> f64 {
    let z: Vec<f64> = (0..s.len())
        .map(|k| {
            let e = (s[k] - observed[k]) / scale[k];
            e * e
        })
        .collect();
    libm::sqrt(fixed_sum(&z))
}

struct Draw {
    theta: Vec<f64>,
    distance: f64,
    simulations: u64,
}

/// Index drawn from normalised `cumulative` weights.
fn pick(cumulative: &[f64], u: f64) -> usize {
    cumulative
        .partition_point(|&c| c <= u)
        .min(cumulative.len() - 1)
}

/// Posterior of the parameters in `prior` given the summary statistics `observed`, where
/// `simulate(theta, stream)` returns the summaries of one run and `scale` divides each summary
/// in the distance.
pub fn run<S>(
    simulate: S,
    prior: &Bounds,
    observed: &[f64],
    scale: &[f64],
    cfg: &Config,
) -> Result<Posterior, String>
where
    S: Fn(&[f64], &mut Stream) -> Vec<f64> + Sync,
{
    let (n, d) = (cfg.particles, prior.dim());
    if n < 2 || observed.len() != scale.len() || !(0.0 < cfg.quantile && cfg.quantile < 1.0) {
        return Err(
            "need 2 or more particles, a scale per summary and a quantile in (0, 1)".into(),
        );
    }
    let mut draws: Vec<Draw> = (0..n)
        .into_par_iter()
        .map(|i| {
            let mut s = stream(cfg.seed, ABC, 0, i as u32);
            let u: Vec<f64> = (0..d).map(|_| s.uniform()).collect();
            let theta = prior.from_unit(&u);
            let mut sim = stream(cfg.seed, ABC_SIM, 0, i as u32);
            let distance = distance(&simulate(&theta, &mut sim), observed, scale);
            Draw {
                theta,
                distance,
                simulations: 1,
            }
        })
        .collect();
    let mut weights = vec![1.0 / n as f64; n];
    let mut epsilons = vec![f64::INFINITY];
    let mut simulations = n as u64;
    for g in 1..=cfg.generations as u32 {
        let mut ds: Vec<f64> = draws.iter().map(|x| x.distance).collect();
        ds.sort_by(f64::total_cmp);
        let eps = ds[((n - 1) as f64 * cfg.quantile) as usize];
        let prev: Vec<&[f64]> = draws.iter().map(|x| x.theta.as_slice()).collect();
        let post = Posterior {
            particles: prev.iter().map(|p| p.to_vec()).collect(),
            weights: weights.clone(),
            epsilons: vec![],
            simulations: 0,
        };
        let sd: Vec<f64> = post
            .variance()
            .iter()
            .map(|v| libm::sqrt(2.0 * v))
            .collect();
        if sd.iter().any(|&s| s.is_nan() || s <= 0.0) {
            return Err(format!("generation {g}: the population has collapsed"));
        }
        let mut cumulative = Vec::with_capacity(n);
        let mut acc = 0.0;
        for w in &weights {
            acc += w;
            cumulative.push(acc);
        }
        let next: Vec<Result<Draw, String>> = (0..n)
            .into_par_iter()
            .map(|i| {
                let mut s = stream(cfg.seed, ABC, g, i as u32);
                let mut sim = stream(cfg.seed, ABC_SIM, g, i as u32);
                let mut calls = 0;
                for _ in 0..cfg.max_attempts {
                    let j = pick(&cumulative, s.uniform() * acc);
                    let theta: Vec<f64> = (0..d).map(|k| prev[j][k] + sd[k] * s.normal()).collect();
                    if !prior.contains(&theta) {
                        continue;
                    }
                    calls += 1;
                    let distance = distance(&simulate(&theta, &mut sim), observed, scale);
                    if distance <= eps {
                        return Ok(Draw {
                            theta,
                            distance,
                            simulations: calls,
                        });
                    }
                }
                Err(format!(
                    "generation {g}, particle {i}: no acceptance at tolerance {eps} in {} proposals",
                    cfg.max_attempts
                ))
            })
            .collect();
        let next: Vec<Draw> = next.into_iter().collect::<Result<_, _>>()?;
        simulations += next.iter().map(|x| x.simulations).sum::<u64>();
        // uniform prior: w_i proportional to 1 / sum_j w_j K(theta_i | theta_j)
        let raw: Vec<f64> = next
            .par_iter()
            .map(|x| {
                let terms: Vec<f64> = prev
                    .iter()
                    .zip(&weights)
                    .map(|(p, w)| {
                        let mut q = 0.0;
                        for k in 0..d {
                            let z = (x.theta[k] - p[k]) / sd[k];
                            q += z * z;
                        }
                        w * libm::exp(-0.5 * q)
                    })
                    .collect();
                1.0 / fixed_sum(&terms)
            })
            .collect();
        let total = fixed_sum(&raw);
        weights = raw.iter().map(|w| w / total).collect();
        draws = next;
        epsilons.push(eps);
    }
    Ok(Posterior {
        particles: draws.into_iter().map(|x| x.theta).collect(),
        weights,
        epsilons,
        simulations,
    })
}
