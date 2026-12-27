//! Causal-validation runner (ADR 0053): the estimators used on natural experiments (difference in
//! differences, synthetic control, shift-share) applied to simulated data whose causal effect is
//! known, so a reviewer sees whether each estimator recovers it and, when not, by how much it
//! misses.

use ceteris_core::reduce::fixed_sum;

use rayon::prelude::*;

use super::design::{CAUSAL, stream};
use super::simplex;

const SYNTH_ITER: usize = 20_000;
const BOOTSTRAP: u32 = 200;

/// A balanced panel with block adoption: treated units are treated from period `start` on.
#[derive(Clone, Debug)]
pub struct Panel {
    pub periods: usize,
    /// Outcome of unit `i` in period `t` at `y[i * periods + t]`.
    pub y: Vec<f64>,
    pub treated: Vec<bool>,
    pub start: usize,
}

/// Regions exposed to sector shocks through fixed shares (Bartik 1991).
#[derive(Clone, Debug)]
pub struct ShiftShare {
    /// `shares[i][s]`: region `i`'s share of sector `s`.
    pub shares: Vec<Vec<f64>>,
    pub shocks: Vec<f64>,
    /// Outcome change of each region.
    pub outcome: Vec<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Estimator {
    DifferenceInDifferences,
    SyntheticControl,
    ShiftShare,
}

/// One estimator's estimate against the known effect.
#[derive(Clone, Copy, Debug)]
pub struct Check {
    pub estimator: Estimator,
    pub truth: f64,
    pub estimate: f64,
    pub se: f64,
}

impl Check {
    pub fn gap(&self) -> f64 {
        self.estimate - self.truth
    }

    /// The known effect lies within `z` standard errors of the estimate.
    pub fn recovered(&self, z: f64) -> bool {
        self.gap().abs() <= z * self.se
    }
}

fn mean(v: &[f64]) -> f64 {
    fixed_sum(v) / v.len() as f64
}

fn sample_var(v: &[f64]) -> f64 {
    let m = mean(v);
    let sq: Vec<f64> = v.iter().map(|x| (x - m) * (x - m)).collect();
    fixed_sum(&sq) / (v.len() - 1) as f64
}

impl Panel {
    fn units(&self) -> usize {
        self.treated.len()
    }

    fn row(&self, i: usize) -> &[f64] {
        &self.y[i * self.periods..(i + 1) * self.periods]
    }

    fn check(&self) -> Result<(), String> {
        let treated = self.treated.iter().filter(|t| **t).count();
        if self.y.len() != self.units() * self.periods
            || !(1..self.periods).contains(&self.start)
            || treated < 2
            || self.units() - treated < 3
        {
            return Err(
                "need a balanced panel, pre and post periods, 2 treated and 3 control units".into(),
            );
        }
        Ok(())
    }

    fn group(&self, treated: bool) -> Vec<usize> {
        (0..self.units())
            .filter(|&i| self.treated[i] == treated)
            .collect()
    }

    /// Average effect on the treated in the post periods, given the panel's counterfactual
    /// outcomes (the same run without the treatment, on common random numbers).
    pub fn att(&self, counterfactual: &[f64]) -> f64 {
        let gaps: Vec<f64> = self
            .group(true)
            .into_iter()
            .flat_map(|i| {
                (self.start..self.periods).map(move |t| {
                    let k = i * self.periods + t;
                    self.y[k] - counterfactual[k]
                })
            })
            .collect();
        mean(&gaps)
    }

    /// Two-group difference in differences of pre and post means, which equals the two-way fixed
    /// effects estimate under block adoption; standard error clustered by unit.
    pub fn difference_in_differences(&self) -> Result<(f64, f64), String> {
        self.check()?;
        let change = |i: usize| {
            let r = self.row(i);
            mean(&r[self.start..]) - mean(&r[..self.start])
        };
        let dt: Vec<f64> = self.group(true).into_iter().map(change).collect();
        let dc: Vec<f64> = self.group(false).into_iter().map(change).collect();
        let se = libm::sqrt(sample_var(&dt) / dt.len() as f64 + sample_var(&dc) / dc.len() as f64);
        Ok((mean(&dt) - mean(&dc), se))
    }

    /// Mean post-period gap between the mean of the `treated` rows and the convex combination of
    /// the `donors` rows closest to it over the pre periods. Rows may repeat.
    fn synth_gap(&self, treated: &[usize], donors: &[usize]) -> f64 {
        let target: Vec<f64> = (0..self.periods)
            .map(|t| {
                let v: Vec<f64> = treated.iter().map(|&i| self.row(i)[t]).collect();
                mean(&v)
            })
            .collect();
        let a: Vec<Vec<f64>> = donors
            .iter()
            .map(|&j| self.row(j)[..self.start].to_vec())
            .collect();
        let w = simplex::least_squares(&a, &target[..self.start], SYNTH_ITER);
        let gaps: Vec<f64> = (self.start..self.periods)
            .map(|t| {
                let fit: Vec<f64> = donors
                    .iter()
                    .zip(&w)
                    .map(|(&j, w)| w * self.row(j)[t])
                    .collect();
                target[t] - fixed_sum(&fit)
            })
            .collect();
        mean(&gaps)
    }

    /// Units drawn with replacement until at least one is treated and three are controls.
    fn resample(&self, seed: u64, replicate: u32) -> (Vec<usize>, Vec<usize>) {
        let n = self.units() as u64;
        let mut s = stream(seed, CAUSAL, 0, replicate);
        loop {
            let (treated, control): (Vec<usize>, Vec<usize>) = (0..n)
                .map(|_| (s.next_u64() % n) as usize)
                .partition(|&i| self.treated[i]);
            if !treated.is_empty() && control.len() >= 3 {
                return (treated, control);
            }
        }
    }

    /// Synthetic control (Abadie, Diamond and Hainmueller 2010) for the mean treated series;
    /// standard error the sd of the estimate over `replicates` unit bootstraps (Arkhangelsky,
    /// Athey, Hirshberg, Imbens and Wager 2021, algorithm 2).
    pub fn synthetic_control(&self, replicates: u32, seed: u64) -> Result<(f64, f64), String> {
        self.check()?;
        if replicates < 2 {
            return Err("need 2 or more bootstrap replicates".into());
        }
        let estimate = self.synth_gap(&self.group(true), &self.group(false));
        let boot: Vec<f64> = (0..replicates)
            .into_par_iter()
            .map(|b| {
                let (treated, control) = self.resample(seed, b);
                self.synth_gap(&treated, &control)
            })
            .collect();
        Ok((estimate, libm::sqrt(sample_var(&boot))))
    }
}

impl ShiftShare {
    /// Slope of the outcome on the shift-share exposure `x_i = sum_s shares[i][s] shocks[s]`, with
    /// an intercept; heteroskedasticity-robust (HC1) standard error.
    pub fn estimate(&self) -> Result<(f64, f64), String> {
        let n = self.outcome.len();
        if n < 3
            || self.shares.len() != n
            || self.shares.iter().any(|s| s.len() != self.shocks.len())
        {
            return Err("need 3 or more regions, each with a share of every shocked sector".into());
        }
        let x: Vec<f64> = self
            .shares
            .iter()
            .map(|s| {
                let v: Vec<f64> = s.iter().zip(&self.shocks).map(|(a, g)| a * g).collect();
                fixed_sum(&v)
            })
            .collect();
        let (mx, my) = (mean(&x), mean(&self.outcome));
        let xc: Vec<f64> = x.iter().map(|v| v - mx).collect();
        let sxx = fixed_sum(&xc.iter().map(|v| v * v).collect::<Vec<_>>());
        if sxx <= 0.0 {
            return Err("exposure does not vary across regions".into());
        }
        let sxy: Vec<f64> = xc
            .iter()
            .zip(&self.outcome)
            .map(|(a, y)| a * (y - my))
            .collect();
        let beta = fixed_sum(&sxy) / sxx;
        let meat: Vec<f64> = (0..n)
            .map(|i| {
                let e = self.outcome[i] - my - beta * xc[i];
                xc[i] * xc[i] * e * e
            })
            .collect();
        let se = libm::sqrt(n as f64 / (n - 2) as f64 * fixed_sum(&meat)) / sxx;
        Ok((beta, se))
    }
}

/// Difference in differences and synthetic control on `panel`, each against the known `truth`;
/// `seed` drives the synthetic-control bootstrap.
pub fn validate_panel(panel: &Panel, truth: f64, seed: u64) -> Result<Vec<Check>, String> {
    let (did, did_se) = panel.difference_in_differences()?;
    let (sc, sc_se) = panel.synthetic_control(BOOTSTRAP, seed)?;
    Ok(vec![
        Check {
            estimator: Estimator::DifferenceInDifferences,
            truth,
            estimate: did,
            se: did_se,
        },
        Check {
            estimator: Estimator::SyntheticControl,
            truth,
            estimate: sc,
            se: sc_se,
        },
    ])
}

/// The shift-share slope against the known `truth`.
pub fn validate_shift_share(data: &ShiftShare, truth: f64) -> Result<Check, String> {
    let (estimate, se) = data.estimate()?;
    Ok(Check {
        estimator: Estimator::ShiftShare,
        truth,
        estimate,
        se,
    })
}
