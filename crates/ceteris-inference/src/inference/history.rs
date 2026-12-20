//! History matching (Craig et al. 1997; Vernon, Goldstein and Bower 2010): a point is ruled
//! out when, for some output, the emulated value is too far from the observation given the
//! emulator, observation and model-discrepancy variances.

use rayon::prelude::*;

use super::Bounds;
use super::design::latin_hypercube;
use super::surrogate::Emulator;

/// Pukelsheim's three-sigma rule: any unimodal density has 95% of its mass within 3 sd.
pub const CUTOFF: f64 = 3.0;

#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub observed: f64,
    /// Variance of the observation error.
    pub var_obs: f64,
    /// Variance of the model discrepancy.
    pub var_md: f64,
}

impl Target {
    /// Distance scale of this summary in ABC, `sqrt(V_obs + V_md)` (Kennedy and O'Hagan 2001).
    pub fn scale(&self) -> f64 {
        libm::sqrt(self.var_obs + self.var_md)
    }
}

/// Largest implausibility over the outputs at `x`; `emulators[k]` emulates `targets[k]`.
pub fn implausibility<E: Emulator>(emulators: &[E], targets: &[Target], x: &[f64]) -> f64 {
    emulators
        .iter()
        .zip(targets)
        .map(|(e, t)| {
            let (m, var) = e.predict(x);
            (t.observed - m).abs() / libm::sqrt(var + t.var_obs + t.var_md)
        })
        .fold(0.0, f64::max)
}

/// One wave: `n` Latin-hypercube candidates in `bounds`, keeping those not ruled out, in
/// design order.
pub fn wave<E: Emulator + Sync>(
    emulators: &[E],
    targets: &[Target],
    bounds: &Bounds,
    n: usize,
    seed: u64,
    stage: u32,
) -> Vec<Vec<f64>> {
    let candidates = latin_hypercube(bounds, n, seed, stage);
    let keep: Vec<bool> = candidates
        .par_iter()
        .map(|x| implausibility(emulators, targets, x) <= CUTOFF)
        .collect();
    candidates
        .into_iter()
        .zip(keep)
        .filter_map(|(x, k)| k.then_some(x))
        .collect()
}
