//! Data-state steady-state calibration (ADR 0089; `specs/econ/SPEC.md`, Calibration): the 2000
//! values are held fixed and prices are solved first, so the data state is the steady state.
//!
//! Stage 1, values. Output value V = VA / (1 - sum_k a_kg) per traded enterprise, VA the pack's.
//! Destinations spend on traded goods E_dg = households' PIGL spending at q_d of their income
//! (their province's wages s_L VA by effective labour share; their country's profits (1 - s_L) VA
//! and tariff rebate by population, national ownership) plus sum a_kg V of the province's
//! enterprises; country profits carry the spoilage of competitively stored goods, V delta s / (1 +
//! delta s) at their origins (ADR 0091). Households also receive their country's transfer D_c =
//! s_c Y (ADR 0100; Y world income) in proportion to income and spend income + D_c. V and VA stay
//! at the data (ADR 0100 removes ADR 0089's rescale r_g): world spending net of tariffs meets
//! world sales value V / (1 + delta s) of every good through stage 4's targets, each country's
//! traded final demand rescaled biproportionally ([`crate::balance`], ADR 0318) with its traded
//! total kept. Rebates depend on sourcing, local output on income and income on local output, so
//! passes of stages 1, 2 and 4 repeat until rebates, buyer prices and the PIGL weights settle
//! ([`PASS_TOL`]).
//!
//! Stage 2, origin prices. Per traded good, the balanced scaling
//! w_o sum_d K_od / (1 + t_od) E_d / Phi_d = r_g V_o / (1 + delta_g s_g), Phi_d = sum_o K_od w_o
//! (r_g received over sales within the scaling, 1 at the fixed point), on the two-level
//! kernel ([`sinkhorn`]), unique up to scale (Sinkhorn 1967). Then p_o = w_o^(-1/theta), one
//! scale per good, set so that the good's part of the world price index (base consumption
//! weights at the calibrated incomes) is 1; local goods take their country's price level p_c
//! (ADR 0098), so the normalization runs over traded goods only. q_d, the
//! arrival slots and the lead L_d follow from sourcing (`Model::sourcing`).
//!
//! Stage 3, technology. coef_kg = a_kg p_o / q_ik (the 2000 cost shares at the solved prices),
//! a_VA = 1 - sum_k a_kg, so p_VA = p_o, A = 1 / p_VA and Y = V / p_o, p_o = p_c for local
//! goods. Local output value solves the Leontief system of each province against its local
//! demand (households at p_c and every enterprise's a_kg V), and its VA, a_VA V, is an output of
//! calibration. w0 = sum_g s_L VA0 /
//! ((1 - u*) L^s) and L0 = s_L VA0 / w0.
//!
//! Stage 4, demand. Per country, PIGL weights inverted jointly over its pops, each at its own
//! province's buyer prices q and its income per person, weighted by its income, so that their
//! aggregate shares are the country's final demand shares as balanced in stage 1
//! (`demand::invert_pops`, ADR 0094);
//! every pop spends at the country's within-pop dispersion (`Inputs::within_sigma`), and
//! households then spend by PIGL at their own province's q and income, which is the E of stage 1.
//!
//! Stage 5, the state at the start of a tick (Rust `systems`): input stocks (1 + COVER) months
//! of use; the pipeline holds, j ticks ahead, one month of shipments of every arrival slot j or
//! later; merchant stocks coverage times sales (S* = coverage D; D = Q, or Q / (1 + delta s) for
//! the competitively stored goods, ADR 0091); pops hold one month
//! of income less the wages of the tick, plus their transfer (dividends, rebates and D_c); pi^e = 0.
//!
//! Sums run in a fixed order (sequential per index, pairwise row sums), so the steady state is
//! reproducible to the last bit.

use std::f64::consts::LN_10;
use std::fmt;
use std::time::Instant;

use ceteris_reference::demand::{self, N_CATEGORIES, Weights};
use ceteris_reference::io::{Inputs, Mat, fixed_household_share};
use ceteris_reference::linalg::lstsq;
use ceteris_reference::model::{self, Factors, Model, Sourcing, max_abs};
use ceteris_trade::{ReStorage, TradeParams};
use rayon::prelude::*;

use crate::newton::{self, NEWTON_AFTER};
use crate::{balance, block, elasticity};

mod data_state;
mod driver;
mod passes;
mod reference;
mod scaling;
#[cfg(test)]
mod tests;

use ceteris_numerics::Anderson;
pub use data_state::{DataState, data_state_spending, data_state_spending_from};
pub use driver::{calibrate, calibrate_from, calibrate_with};
use passes::{Setup, State, block_unit, relative, worst_cell};
pub use passes::{arrivals, local_output};
pub use reference::{in_flight, reference_inputs, reference_point, sci};
pub use scaling::{
    Stop, sinkhorn, sinkhorn_limited, sinkhorn_plateau, sinkhorn_to, sinkhorn_traced,
    sinkhorn_with, summation_depth, summation_depths,
};
use scaling::{bincount, divide_where, inner_tol, np_max, np_min, py_max};

/// P149, the order rule's cover (`systems::COVER`): stage 5's stocks and the block gain's
/// order-up-to position hold the months of use the run's order rule holds.
pub const COVER: f64 = ceteris_econ::systems::COVER;
/// `pipeline::SLOTS`: arrival slots 1 to 4 enter the pipeline, slot 0 is home.
pub const SLOTS: usize = 4;
/// Largest |ln(received / target)| over origins that ends the scaling.
pub const SINKHORN_TOL: f64 = 1e-13;
/// The cap on sweeps of one scaling: an iteration cap, not a tolerance. 100,000 since the B1
/// thetas, for a slow mode of coal and other mining (theta 16.91). On the current full pack it
/// is Brazil's 48 origins of that good, a near-closed block that keeps 0.999 of its Sinkhorn
/// coupling: the plain sweep contracts it by 0.99908 a sweep (the second eigenvalue of the map's
/// Jacobian, `sinkhorn_is_unique_up_to_scale`). The cap was set when an earlier pack's mode
/// (province 3906, 0.99995 a sweep) needed 34,614 sweeps in pass 7. 1,000,000 since d_0 at the
/// smallest linked distance (#684): at the refit's theta_2 band top (20.9, eps 1.44) the spending
/// solve needs about 214,000 joint sweeps (1,992 s) where the plain d_0 needed 385; the strict
/// residual rule and [`SINKHORN_TOL`] are unchanged, so only a slow solve pays for the cap.
pub const MAX_SWEEPS: usize = 1_000_000;
/// A fit's evaluation (`border::spending_at` and what reads it) takes a scaling whose residual
/// has stopped falling above [`SINKHORN_TOL`] if it is within this: a share to 1e-9 needs no
/// more, and good 2's Brazil block plateaus at about 4e-13 (RFC 0355). The calibration proper
/// keeps the strict rule.
pub const PLATEAU_TOL: f64 = 1e-11;
/// The window, in sweeps, over which a residual must at least halve to not be a plateau: the
/// plain sweep contracts good 2's slowest mode by 0.99908 a sweep (a factor 0.01 a window), a
/// plateau of rounding noise does not move.
pub const PLATEAU_SWEEPS: usize = 5_000;
/// The fraction of the previous window's smallest residual a window must fall under to not be
/// a plateau.
pub const PLATEAU_FALL: f64 = 0.5;
/// The scaling stops at this fraction of the last pass's change, within [`SINKHORN_TOL`] and
/// [`INNER_TOL_MAX`].
pub const INNER_PER_OUTER: f64 = 1e-2;
/// The loosest stop tolerance of the scaling.
pub const INNER_TOL_MAX: f64 = 1e-6;

/// Columns kept in an Anderson history.
pub const ANDERSON_MEMORY: usize = 8;
/// Sweeps without a new smallest residual before the mixing restarts.
pub const ANDERSON_STALL: usize = 20;
/// Largest relative change of rebates, r, buyer prices and PIGL weights that ends the passes
/// (P159): 1e-13, so the returned state is a fixed point to the 1e-12 its checks claim (r
/// against the scaling at its own spending, `sinkhorn_is_unique_up_to_scale`; stage 5's
/// Q = D, whose gap is about 3.8 times the last pass change plus about 3e-13 of rounding, so
/// the tolerance must be at most 1.8e-13); a solver tolerance, not a model parameter.
pub const PASS_TOL: f64 = 1e-13;
/// Passes before the calibration gives up, an iteration cap: the B8d pack settled at pass 71;
/// the rebuilt C6 pack was still contracting at pass 100 (change 3.3e-7, about 0.85 per pass);
/// the d5e2 pack settled at pass 300 and the #684 refit at pass 337 (#705).
pub const MAX_PASSES: usize = 3_000;
/// Largest relative change of any local output that ends the income fixed point.
pub const LOCAL_TOL: f64 = 1e-14;
/// Iterations before the income fixed point gives up, an iteration cap.
pub const MAX_LOCAL: usize = 1_000;
/// The `calibration_format` of the tables (`ceteris_econ_io::calibration::FORMAT`).
/// 9: the block limit gains (ADR 0267), and origins of competitively stored goods sell
/// Q / (1 + delta s) and hold coverage times sales, with the storage response in E_cell and the
/// block map (ADR 0091). Each branch numbered its own tables 8 before the merge. 10: the
/// metadata's `border_nu` is one value per good (ADR 0276). The tables' reader's constant, so
/// writer and reader cannot drift apart.
pub const FORMAT: &str = ceteris_econ_io::calibration::FORMAT;

/// How the scaling's sweeps are mixed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Accel {
    /// One Anderson history over every good's weights.
    #[default]
    Joint,
    /// One history, least squares and restart rule per good: the goods' scalings do not couple,
    /// and a joint history of [`ANDERSON_MEMORY`] columns spans too few of the slow modes of many
    /// near-closed goods.
    PerGood,
}

/// Iteration caps of the passes, the scaling and the income fixed point.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Passes before the calibration gives up.
    pub max_passes: usize,
    /// Sweeps before the scaling gives up.
    pub max_sweeps: usize,
    /// Iterations before the income fixed point gives up.
    pub max_local: usize,
    /// How the scaling's sweeps are mixed.
    pub accel: Accel,
    /// Restart the outer Anderson history when a pass's change exceeds this multiple of the
    /// smallest change so far: the mixing has overshot and its secants are stale (a cycle at
    /// class 3 with epsilon on). `None` never restarts.
    pub outer_restart: Option<f64>,
    /// Run the scaling's Newton phase after [`crate::newton::NEWTON_AFTER`] sweeps (RFC 0361,
    /// ADR 0388). Off runs the sweep alone, which is the oracle of the phase.
    pub newton: bool,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_passes: MAX_PASSES,
            max_sweeps: MAX_SWEEPS,
            max_local: MAX_LOCAL,
            accel: Accel::default(),
            outer_restart: None,
            newton: true,
        }
    }
}

/// Why a calibration stopped without a settled state.
#[derive(Clone, Debug, PartialEq)]
pub enum CalibrationError {
    /// The passes ran out with the fixed point still moving: how many ran and the last change.
    NotSettled {
        /// Passes run.
        passes: usize,
        /// The last pass's change.
        change: f64,
    },
    /// The target's share is above the model's at the largest friction: too little cost, which a
    /// higher epsilon can fix.
    TooLittleCost(String),
    /// The target is above the model's share at zero friction: no epsilon can fix it.
    Infeasible(String),
    /// Any other failure, with its message.
    Failed(String),
    /// Sinkhorn found no balanced scaling at these inputs: the residual is flat, not falling.
    Unbalanced(String),
    /// A root search reached its round cap with its bracket still wider than its tolerance
    /// (#1452): its last point is not a root.
    Unconverged(String),
    /// The settled class fit returns a class's distance coefficient away from the data's it was
    /// fitted to (#1256).
    ClassMismatch(Box<ClassMismatch>),
}

/// The settled class fit returns class `class`'s distance coefficient `model`, read at the
/// border fit's nu, away from the data's `data` it was fitted to at its root's nu (#1256): the
/// two nu per friction group of `groups`, the class's `scale`, and `band`, the coefficient less
/// the data's at the returned nu with the scale at the top and the bottom of the band the
/// solvers resolve.
#[derive(Clone, Debug, PartialEq)]
pub struct ClassMismatch {
    pub epsilon: f64,
    pub class: usize,
    pub scale: f64,
    pub model: f64,
    pub data: f64,
    pub band: (f64, f64),
    pub groups: Vec<usize>,
    pub border_nu: Vec<f64>,
    pub root_nu: Vec<f64>,
}

impl fmt::Display for CalibrationError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            CalibrationError::NotSettled { passes, change } => write!(
                f,
                "passes did not settle in {passes}, last change {}",
                sci(*change)
            ),
            CalibrationError::ClassMismatch(m) => write!(
                f,
                "epsilon {}: class {}'s returned distance coefficient {} misses the data's {} it was fitted to by {} at s_c {}: read at the border fit's nu {:?}, fitted at nu {:?} (groups {:?}); over the s_c the solvers resolve the miss runs {} to {}, not through 0",
                m.epsilon,
                m.class,
                m.model,
                m.data,
                m.model - m.data,
                m.scale,
                m.border_nu,
                m.root_nu,
                m.groups,
                m.band.0,
                m.band.1
            ),
            CalibrationError::TooLittleCost(s)
            | CalibrationError::Infeasible(s)
            | CalibrationError::Unbalanced(s)
            | CalibrationError::Unconverged(s)
            | CalibrationError::Failed(s) => f.write_str(s),
        }
    }
}

impl std::error::Error for CalibrationError {}

impl From<String> for CalibrationError {
    fn from(s: String) -> Self {
        CalibrationError::Failed(s)
    }
}

impl From<&str> for CalibrationError {
    fn from(s: &str) -> Self {
        CalibrationError::Failed(s.into())
    }
}

/// The scaling of stage 2.
#[derive(Clone, Debug)]
pub struct Scaling {
    /// (P, G) ln w of active traded origins, 0 elsewhere.
    pub log_weight: Mat,
    /// (G,) rescale of each traded good's output value, 1 for local goods.
    pub r: Vec<f64>,
    pub sweeps: usize,
    /// max |ln(received / (r V))|.
    pub residual: f64,
    pub newton: NewtonStats,
}

/// What the Newton phase of one scaling did (RFC 0361, D4).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewtonStats {
    pub outcome: NewtonOutcome,
    /// Goods that entered the phase.
    pub goods: usize,
    /// Newton steps summed over goods, and the most any one good took.
    pub steps: usize,
    pub max_steps: usize,
    /// Operator products (one good-sweep each) summed over goods.
    pub products: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum NewtonOutcome {
    /// Switched off, or the sweep stopped within [`crate::newton::NEWTON_AFTER`] sweeps.
    #[default]
    NotRun,
    /// The returned scaling is Newton's.
    Solved,
    /// The first failure (lowest good); the sweep resumed and the result is the sweep's.
    Failed(String),
}

/// One pass of the fixed point.
#[derive(Clone, Debug, PartialEq)]
pub struct Pass {
    pub pass: usize,
    pub change: f64,
    pub sweeps: usize,
    pub sinkhorn_residual: f64,
    /// (G,) beta_g of this pass's final demand balance ([`Steady::column_factor`] at the last).
    pub column_factor: Vec<f64>,
}

#[derive(Clone, Debug)]
pub struct Info {
    /// (G,) [`Steady::column_factor`].
    pub column_factor: Vec<f64>,
    /// (G,) r_g - 1 of the last pass's scaling, received over sales, 0 for local goods: 0 at the
    /// fixed point, where stage 4's targets balance every good.
    pub balance_residual: Vec<f64>,
    /// The final demand balance's mu - 1 at the last pass (`balance::Balanced::mu`).
    pub balance_mu: f64,
    pub passes: usize,
    pub pass_history: Vec<Pass>,
    /// Per good, the smallest origin weight relative to the largest, log10; None for local
    /// goods.
    pub min_log10_relative_weight: Vec<Option<f64>>,
    pub seconds: f64,
}

impl Info {
    pub fn sinkhorn_residual(&self) -> f64 {
        self.pass_history
            .last()
            .map_or(f64::NAN, |p| p.sinkhorn_residual)
    }
}

/// The calibrated steady state. G goods, P provinces, C countries, E enterprises, K pops.
#[derive(Clone, Debug)]
pub struct Steady {
    /// (C,)
    pub u_star: Vec<f64>,
    /// (G,) beta_g of the final demand balance (ADR 0318), 1 for local goods and goods without
    /// final demand: the residual of ADR 0089's r_g.
    pub column_factor: Vec<f64>,
    /// (P, G) posted: origin markets of traded goods, 1 for local goods, 0 elsewhere.
    pub price: Mat,
    /// (P, G) buyer price q of traded goods, the local price of local goods.
    pub consumer: Mat,
    /// (P, G) selection constant Gamma = q / P_d of traded goods at the calibrated prices
    /// (ADR 0200), 1 for local goods and where no origin is reachable.
    pub gamma: Mat,
    /// (P, G) expected months in transit of traded goods.
    pub lead: Mat,
    /// (P, G) the own-price elasticity E and the supply elasticity eps of each market's price
    /// loop (ADR 0263, [`crate::elasticity`]), 0 where no market is active.
    pub demand_elasticity: Mat,
    pub supply_elasticity: Mat,
    /// (P, G) the limit gain of each market's coupled block (ADR 0267, [`crate::block::limits`])
    /// in the default mode and frictionless, infinite for a block within its margin and outside
    /// every block.
    pub block_limit: [Mat; 2],
    /// (P, G) the block limit gain of a_o of each market under the money-anchored rule (ADR
    /// 0591, [`crate::block::anchored_limits`]) at the default anchor parameters, in the default
    /// mode and frictionless; infinite for a block within its margin and outside every block.
    pub anchored_block_limit: [Mat; 2],
    /// (P, G) the block limit K^b_cell of kappa_b of each market's good under the money-anchored
    /// rule (ADRs 0840, 0841, [`crate::block::CalibratedLimits`]), from the joint scan of
    /// `anchored_block_limit`, in the default mode and frictionless; infinite as it is.
    pub good_block_limit: [Mat; 2],
    /// (P, G) the block limit of kappa_m (P177) of each market under the money-anchored rule
    /// (#1052, [`crate::block::CalibratedLimits`]) at the default anchor parameters, in the
    /// default mode and frictionless; infinite for a block within its margin and outside every
    /// block. A run's kappa_m is P177 capped at P03d times the smallest.
    pub nominal_block_limit: [Mat; 2],
    /// (P, G) the stock limit K_b of each market's coupled block (ADR 0574,
    /// [`crate::block::stock_limits`]), `[rule][mode]`: the stock-flow rule and the
    /// money-anchored rule (ADR 0575) at the default anchor parameters, each in the default mode
    /// and frictionless; infinite where no block caps.
    pub stock_limit: [[Mat; 2]; 2],
    /// The coupled blocks' parameter-free terms (ADR 0597, [`crate::block::maps`]), which the
    /// limits above are measured from and a run measures its own from.
    pub blocks: Vec<crate::block::Map>,
    /// SLOTS + 1 matrices (P, G): units arriving per unit spent, by arrival slot.
    pub arrive: Vec<Mat>,
    pub weights: Weights,
    /// (C,) tariffs per month.
    pub rebate: Vec<f64>,
    /// (E,) output value V.
    pub value: Vec<f64>,
    /// (E,) Y.
    pub output: Vec<f64>,
    /// (E, G)
    pub coef: Mat,
    pub a_va: Vec<f64>,
    pub a: Vec<f64>,
    pub va0: Vec<f64>,
    pub l0: Vec<f64>,
    /// (P,)
    pub w0: Vec<f64>,
    /// (E, G) traded input spending per month.
    pub ent_spend: Mat,
    /// (K,) income, transfers aside.
    pub pop_income: Vec<f64>,
    pub pop_wage: Vec<f64>,
    /// (K,) the pop's share of its country's transfer D_c (ADR 0100).
    pub pop_transfer: Vec<f64>,
    /// (K, G)
    pub pop_spend: Mat,
    /// (P, G) household spending (local goods at p_c).
    pub spend_hh: Mat,
    /// (P, G) traded input spending.
    pub spend_int: Mat,
    /// (P, G) Q of every active cell: D = sales, but (1 + delta s) D at the origins of the
    /// competitively stored goods (ADR 0091).
    pub supply: Mat,
    /// Traded orders at the origin in units (P, G): intermediate, household.
    pub orders: [Mat; 2],
    /// (G,) P02.
    pub coverage: Vec<f64>,
    /// (G,) delta_g s_g (P56, P02) of the competitively stored goods, 0 elsewhere (ADR 0091).
    pub spoilage: Vec<f64>,
    /// Goods in flight at the start of a tick, (K * G) rows of SLOTS, as `ent_pipeline`.
    pub pop_pipeline: Vec<[f64; SLOTS]>,
    /// (E * G) rows of SLOTS: index j due j + 1 ticks ahead, the shipments of every slot j + 1
    /// or later.
    pub ent_pipeline: Vec<[f64; SLOTS]>,
    pub info: Info,
}

impl Steady {
    /// (E, G) input stocks at the start of a tick.
    pub fn stock(&self) -> Mat {
        Mat::from_fn(self.coef.rows, self.coef.cols, |e, k| {
            (1.0 + COVER) * self.coef[(e, k)] * self.output[e]
        })
    }

    /// (P, G) D = sales of every active cell: Q / (1 + delta s).
    pub fn sales(&self) -> Mat {
        Mat::from_fn(self.supply.rows, self.supply.cols, |p, g| {
            self.supply[(p, g)] / (1.0 + self.spoilage[g])
        })
    }

    /// (P, G) merchant stocks: coverage times sales at traded origin markets.
    pub fn inventory(&self) -> Mat {
        let sales = self.sales();
        Mat::from_fn(self.supply.rows, self.supply.cols, |p, g| {
            self.coverage[g] * sales[(p, g)]
        })
    }

    /// (K,) what each pop spends a tick: its income and its transfer (ADR 0100).
    pub fn pop_spending(&self) -> Vec<f64> {
        (0..self.pop_income.len())
            .map(|k| self.pop_income[k] + self.pop_transfer[k])
            .collect()
    }

    /// (K,) money at the start of a tick: dividends, rebates and the transfer; wages come at E2.
    pub fn pop_money(&self) -> Vec<f64> {
        (0..self.pop_income.len())
            .map(|k| self.pop_income[k] - self.pop_wage[k] + self.pop_transfer[k])
            .collect()
    }
}
