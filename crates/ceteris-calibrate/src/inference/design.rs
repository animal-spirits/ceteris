//! Random streams and space-filling designs for the inference tools.

use ceteris_core::entity::{EntityId, Kind};
use ceteris_core::rng::{Seed, Stream};
use ceteris_core::schedule::SystemId;

use super::Bounds;

/// Stream namespaces, one per tool, so tools sharing a seed never share draws.
pub const DESIGN: u16 = 0xC1D0;
pub const SOBOL: u16 = 0xC1D1;
pub const ABC: u16 = 0xC1D2;
pub const ABC_SIM: u16 = 0xC1D3;
pub const SBC: u16 = 0xC1D4;
pub const STACKING: u16 = 0xC1D5;
pub const CAUSAL: u16 = 0xC1D6;
/// Prior predictive draws.
pub const PREDICTIVE: u16 = 0xC1D7;
/// Neural posterior estimation: prior draws, simulations, initial weights, epoch
/// orders and discrepancy noise.
pub const NPE: u16 = 0xC1D8;
/// The V5 blinding (`crate::face`).
pub const FACE: u16 = 0xC1D9;
/// The MMD misspecification check: null subsets and the reference subset.
pub const MMD: u16 = 0xC1DA;
/// The neural surrogate (`super::surrogate`): initial weights and each member's epoch orders.
pub const SURROGATE: u16 = 0xC1DB;

/// The stream of draw `index` at `stage` of `tool`.
pub fn stream(seed: u64, tool: u16, stage: u32, index: u32) -> Stream {
    Seed(seed).stream(stage, SystemId(tool), Kind(0), EntityId(index))
}

/// `n` points uniform in `bounds`.
pub fn uniform(bounds: &Bounds, n: usize, seed: u64, stage: u32) -> Vec<Vec<f64>> {
    (0..n)
        .map(|i| {
            let mut s = stream(seed, DESIGN, stage, i as u32);
            let u: Vec<f64> = (0..bounds.dim()).map(|_| s.uniform()).collect();
            bounds.from_unit(&u)
        })
        .collect()
}

/// A Latin hypercube of `n` points in `bounds` (McKay, Beckman and Conover 1979): each
/// dimension's `n` strata hold one point each, the strata permuted independently.
pub fn latin_hypercube(bounds: &Bounds, n: usize, seed: u64, stage: u32) -> Vec<Vec<f64>> {
    let d = bounds.dim();
    let mut u = vec![vec![0.0; d]; n];
    for (j, col) in (0..d).enumerate() {
        let mut s = stream(seed, DESIGN, stage, u32::MAX - col as u32);
        let mut perm: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            let k = (s.next_u64() % (i as u64 + 1)) as usize;
            perm.swap(i, k);
        }
        for (i, row) in u.iter_mut().enumerate() {
            row[j] = (perm[i] as f64 + s.uniform()) / n as f64;
        }
    }
    u.iter().map(|p| bounds.from_unit(p)).collect()
}
