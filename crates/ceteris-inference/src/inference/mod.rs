//! Simulation-based calibration tools of spec 15.2 (ADR 0113, `specs/inference/SPEC.md`):
//! [`gp`] emulators of the simulator, [`history`] matching with them, [`sobol`] sensitivity
//! indices and [`abc`] ABC-SMC posteriors; the diagnostics of ADR 0053: [`sbc`]
//! simulation-based calibration, [`stacking`] of predictive densities, the [`causal`]
//! validation runner, path [`signature`] summaries, [`predictive`] moments and [`regime`] scans;
//! [`npe`] neural posterior estimation and [`surrogate`] deep-ensemble emulators on the in-tree
//! [`nn`] network (ADR 0427), with the [`mmd`] misspecification check; and the [`loro`]
//! leave-one-region-out runner of spec 15.7. All are offline: they call a
//! simulator closure and never touch the run. Every draw is a Philox stream keyed by (seed,
//! tool, stage, index), every parallel map writes fixed slots, and every result has a
//! [`digest`] that reproduces across runs and thread counts.

pub mod abc;
pub mod causal;
pub mod design;
pub mod digest;
pub mod gp;
pub mod history;
pub mod loro;
pub mod mmd;
pub mod nelder_mead;
pub mod nn;
pub mod npe;
pub mod predictive;
pub mod regime;
pub mod sbc;
pub mod signature;
pub mod simplex;
pub mod sobol;
pub mod stacking;
pub mod surrogate;

/// A box in parameter space, one closed interval per dimension.
#[derive(Clone, Debug, PartialEq)]
pub struct Bounds {
    pub lo: Vec<f64>,
    pub hi: Vec<f64>,
}

impl Bounds {
    pub fn new(lo: Vec<f64>, hi: Vec<f64>) -> Result<Self, String> {
        if lo.len() != hi.len() || lo.is_empty() {
            return Err(format!(
                "bounds of {} and {} dimensions",
                lo.len(),
                hi.len()
            ));
        }
        if let Some(i) = (0..lo.len()).find(|&i| lo[i].is_nan() || hi[i].is_nan() || lo[i] >= hi[i])
        {
            return Err(format!("dimension {i}: [{}, {}] is empty", lo[i], hi[i]));
        }
        Ok(Self { lo, hi })
    }

    pub fn dim(&self) -> usize {
        self.lo.len()
    }

    pub fn contains(&self, x: &[f64]) -> bool {
        x.iter()
            .enumerate()
            .all(|(i, &v)| self.lo[i] <= v && v <= self.hi[i])
    }

    /// Maps a point of the unit cube into the box.
    pub fn from_unit(&self, u: &[f64]) -> Vec<f64> {
        u.iter()
            .enumerate()
            .map(|(i, &v)| self.lo[i] + v * (self.hi[i] - self.lo[i]))
            .collect()
    }

    /// Maps a point of the box into the unit cube.
    pub fn to_unit(&self, x: &[f64]) -> Vec<f64> {
        x.iter()
            .enumerate()
            .map(|(i, &v)| (v - self.lo[i]) / (self.hi[i] - self.lo[i]))
            .collect()
    }
}
