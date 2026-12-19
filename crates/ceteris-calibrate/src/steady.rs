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

/// The scaling's stop tolerance after a pass that changed by `change`.
fn inner_tol(change: f64) -> f64 {
    (INNER_PER_OUTER * change).clamp(SINKHORN_TOL, INNER_TOL_MAX)
}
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
/// The `calibration_format` of the tables (`ceteris_econ::calibration::FORMAT`).
/// 9: the block limit gains (ADR 0267), and origins of competitively stored goods sell
/// Q / (1 + delta s) and hold coverage times sales, with the storage response in E_cell and the
/// block map (ADR 0091). Each branch numbered its own tables 8 before the merge. 10: the
/// metadata's `border_nu` is one value per good (ADR 0276). The tables' reader's constant, so
/// writer and reader cannot drift apart.
pub const FORMAT: &str = ceteris_econ::calibration::FORMAT;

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

/// Python's `f"{x:.3e}"`.
pub fn sci(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return format!("{x}");
    }
    let s = format!("{x:.3e}");
    let (mantissa, exp) = s.split_once('e').expect("exponent notation");
    let (sign, digits) = exp.strip_prefix('-').map_or(("+", exp), |d| ("-", d));
    format!("{mantissa}e{sign}{digits:0>2}")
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

fn bincount(index: &[usize], weights: impl IntoIterator<Item = f64>, n: usize) -> Vec<f64> {
    let mut out = vec![0.0; n];
    for (&i, w) in index.iter().zip(weights) {
        out[i] += w;
    }
    out
}

/// numpy's `maximum`: NaN wins.
fn np_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

fn np_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}

/// Python's builtin `max`: the first argument unless a later one is larger, so a NaN after the
/// first is passed over.
fn py_max(values: impl IntoIterator<Item = f64>) -> f64 {
    let mut it = values.into_iter();
    let first = it.next().expect("py_max of nothing");
    it.fold(first, |m, v| if v > m { v } else { m })
}

fn divide_where(num: f64, den: f64, on: bool, otherwise: f64) -> f64 {
    if on { num / den } else { otherwise }
}

/// An Anderson history: iterates and their residuals.
type History = (Vec<Vec<f64>>, Vec<Vec<f64>>);

/// Successive differences of the history of Anderson mixing, as columns.
fn diffs(history: &[Vec<f64>]) -> Vec<Vec<f64>> {
    history
        .windows(2)
        .map(|w| w[1].iter().zip(&w[0]).map(|(b, a)| b - a).collect())
        .collect()
}

/// `f - (dx + dg) @ gamma`.
fn mix(f: &[f64], dx: &[Vec<f64>], dg: &[Vec<f64>], gamma: &[f64]) -> Vec<f64> {
    (0..f.len())
        .map(|i| {
            let mut s = 0.0;
            for (j, g) in gamma.iter().enumerate() {
                s += (dx[j][i] + dg[j][i]) * g;
            }
            f[i] - s
        })
        .collect()
}

/// One good at a point: the sums of the sweep and the gap F of the stop rule.
struct GoodEval {
    w: Vec<f64>,
    phi: Vec<f64>,
    b: Vec<f64>,
    reach: Vec<f64>,
    got: Vec<f64>,
    received: f64,
    r: f64,
    target: Vec<f64>,
    gap: Vec<f64>,
    /// max |F| over origins, NaN if any is not finite.
    worst: f64,
    /// 2-norm of F, the Newton merit.
    norm: f64,
    within: bool,
}

/// One good's Newton solve: its weights, or why it failed, and the work spent.
struct NewtonGood {
    x: Result<Vec<f64>, String>,
    steps: usize,
    products: usize,
}

/// What one good contributes to a sweep of [`sinkhorn_with`].
struct GoodSweep {
    new: Vec<f64>,
    r: f64,
    gap: f64,
    worst: f64,
    within: bool,
}

/// Stage 2 for every traded good at once: ln w of the active origins with
/// w_o sum_d K_od / (1 + t_od) E_d / Phi_d = r_g V_o, from `spend` E (P, G) and `supply` V
/// (P, G). Log domain: the weights of each good are shifted by their largest before each pass
/// over the kernel. The sweep is the Sinkhorn map ln w <- ln(r V) - ln(sum_d K_od / (1 + t_od)
/// E_d / Phi_d), Anderson-accelerated. The map is taken at the shifted weights, so the solution
/// is the one whose largest ln w of each good is 0 (the scaling fixes ln w only up to a level per
/// good). `start` (P, G) is the initial ln w (0 by default).
pub fn sinkhorn(
    m: &Model,
    spend: &Mat,
    supply: &Mat,
    start: Option<&Mat>,
) -> Result<Scaling, CalibrationError> {
    sinkhorn_limited(m, spend, supply, start, MAX_SWEEPS)
}

pub fn sinkhorn_limited(
    m: &Model,
    spend: &Mat,
    supply: &Mat,
    start: Option<&Mat>,
    max_sweeps: usize,
) -> Result<Scaling, CalibrationError> {
    sinkhorn_to(m, spend, supply, start, max_sweeps, SINKHORN_TOL, true)
}

/// [`sinkhorn_limited`] for a fit's evaluation: a residual within [`PLATEAU_TOL`] that has
/// stopped falling for [`PLATEAU_SWEEPS`] sweeps ends the scaling, its residual reported.
pub fn sinkhorn_plateau(
    m: &Model,
    spend: &Mat,
    supply: &Mat,
    start: Option<&Mat>,
    max_sweeps: usize,
    tol: f64,
    newton: bool,
) -> Result<Scaling, CalibrationError> {
    let stop = Stop {
        tol,
        plateau: Some((PLATEAU_TOL, PLATEAU_SWEEPS)),
    };
    sinkhorn_with(
        m,
        spend,
        supply,
        start,
        max_sweeps,
        stop,
        Accel::Joint,
        newton,
    )
}

/// [`sinkhorn_limited`] stopping at `tol` (at least [`SINKHORN_TOL`]).
pub fn sinkhorn_to(
    m: &Model,
    spend: &Mat,
    supply: &Mat,
    start: Option<&Mat>,
    max_sweeps: usize,
    tol: f64,
    newton: bool,
) -> Result<Scaling, CalibrationError> {
    let stop = Stop { tol, plateau: None };
    sinkhorn_with(
        m,
        spend,
        supply,
        start,
        max_sweeps,
        stop,
        Accel::Joint,
        newton,
    )
}

/// When a scaling stops: its residual within `tol`, or, for a fit, on a plateau (see
/// [`PLATEAU_TOL`]): `(bound, window)` of a residual within `bound` whose smallest value in a
/// window of that many sweeps is not under [`PLATEAU_FALL`] of the previous window's.
#[derive(Clone, Copy, Debug)]
pub struct Stop {
    pub tol: f64,
    pub plateau: Option<(f64, usize)>,
}

/// [`sinkhorn_to`] with the mixing `accel`. The goods of each sweep run on the current rayon pool
/// (`RAYON_NUM_THREADS`, default every core); a pool of one thread runs them in a loop. Results
/// are bit-identical at any thread count: the Anderson mixing stays serial, and the sweep's
/// operations per good are the same either way. With `newton`, goods still out of the stop rule
/// after [`NEWTON_AFTER`] sweeps are solved by Newton's method (RFC 0361); any failure resumes
/// the sweep from where it stood, so the result is the sweep's own.
#[allow(clippy::too_many_arguments)]
pub fn sinkhorn_with(
    m: &Model,
    spend: &Mat,
    supply: &Mat,
    start: Option<&Mat>,
    max_sweeps: usize,
    stop: Stop,
    accel: Accel,
    newton: bool,
) -> Result<Scaling, CalibrationError> {
    sinkhorn_traced(m, spend, supply, start, max_sweeps, stop, accel, newton).0
}

/// [`sinkhorn_with`] and what its Newton phase did, which an error return would otherwise lose.
#[allow(clippy::too_many_arguments)]
pub fn sinkhorn_traced(
    m: &Model,
    spend: &Mat,
    supply: &Mat,
    start: Option<&Mat>,
    max_sweeps: usize,
    stop: Stop,
    accel: Accel,
    newton: bool,
) -> (Result<Scaling, CalibrationError>, NewtonStats) {
    let mut stats = NewtonStats::default();
    let out = sinkhorn_run(
        m, spend, supply, start, max_sweeps, stop, accel, newton, &mut stats,
    );
    (out, stats)
}

/// Pops per chunk of [`Setup::households`]' shares.
const POP_CHUNK: usize = 64;

#[allow(clippy::too_many_arguments)]
fn sinkhorn_run(
    m: &Model,
    spend: &Mat,
    supply: &Mat,
    start: Option<&Mat>,
    max_sweeps: usize,
    stop: Stop,
    accel: Accel,
    newton: bool,
    stats: &mut NewtonStats,
) -> Result<Scaling, CalibrationError> {
    let inp = m.inp;
    let (n_p, n_g) = (inp.n_provinces(), inp.n_goods());
    let n = n_p * n_g;
    let (dom, acc, cro) = (&inp.domestic, &inp.access, &inp.crossing);
    let good: Vec<usize> = (0..n).map(|i| i / n_p).collect();
    let origin: Vec<bool> = (0..n)
        .map(|i| inp.traded[i / n_p] && inp.active[i % n_p][i / n_p])
        .collect();
    let v = model::good_major(supply);
    let e: Vec<f64> = model::good_major(spend)
        .into_iter()
        .enumerate()
        .map(|(i, s)| if inp.traded[good[i]] { s } else { 0.0 })
        .collect();
    let net: Vec<f64> = cro
        .k
        .iter()
        .zip(&cro.inv_duty)
        .map(|(k, d)| k * d)
        .collect();
    let total = bincount(
        &good,
        (0..n).map(|i| if origin[i] { v[i] } else { 0.0 }),
        n_g,
    );
    let start = start.map(model::good_major);
    let mut lw: Vec<f64> = (0..n)
        .map(|i| match (&start, origin[i]) {
            (Some(s), true) => s[i],
            _ => 0.0,
        })
        .collect();

    let gross = Factors {
        dom: &dom.k,
        acc: &acc.k,
        cro: &cro.k,
    };
    let net_factors = Factors {
        dom: &dom.k,
        acc: &acc.k,
        cro: &net,
    };
    let depth = summation_depths(inp);
    // One good at `lw`: the weights, the two kernel sums, the gap F and r. Goods share no state, so
    // goods may run on any number of threads: each good's operations and their order are the same
    // either way, and the results are combined in good order.
    let good_eval = |g: usize, lw: &[f64]| -> GoodEval {
        let cells = g * n_p..(g + 1) * n_p;
        let (origin, v, e) = (&origin[cells.clone()], &v[cells.clone()], &e[cells]);
        let mut top = f64::NEG_INFINITY;
        for k in (0..n_p).filter(|&k| origin[k]) {
            top = np_max(top, lw[k]);
        }
        let w: Vec<f64> = (0..n_p)
            .map(|k| if origin[k] { (lw[k] - top).exp() } else { 0.0 })
            .collect();
        let phi = m.origin_sums_good(g, &w, gross);
        let b: Vec<f64> = (0..n_p)
            .map(|k| divide_where(e[k], phi[k], phi[k] > 0.0, 0.0))
            .collect();
        let reach = m.destination_sums_good(g, &b, net_factors);
        let got: Vec<f64> = w.iter().zip(&reach).map(|(w, r)| w * r).collect();
        let mut received = 0.0;
        for x in &got {
            received += x;
        }
        let r = divide_where(received, total[g], total[g] > 0.0, 1.0);
        let target: Vec<f64> = (0..n_p).map(|k| (r * v[k]).ln()).collect();
        let gap: Vec<f64> = (0..n_p)
            .map(|k| {
                if origin[k] {
                    got[k].ln() - target[k]
                } else {
                    0.0
                }
            })
            .collect();
        let (mut worst, mut big, mut sq) = (0.0f64, 0.0f64, 0.0f64);
        for k in (0..n_p).filter(|&k| origin[k]) {
            worst = worst.max(gap[k].abs());
            sq += gap[k] * gap[k];
            big = big.max(2.0 * (lw[k] - top).abs() + 2.0 * target[k].abs());
        }
        GoodEval {
            w,
            phi,
            b,
            reach,
            got,
            received,
            r,
            target,
            gap,
            worst,
            norm: sq.sqrt(),
            within: worst <= SINKHORN_TOL + f64::EPSILON * (big + depth[g] + 4.5),
        }
    };
    // One good's sweep: the map at its `lw`, its r, the largest |gap|, the worst gap within
    // origins and whether that gap is within its rounding.
    let good_step = |g: usize, lw: &[f64]| -> GoodSweep {
        let ev = good_eval(g, lw);
        // the map at the shifted weights, not shifted back: ln w of a good is free up to
        // a common level, which would otherwise drift with the mixing until a unit in
        // the last place of ln w passes SINKHORN_TOL (532 for coal and mining on the
        // pack at nu 0.3, a residual stuck at 1.208e-13)
        let new: Vec<f64> = (0..n_p)
            .map(|k| {
                if origin[g * n_p + k] {
                    ev.target[k] - ev.reach[k].ln()
                } else {
                    0.0
                }
            })
            .collect();
        GoodSweep {
            new,
            r: ev.r,
            gap: max_abs(&ev.gap),
            worst: ev.worst,
            within: ev.within,
        }
    };
    // J v of one good's gap F at `ev`, v zero off the origins: analytic, one good-sweep.
    let jacobian_product = |g: usize, ev: &GoodEval, v: &[f64]| -> Vec<f64> {
        let origin = &origin[g * n_p..(g + 1) * n_p];
        let wv: Vec<f64> = (0..n_p).map(|k| ev.w[k] * v[k]).collect();
        let dphi = m.origin_sums_good(g, &wv, gross);
        let bu: Vec<f64> = (0..n_p)
            .map(|k| divide_where(ev.b[k] * dphi[k], ev.phi[k], ev.phi[k] > 0.0, 0.0))
            .collect();
        let dr = m.destination_sums_good(g, &bu, net_factors);
        let rel: Vec<f64> = (0..n_p)
            .map(|k| if origin[k] { -dr[k] / ev.reach[k] } else { 0.0 })
            .collect();
        let mut dreceived = 0.0;
        for k in (0..n_p).filter(|&k| origin[k]) {
            dreceived += ev.got[k] * (v[k] + rel[k]);
        }
        let dlnr = dreceived / ev.received;
        (0..n_p)
            .map(|k| if origin[k] { v[k] + rel[k] - dlnr } else { 0.0 })
            .collect()
    };
    // Newton's method on one good's F from `x0`, the origin pinned at its largest weight.
    let newton_good = |g: usize, x0: &[f64]| -> NewtonGood {
        let org: Vec<usize> = (0..n_p).filter(|&k| origin[g * n_p + k]).collect();
        let mut x = x0.to_vec();
        let top = org.iter().fold(f64::NEG_INFINITY, |t, &k| t.max(x[k]));
        let pin = *org
            .iter()
            .find(|&&k| x[k] == top)
            .expect("a good with origins");
        let free: Vec<usize> = org.iter().copied().filter(|&k| k != pin).collect();
        let (mut steps, mut products) = (0, 0);
        let embed = |d: &[f64]| -> Vec<f64> {
            let mut v = vec![0.0; n_p];
            for (&k, d) in free.iter().zip(d) {
                v[k] = *d;
            }
            v
        };
        let mut ev = good_eval(g, &x);
        let solved = loop {
            if !ev.norm.is_finite() {
                break Err("non-finite".to_string());
            }
            if ev.worst <= stop.tol {
                break Ok(());
            }
            if steps == newton::NEWTON_MAX {
                break Err(format!("max steps, gap {}", sci(ev.worst)));
            }
            let eta = ev.worst.clamp(newton::ETA_MIN, newton::ETA_MAX);
            let rhs: Vec<f64> = free.iter().map(|&k| -ev.gap[k]).collect();
            let mut matvec = |d: &[f64]| -> Vec<f64> {
                let jv = jacobian_product(g, &ev, &embed(d));
                free.iter().map(|&k| jv[k]).collect()
            };
            let delta = match newton::gmres(
                &mut matvec,
                &rhs,
                eta,
                newton::RESTART,
                newton::MAX_RESTARTS,
            ) {
                Ok((d, used)) => {
                    // the Krylov residual can understate the true one on a near-singular J
                    products += used + 1;
                    let jd = jacobian_product(g, &ev, &embed(&d));
                    let res = free
                        .iter()
                        .map(|&k| (jd[k] + ev.gap[k]).powi(2))
                        .sum::<f64>()
                        .sqrt();
                    let rhs_norm = rhs.iter().map(|r| r * r).sum::<f64>().sqrt();
                    if res.is_nan() || res > 2.0 * eta * rhs_norm {
                        break Err(format!(
                            "gmres true residual {} of {}, gap {}",
                            sci(res),
                            sci(rhs_norm),
                            sci(ev.worst)
                        ));
                    }
                    d
                }
                Err(used) => {
                    products += used;
                    break Err(format!("gmres, gap {}", sci(ev.worst)));
                }
            };
            let longest = delta.iter().fold(0.0f64, |a, d| a.max(d.abs()));
            let mut alpha = (newton::STEP_CAP / longest).min(1.0);
            let mut accepted = None;
            for _ in 0..=newton::BACKTRACK {
                let mut trial = x.clone();
                for (&k, d) in free.iter().zip(&delta) {
                    trial[k] += alpha * d;
                }
                let t = good_eval(g, &trial);
                if t.norm.is_finite() && t.norm <= (1.0 - newton::ARMIJO * alpha) * ev.norm {
                    accepted = Some((trial, t));
                    break;
                }
                alpha *= 0.5;
            }
            match accepted {
                Some((trial, t)) => {
                    (x, ev) = (trial, t);
                    steps += 1;
                }
                None if ev.within => break Ok(()),
                None => break Err(format!("line search, gap {}", sci(ev.worst))),
            }
        };
        NewtonGood {
            x: solved.map(|()| x),
            steps,
            products,
        }
    };
    // the map at lw, r, the largest |gap| and whether every good's gap is within its rounding
    let step = |lw: &[f64]| -> (Vec<f64>, Vec<f64>, f64, bool, Vec<f64>) {
        let sweeps: Vec<GoodSweep> = if rayon::current_num_threads() > 1 {
            (0..n_g)
                .into_par_iter()
                .map(|g| good_step(g, &lw[g * n_p..(g + 1) * n_p]))
                .collect()
        } else {
            (0..n_g)
                .map(|g| good_step(g, &lw[g * n_p..(g + 1) * n_p]))
                .collect()
        };
        let new = sweeps.iter().flat_map(|s| s.new.iter().copied()).collect();
        let r = sweeps.iter().map(|s| s.r).collect();
        let err = max_abs(&sweeps.iter().map(|s| s.gap).collect::<Vec<_>>());
        let within = sweeps.iter().all(|s| s.within);
        (
            new,
            r,
            err,
            within,
            sweeps.iter().map(|s| s.worst).collect(),
        )
    };

    let (mut xs, mut gs): (Vec<Vec<f64>>, Vec<Vec<f64>>) = (Vec::new(), Vec::new());
    let (mut best, mut since) = (f64::INFINITY, 0);
    // per-good mixing: the origin cells of each good, and each good's own history and restart rule
    let cells: Vec<Vec<usize>> = (0..n_g)
        .map(|g| (0..n).filter(|&i| origin[i] && good[i] == g).collect())
        .collect();
    let mut hist: Vec<History> = vec![(Vec::new(), Vec::new()); n_g];
    let mut gbest = vec![f64::INFINITY; n_g];
    let mut gsince = vec![0usize; n_g];
    let mut err = f64::NAN;
    let (mut before_min, mut prev_min, mut window_min) =
        (f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let mut last_by_good = Vec::new();
    // the plain sweep from the last finite point, where a mixed step leaves f64
    let mut plain: Option<Vec<f64>> = None;
    for sweep in 1..=max_sweeps {
        let (fx, r, e, within, by_good) = step(&lw);
        (err, last_by_good) = (e, by_good);
        // Stalled within the gap's own rounding (`summation_depth`): no sweep can do better.
        // 1.6e-13 on the full pack with storage on, where one gateway's sums are 858 deep.
        window_min = window_min.min(err);
        let mut plateaued = false;
        if let Some((bound, _)) = stop.plateau.filter(|&(_, w)| w > 0 && sweep % w == 0) {
            plateaued = window_min <= bound && window_min >= PLATEAU_FALL * prev_min;
            (before_min, prev_min, window_min) = (prev_min, window_min, f64::INFINITY);
        }
        if err <= stop.tol || (within && since >= ANDERSON_STALL) || plateaued {
            let r = (0..n_g)
                .map(|g| if inp.traded[g] { r[g] } else { 1.0 })
                .collect();
            // the residual does not see the level, which the mixing may leave off 0
            let mut top = vec![f64::NEG_INFINITY; n_g];
            for i in (0..n).filter(|&i| origin[i]) {
                top[good[i]] = np_max(top[good[i]], lw[i]);
            }
            for i in (0..n).filter(|&i| origin[i]) {
                lw[i] -= top[good[i]];
            }
            return Ok(Scaling {
                log_weight: model::cells(&lw, n_p, n_g),
                r,
                sweeps: sweep,
                residual: err,
                newton: stats.clone(),
            });
        }
        if !err.is_finite() {
            // An extrapolated step overflowed: restart the mixing from the plain sweep it
            // extrapolated; a plain sweep that overflows is an error.
            let Some(p) = plain.take() else {
                return Err(format!("Sinkhorn residual not finite after {sweep} sweeps").into());
            };
            xs.clear();
            gs.clear();
            (best, since) = (f64::INFINITY, 0);
            hist.iter_mut().for_each(|h| {
                h.0.clear();
                h.1.clear();
            });
            (gbest, gsince) = (vec![f64::INFINITY; n_g], vec![0; n_g]);
            lw = p;
            continue;
        }
        if newton && sweep == NEWTON_AFTER {
            // Each good still out solves its own F by Newton from the sweep's point. Any failure
            // leaves lw, the mixing histories and the counters untouched, and the sweep resumes.
            let out: Vec<usize> = (0..n_g)
                .filter(|&g| !cells[g].is_empty() && last_by_good[g] > stop.tol)
                .collect();
            let run = |&g: &usize| newton_good(g, &lw[g * n_p..(g + 1) * n_p]);
            let solves: Vec<NewtonGood> = if rayon::current_num_threads() > 1 {
                out.par_iter().map(run).collect()
            } else {
                out.iter().map(run).collect()
            };
            stats.goods = out.len();
            stats.steps = solves.iter().map(|s| s.steps).sum();
            stats.max_steps = solves.iter().map(|s| s.steps).max().unwrap_or(0);
            stats.products = solves.iter().map(|s| s.products).sum();
            let failure = out
                .iter()
                .zip(&solves)
                .find_map(|(g, s)| s.x.as_ref().err().map(|e| format!("good {g}: {e}")));
            stats.outcome = match failure {
                Some(f) => NewtonOutcome::Failed(f),
                None => NewtonOutcome::Solved,
            };
            if stats.outcome == NewtonOutcome::Solved {
                let mut solved = lw.clone();
                for (&g, s) in out.iter().zip(&solves) {
                    let x = s.x.as_ref().expect("no failure");
                    solved[g * n_p..(g + 1) * n_p].copy_from_slice(x);
                }
                let (_, r, final_err, within, _) = step(&solved);
                if final_err.is_finite() && (final_err <= stop.tol || within) {
                    let r = (0..n_g)
                        .map(|g| if inp.traded[g] { r[g] } else { 1.0 })
                        .collect();
                    let mut top = vec![f64::NEG_INFINITY; n_g];
                    for i in (0..n).filter(|&i| origin[i]) {
                        top[good[i]] = np_max(top[good[i]], solved[i]);
                    }
                    for i in (0..n).filter(|&i| origin[i]) {
                        solved[i] -= top[good[i]];
                    }
                    return Ok(Scaling {
                        log_weight: model::cells(&solved, n_p, n_g),
                        r,
                        sweeps: sweep + 1,
                        residual: final_err,
                        newton: stats.clone(),
                    });
                }
                stats.outcome = NewtonOutcome::Failed(format!("final gap {}", sci(final_err)));
            }
        }
        if accel == Accel::PerGood {
            let mut mixed = fx.clone();
            for g in (0..n_g).filter(|&g| !cells[g].is_empty()) {
                if last_by_good[g] < gbest[g] {
                    (gbest[g], gsince[g]) = (last_by_good[g], 0);
                } else {
                    gsince[g] += 1;
                }
                let (hx, hg) = &mut hist[g];
                if gsince[g] > ANDERSON_STALL {
                    hx.clear();
                    hg.clear();
                    (gbest[g], gsince[g]) = (f64::INFINITY, 0);
                }
                let x: Vec<f64> = cells[g].iter().map(|&i| lw[i]).collect();
                let gg: Vec<f64> = cells[g].iter().map(|&i| fx[i] - lw[i]).collect();
                if hx.len() > ANDERSON_MEMORY {
                    hx.remove(0);
                    hg.remove(0);
                }
                hx.push(x.clone());
                hg.push(gg.clone());
                if hg.len() > 1 {
                    let (dx, dg) = (diffs(hx), diffs(hg));
                    let gamma = lstsq(&dg, &gg)?;
                    let stepped: Vec<f64> = x.iter().zip(&gg).map(|(x, g)| x + g).collect();
                    let out = mix(&stepped, &dx, &dg, &gamma);
                    for (k, &i) in cells[g].iter().enumerate() {
                        mixed[i] = out[k];
                    }
                }
            }
            plain = Some(fx);
            lw = mixed;
            continue;
        }
        if err < best {
            (best, since) = (err, 0);
        } else {
            since += 1;
        }
        if since > ANDERSON_STALL {
            // Anderson mixing has stalled: restart it from a plain sweep.
            xs.clear();
            gs.clear();
            (best, since) = (f64::INFINITY, 0);
        }
        let g: Vec<f64> = fx.iter().zip(&lw).map(|(f, x)| f - x).collect();
        if xs.len() > ANDERSON_MEMORY {
            xs.remove(0);
            gs.remove(0);
        }
        xs.push(lw.clone());
        gs.push(g.clone());
        if gs.len() > 1 {
            let (dx, dg) = (diffs(&xs), diffs(&gs));
            let gamma = lstsq(&dg, &g)?;
            let stepped: Vec<f64> = lw.iter().zip(&g).map(|(x, g)| x + g).collect();
            lw = mix(&stepped, &dx, &dg, &gamma);
            plain = Some(stepped);
        } else {
            lw = fx;
            plain = None;
        }
    }
    let at = last_by_good
        .iter()
        .enumerate()
        .fold((0, 0.0), |m, (g, &w)| if w > m.1 { (g, w) } else { m });
    let flat = before_min.is_finite() && prev_min >= 0.99 * before_min;
    let message = format!(
        "Sinkhorn did not converge in {max_sweeps} sweeps, residual {}, largest in good {} ({}); plateau {:?}, last two windows {} {}{}",
        sci(err),
        at.0,
        sci(at.1),
        stop.plateau,
        sci(before_min),
        sci(prev_min),
        if !before_min.is_finite() {
            " (fewer than two windows)"
        } else if flat {
            " (flat: no balanced scaling at these inputs)"
        } else {
            " (still falling: slow, not infeasible)"
        }
    );
    Err(if flat {
        CalibrationError::Unbalanced(message)
    } else {
        CalibrationError::Failed(message)
    })
}

/// The longest chain of additions in one of `Model::origin_sums` or `Model::destination_sums`
/// for traded good g: a cell's sum is its own term plus the domestic legs into it plus the
/// access legs into it of the gateway sums, each of which sums crossings of access sums, so
/// D_g = max(m_dom, m_gate + m_cross + m_prov) + 2, each m the most legs of good g in one bucket
/// of that sum (by origin or by destination, whichever is larger). The Sinkhorn gap rounds by
/// up to eps (2L + 2T + D_g + 4.5), derived at `sinkhorn_is_unique_up_to_scale`.
pub fn summation_depth(inp: &Inputs, g: usize) -> f64 {
    summation_depths(inp)[g]
}

/// [`summation_depth`] of every good, in one pass over the legs.
pub fn summation_depths(inp: &Inputs) -> Vec<f64> {
    let n_g = inp.n_goods();
    let most = |good: &[usize], key: &[usize]| -> Vec<usize> {
        let width = key.iter().max().map_or(0, |&k| k + 1);
        let mut count = vec![0usize; n_g * width];
        for (&h, &k) in good.iter().zip(key) {
            count[h * width + k] += 1;
        }
        (0..n_g)
            .map(|h| {
                count[h * width..(h + 1) * width]
                    .iter()
                    .copied()
                    .max()
                    .unwrap_or(0)
            })
            .collect()
    };
    let (d, a, c) = (&inp.domestic, &inp.access, &inp.crossing);
    let (d_row, d_col) = (most(&d.good, &d.row), most(&d.good, &d.col));
    let (c_row, c_col) = (most(&c.good, &c.row), most(&c.good, &c.col));
    let (a_row, a_col) = (most(&a.good, &a.row), most(&a.good, &a.col));
    (0..n_g)
        .map(|g| {
            let dom = d_row[g].max(d_col[g]);
            let chain = a_col[g] + c_row[g].max(c_col[g]) + a_row[g];
            (dom.max(chain) + 2) as f64
        })
        .collect()
}

/// SLOTS + 1 matrices (P, G): units arriving at each destination per unit spent, by arrival
/// slot: 0 home, 1 a domestic leg, 1 + lag a crossing (as `world::delivered_prices` reads
/// `Sourced::arrive`). Every unit of spending arrives as 1 / q_d units whatever its route
/// (ADR 0200), so each slot holds its routes' share of the spending times `src.alpha`.
pub fn arrivals(m: &Model, src: &Sourcing) -> Vec<Mat> {
    let inp = m.inp;
    let (n_p, n_g) = (inp.n_provinces(), inp.n_goods());
    let (dom, acc, cro) = (&inp.domestic, &inp.access, &inp.crossing);
    let (wf, phi) = (&src.w, &src.phi);
    let alpha = model::good_major(&src.alpha);
    let zeros = |a: &[f64]| -> Vec<f64> { a.iter().map(|k| 0.0 * k).collect() };
    let (acc_zero, cro_zero) = (zeros(&acc.k), zeros(&cro.k));
    let dom_zero = zeros(&dom.k);

    let mut out = vec![wf.clone()];
    let domestic = m.origin_sums(
        wf,
        Factors {
            dom: &dom.k,
            acc: &acc_zero,
            cro: &cro_zero,
        },
    );
    out.push(domestic.iter().zip(wf).map(|(s, w)| s - w).collect());
    out.extend((1..SLOTS).map(|_| vec![0.0; wf.len()]));
    for lag in 0..SLOTS {
        let k: Vec<f64> = cro
            .k
            .iter()
            .zip(&cro.lag)
            .map(|(&a, &l)| if l == lag { a } else { 0.0 })
            .collect();
        let crossing = m.origin_sums(
            wf,
            Factors {
                dom: &dom_zero,
                acc: &acc.k,
                cro: &k,
            },
        );
        for (i, o) in out[1 + lag].iter_mut().enumerate() {
            *o += crossing[i] - wf[i];
        }
    }
    out.iter()
        .map(|slot| {
            let v: Vec<f64> = slot
                .iter()
                .zip(phi)
                .zip(&alpha)
                .map(|((&a, &f), &x)| divide_where(a, f, f > 0.0, 0.0) * x)
                .collect();
            model::cells(&v, n_p, n_g)
        })
        .collect()
}

/// (E,) output value of local enterprises, 0 for traded ones: per province the Leontief
/// system y_k = d_k + sum_j a_kj y_j over its local producers, `local_demand` (P, local goods)
/// the demand of households and traded enterprises; `a_e` (E, G) the cost shares.
pub fn local_output(
    inp: &Inputs,
    a_e: &Mat,
    local_demand: &Mat,
) -> Result<Vec<f64>, CalibrationError> {
    let local: Vec<usize> = (0..inp.n_goods()).filter(|&g| !inp.traded[g]).collect();
    let (n_p, n_l) = (inp.n_provinces(), local.len());
    let mut slot = vec![usize::MAX; inp.n_goods()];
    for (j, &g) in local.iter().enumerate() {
        slot[g] = j;
    }
    let mut owner: Vec<Option<usize>> = vec![None; n_p * n_l];
    for (e, (&p, &g)) in inp.ent_province.iter().zip(&inp.ent_good).enumerate() {
        if !inp.traded[g] {
            owner[p * n_l + slot[g]] = Some(e);
        }
    }
    if (0..n_p * n_l).any(|i| owner[i].is_none() && local_demand.data[i] > 0.0) {
        return Err("local demand in a province without its producer".into());
    }
    let mut out = vec![0.0; inp.ent_good.len()];
    let mut a = vec![0.0; n_l * n_l];
    for p in 0..n_p {
        // (I - M) with M[i][j] = a_{local i, by the producer of local j}.
        for i in 0..n_l {
            for j in 0..n_l {
                let used = owner[p * n_l + j].map_or(0.0, |e| a_e[(e, local[i])]);
                a[i * n_l + j] = if i == j { 1.0 } else { 0.0 } - used;
            }
        }
        let mut y = local_demand.row(p).to_vec();
        solve_lu(&mut a, n_l, &mut y).ok_or("Singular matrix")?;
        for j in 0..n_l {
            if let Some(e) = owner[p * n_l + j] {
                out[e] = y[j];
            }
        }
    }
    Ok(out)
}

/// Solves `a x = b` in place by LU with partial pivoting, pivoting as LAPACK's `gesv` does (the
/// first largest pivot; the multipliers divide by the pivot where LAPACK scales by its
/// reciprocal); `None` on a zero pivot.
fn solve_lu(a: &mut [f64], n: usize, b: &mut [f64]) -> Option<()> {
    for k in 0..n {
        let mut piv = k;
        for r in k + 1..n {
            if a[r * n + k].abs() > a[piv * n + k].abs() {
                piv = r;
            }
        }
        if a[piv * n + k] == 0.0 {
            return None;
        }
        if piv != k {
            for c in 0..n {
                a.swap(k * n + c, piv * n + c);
            }
            b.swap(k, piv);
        }
        for r in k + 1..n {
            let l = a[r * n + k] / a[k * n + k];
            a[r * n + k] = l;
            for c in k + 1..n {
                a[r * n + c] -= l * a[k * n + c];
            }
            b[r] -= l * b[k];
        }
    }
    for k in (0..n).rev() {
        let mut s = b[k];
        for c in k + 1..n {
            s -= a[k * n + c] * b[c];
        }
        b[k] = s / a[k * n + k];
    }
    Some(())
}

/// The cell of `new` that moves most from `old`, as `relative` measures it.
fn worst_cell(new: &[f64], old: &[f64]) -> (f64, usize) {
    let scale = py_max([max_abs(new), 1e-300]);
    new.iter()
        .zip(old)
        .enumerate()
        .fold((0.0, 0), |m, (i, (a, b))| {
            let d = (a - b).abs() / scale;
            if d > m.0 { (d, i) } else { m }
        })
}

fn relative(new: &[f64], old: &[f64]) -> f64 {
    let diff: Vec<f64> = new.iter().zip(old).map(|(a, b)| a - b).collect();
    max_abs(&diff) / py_max([max_abs(new), 1e-300])
}

/// What households earn and spend at given output values, rebates, buyer prices and weights.
struct Households {
    /// (P,) household income rebates aside, the weights of the world price index.
    base: Vec<f64>,
    /// (K,) transfers aside.
    income: Vec<f64>,
    /// (K,) income plus the pop's share of its country's transfer (ADR 0100), what it spends.
    spending: Vec<f64>,
    pop_spend: Mat,
    spend_hh: Mat,
}

/// The inputs of the passes, derived once.
struct Setup<'a> {
    inp: &'a Inputs,
    traded_e: Vec<bool>,
    /// (E, G) a_kg of each enterprise's country and sector.
    a_e: Mat,
    a_va: Vec<f64>,
    ent_country: Vec<usize>,
    pop_country: Vec<usize>,
    wage_share: Vec<f64>,
    people_share: Vec<f64>,
    /// (P,) the province's pops' dividend shares of their country's profit pool (ADR 0104).
    province_share: Vec<f64>,
    s_l: Vec<f64>,
    /// (C,) the within-pop dispersion (ADR 0094), fixed by the inputs.
    sigma_c: Vec<f64>,
    sigma_k: Vec<f64>,
    v_data: Vec<f64>,
    local: Vec<usize>,
    /// (G,) delta_g s_g of the competitively stored goods (ADR 0091), 0 elsewhere.
    spoilage: Vec<f64>,
}

impl<'a> Setup<'a> {
    fn new(inp: &'a Inputs) -> Result<Setup<'a>, CalibrationError> {
        let va_target = inp
            .ent_va_target
            .as_ref()
            .ok_or("the inputs carry no value-added target")?;
        let (n_p, n_g, n_c) = (inp.n_provinces(), inp.n_goods(), inp.n_countries());
        let eg = &inp.ent_good;
        let n_e = eg.len();
        let traded = &inp.traded;
        let traded_e: Vec<bool> = eg.iter().map(|&g| traded[g]).collect();
        let ent_country = inp.ent_country();
        let a_e = Mat::from_fn(n_e, n_g, |e, k| inp.io[ent_country[e]][(k, eg[e])]);
        let a_va: Vec<f64> = a_e.row_sums().iter().map(|s| 1.0 - s).collect();
        let c = &inp.province_country;
        let kp = &inp.pop_province;
        let kc: Vec<usize> = kp.iter().map(|&p| c[p]).collect();
        let people = &inp.pop_population;
        let country_people = bincount(&kc, people.iter().copied(), n_c);
        let wage_share = inp
            .pop_effective
            .iter()
            .zip(kp)
            .map(|(e, &p)| e / inp.labour_supply[p])
            .collect();
        let people_share = (0..kp.len())
            .map(|k| {
                let n = country_people[kc[k]];
                divide_where(people[k], n, n > 0.0, 0.0)
            })
            .collect();
        let province_share = if inp.pop_dividend.is_empty() {
            let province_people = bincount(c, inp.population.iter().copied(), n_c);
            (0..n_p)
                .map(|p| {
                    let n = province_people[c[p]];
                    divide_where(inp.population[p], n, n > 0.0, 0.0)
                })
                .collect()
        } else {
            bincount(kp, inp.pop_dividend.iter().copied(), n_p)
        };
        let sigma_within = inp.within_sigma();
        let v_data: Vec<f64> = (0..n_e)
            .map(|e| {
                if traded_e[e] {
                    va_target[e] / a_va[e]
                } else {
                    0.0
                }
            })
            .collect();
        let spoilage = spoilage(inp)?;
        Ok(Setup {
            inp,
            spoilage,
            ent_country,
            sigma_k: kc.iter().map(|&k| sigma_within[k]).collect(),
            sigma_c: sigma_within,
            pop_country: kc,
            wage_share,
            people_share,
            province_share,
            s_l: inp.ent_s_l(),
            v_data,
            local: (0..n_g).filter(|&g| !traded[g]).collect(),
            traded_e,
            a_e,
            a_va,
        })
    }

    /// (P, G) output value of the data state, V = VA / a_VA, at traded origins.
    fn supply_data(&self) -> Mat {
        let inp = self.inp;
        let mut out = Mat::zeros(inp.n_provinces(), inp.n_goods());
        for (e, v) in self.v_data.iter().enumerate() {
            out[(inp.ent_province[e], inp.ent_good[e])] += v;
        }
        out
    }

    /// (P, G) sales value of the data state, V / (1 + delta s): what buyers pay each origin, the
    /// rest of its output replacing its stock's spoilage (ADR 0091).
    fn sales_data(&self) -> Mat {
        let mut out = self.supply_data();
        for p in 0..out.rows {
            for g in 0..out.cols {
                out[(p, g)] /= 1.0 + self.spoilage[g];
            }
        }
        out
    }

    /// Local output at the data state's VA, the start of the income fixed point.
    fn local_start(&self) -> Result<Vec<f64>, CalibrationError> {
        let va_target = self
            .inp
            .ent_va_target
            .as_ref()
            .ok_or("the inputs carry no value-added target")?;
        Ok((0..self.v_data.len())
            .map(|e| {
                if self.traded_e[e] {
                    0.0
                } else {
                    va_target[e] / self.a_va[e]
                }
            })
            .collect())
    }

    fn households(&self, v: &[f64], rebate: &[f64], q: &Mat, weights: &Weights) -> Households {
        let inp = self.inp;
        let (n_p, n_c, n_g) = (inp.n_provinces(), inp.n_countries(), inp.n_goods());
        let (ep, kp, kc) = (&inp.ent_province, &inp.pop_province, &self.pop_country);
        let va: Vec<f64> = self.a_va.iter().zip(v).map(|(a, v)| a * v).collect();
        let bill = bincount(ep, self.s_l.iter().zip(&va).map(|(s, va)| s * va), n_p);
        let profit: Vec<f64> = self
            .s_l
            .iter()
            .zip(&va)
            .map(|(s, va)| (1.0 - s) * va)
            .collect();
        // with foreign owners, the domestic part and the owner shares from abroad (ADR 0310)
        let pool = if inp.foreign.rows == 0 {
            bincount(&self.ent_country, profit.iter().copied(), n_c)
        } else {
            inp.profit_pool(&profit)
        };
        // the markets' spoilage, p delta S = V delta s / (1 + delta s) at stored goods' origins
        // (ADR 0091), which the country's profit pool carries; the index weights (`base`) keep
        // the gross pool, as `Inputs::base_income` and the world's
        let eg = &inp.ent_good;
        let loss = bincount(
            &self.ent_country,
            (0..v.len()).map(|e| {
                if self.traded_e[e] {
                    let sp = self.spoilage[eg[e]];
                    v[e] * sp / (1.0 + sp)
                } else {
                    0.0
                }
            }),
            n_c,
        );
        // the pool (net of the markets' spoilage) by dividend share, the rebate by population;
        // without dividend shares both by population, in the order of the hashes before ADR 0104
        let owned: Vec<f64> = (0..n_c).map(|c| pool[c] - loss[c]).collect();
        let income: Vec<f64> = (0..kp.len())
            .map(|k| {
                let c = kc[k];
                let wage = self.wage_share[k] * bill[kp[k]];
                if inp.pop_dividend.is_empty() {
                    wage + self.people_share[k] * (owned[c] + rebate[c])
                } else {
                    wage + inp.pop_dividend[k] * owned[c] + self.people_share[k] * rebate[c]
                }
            })
            .collect();
        let spending = model::with_transfers(&income, kc, &inp.transfer);
        let per_person: Vec<f64> = spending
            .iter()
            .zip(&inp.pop_population)
            .map(|(&i, &n)| divide_where(i, n, n > 0.0, 0.0))
            .collect();
        // each pop's shares are its own row's arithmetic, so pops may run in chunks on any number
        // of threads with the same result
        let price = q.select_rows(kp);
        let parts: Vec<Mat> = (0..kp.len())
            .step_by(POP_CHUNK)
            .collect::<Vec<_>>()
            .into_par_iter()
            .map(|lo| {
                let rows = lo..(lo + POP_CHUNK).min(kp.len());
                demand::shares(
                    weights,
                    &kc[rows.clone()],
                    &price.select_rows(&rows.clone().collect::<Vec<_>>()),
                    &per_person[rows.clone()],
                    &self.sigma_k[rows],
                    &inp.category,
                    inp.sigma_demand,
                    &inp.pigl,
                )
            })
            .collect();
        let share = Mat {
            rows: kp.len(),
            cols: n_g,
            data: parts.into_iter().flat_map(|m| m.data).collect(),
        };
        let pop_spend = Mat::from_fn(kp.len(), n_g, |k, g| {
            if spending[k] > 0.0 {
                share[(k, g)] * spending[k]
            } else {
                0.0
            }
        });
        let mut spend_hh = Mat::zeros(n_p, n_g);
        for (k, &p) in kp.iter().enumerate() {
            for g in 0..n_g {
                spend_hh[(p, g)] += pop_spend[(k, g)];
            }
        }
        let c = &inp.province_country;
        let base = (0..n_p)
            .map(|p| bill[p] + self.province_share[p] * pool[c[p]])
            .collect();
        Households {
            base,
            income,
            spending,
            pop_spend,
            spend_hh,
        }
    }

    /// Output values: the data's for traded enterprises, `y_local` for local ones.
    fn values(&self, y_local: &[f64]) -> Vec<f64> {
        (0..self.v_data.len())
            .map(|e| {
                if self.traded_e[e] {
                    self.v_data[e]
                } else {
                    y_local[e]
                }
            })
            .collect()
    }

    /// Income and local output at given rebates, buyer prices and weights: output values V.
    fn settle(
        &self,
        rebate: &[f64],
        q: &Mat,
        weights: &Weights,
        y_local: &[f64],
        max_local: usize,
    ) -> Result<Vec<f64>, CalibrationError> {
        let inp = self.inp;
        let (n_p, n_g) = (inp.n_provinces(), inp.n_goods());
        let mut y_local = y_local.to_vec();
        for _ in 0..max_local {
            let v = self.values(&y_local);
            let spend_hh = self.households(&v, rebate, q, weights).spend_hh;
            let mut used = Mat::zeros(n_p, n_g);
            for e in (0..v.len()).filter(|&e| self.traded_e[e]) {
                let p = inp.ent_province[e];
                for k in 0..n_g {
                    used[(p, k)] += self.a_e[(e, k)] * v[e];
                }
            }
            let demand = Mat::from_fn(n_p, self.local.len(), |p, j| {
                let g = self.local[j];
                spend_hh[(p, g)] + used[(p, g)]
            });
            let y_new = local_output(inp, &self.a_e, &demand)?;
            let settled = y_new
                .iter()
                .zip(&y_local)
                .all(|(n, o)| (n - o).abs() <= LOCAL_TOL * n.abs());
            y_local = y_new;
            if settled {
                return Ok(self.values(&y_local));
            }
        }
        Err(format!("income and local output did not settle in {max_local} iterations").into())
    }

    /// Stage 4 at households `hh` and input spending `spend_int` (P, G), with `duty` (P, G) the
    /// tariff's part of a unit spent and buyer prices `q`: each country's traded final demand at
    /// its data shares, balanced so that every good's world net spending meets its sales (ADR
    /// 0318), and the PIGL weights inverted on those targets; the balance starts from `start`.
    fn demand_weights(
        &self,
        hh: &Households,
        spend_int: &Mat,
        duty: &Mat,
        q: &Mat,
        start: Option<&[f64]>,
    ) -> Result<(Weights, balance::Balanced), CalibrationError> {
        let inp = self.inp;
        let (n_p, n_g, n_c) = (inp.n_provinces(), inp.n_goods(), inp.n_countries());
        let (traded, c, kc) = (&inp.traded, &inp.province_country, &self.pop_country);
        let omega_total = inp.omega.row_sums();
        let om = Mat::from_fn(n_c, n_g, |k, g| inp.omega[(k, g)] / omega_total[k]);
        let sales_data = self.sales_data();
        let world_sales: Vec<f64> = (0..n_g)
            .map(|g| (0..n_p).map(|p| sales_data[(p, g)]).sum())
            .collect();
        let absorbed = bincount(kc, hh.spending.iter().copied(), n_c);
        let seed = Mat::from_fn(n_c, n_g, |k, g| {
            if traded[g] {
                om[(k, g)] * absorbed[k]
            } else {
                0.0
            }
        });
        let (mut net_hh, mut gross_hh) = (Mat::zeros(n_c, n_g), Mat::zeros(n_c, n_g));
        let mut column = vec![0.0; n_g];
        for p in 0..n_p {
            for g in (0..n_g).filter(|&g| traded[g]) {
                let net = 1.0 - duty[(p, g)];
                net_hh[(c[p], g)] += net * hh.spend_hh[(p, g)];
                gross_hh[(c[p], g)] += hh.spend_hh[(p, g)];
                column[g] += net * spend_int[(p, g)];
            }
        }
        let net = Mat::from_fn(n_c, n_g, |k, g| {
            divide_where(
                net_hh[(k, g)],
                gross_hh[(k, g)],
                gross_hh[(k, g)] > 0.0,
                1.0,
            )
        });
        let target: Vec<f64> = (0..n_g).map(|g| world_sales[g] - column[g]).collect();
        let ras = balance::balance(&seed, &net, &target, traded, start)?;
        // the balance moves all final demand; PIGL is inverted on the households' part at their
        // share of spending, government and investment keep their balanced shares (ADRs 0099,
        // 0304)
        let (omega_target, gov, inv) = inp.final_demand_split(&ras.factor);
        let h = fixed_household_share(&gov, &inv, n_c);
        let budget: Vec<f64> = (0..kc.len()).map(|k| h[kc[k]] * hh.spending[k]).collect();
        let per_person: Vec<f64> = budget
            .iter()
            .zip(&inp.pop_population)
            .map(|(&i, &n)| divide_where(i, n, n > 0.0, 0.0))
            .collect();
        let mut weights = demand::invert_pops(
            &omega_target,
            &demand::Pops {
                country: kc,
                price: &q.select_rows(&inp.pop_province),
                income: &per_person,
                spend: &budget,
            },
            &self.sigma_c,
            &inp.category,
            inp.sigma_demand,
            &inp.pigl,
        )?;
        (weights.gov, weights.inv) = (gov, inv);
        Ok((weights, ras))
    }

    /// (P, G) traded input spending of every province's enterprises (all goods).
    fn input_spending(&self, v: &[f64]) -> Mat {
        let inp = self.inp;
        let mut out = Mat::zeros(inp.n_provinces(), inp.n_goods());
        for (e, &p) in inp.ent_province.iter().enumerate() {
            for k in 0..inp.n_goods() {
                out[(p, k)] += self.a_e[(e, k)] * v[e];
            }
        }
        out
    }
}

/// (G,) delta_g s_g of every traded good (ADR 0091; P56 and P02 from the inputs), 0 for local
/// goods.
fn spoilage(inp: &Inputs) -> Result<Vec<f64>, CalibrationError> {
    let coverage = inp
        .coverage
        .as_ref()
        .ok_or("the inputs carry no coverage")?;
    Ok((0..inp.n_goods())
        .map(|g| {
            if inp.traded[g] {
                inp.storage_loss[g] * coverage[g]
            } else {
                0.0
            }
        })
        .collect())
}

/// The fixed point of the passes as one vector, in the units `change` measures it in: ln q of
/// traded goods, rebates over `rebate_unit`, the PIGL scales over
/// `scale_unit`, the PIGL omega and within-good weights. Anderson's least squares weighs every
/// entry alike, so in money units the rebates would decide the mixing alone.
struct State {
    n_p: usize,
    n_c: usize,
    traded: Vec<bool>,
    /// The within-pop dispersion, fixed by the inputs.
    sigma: Vec<f64>,
    /// The largest rebate of the first pass (1 without rebates), fixed for the run.
    rebate_unit: f64,
    /// The largest PIGL scale at the start, fixed for the run.
    scale_unit: f64,
    /// (P, G) the prices of the data state, whose local goods' (p_c) the passes keep.
    level: Mat,
    /// Whether the weights carry government's and investment's shares (ADR 0099), which then
    /// follow the within-good weights.
    split: bool,
}

/// The largest magnitude in `v`, or 1 where every entry is 0: the unit of a block of the state.
fn block_unit(v: &[f64]) -> f64 {
    let m = max_abs(v);
    if m > 0.0 { m } else { 1.0 }
}

impl State {
    fn pack(&self, q: &Mat, rebate: &[f64], w: &Weights) -> Vec<f64> {
        let mut z = Vec::new();
        for p in 0..self.n_p {
            z.extend(
                (0..self.traded.len())
                    .filter(|&g| self.traded[g])
                    .map(|g| q[(p, g)].ln()),
            );
        }
        z.extend(rebate.iter().map(|x| x / self.rebate_unit));
        z.extend(w.scale.iter().map(|x| x / self.scale_unit));
        z.extend_from_slice(&w.omega.data);
        z.extend_from_slice(&w.within.data);
        if self.split {
            z.extend_from_slice(&w.gov.data);
            z.extend_from_slice(&w.inv.data);
        }
        z
    }

    fn unpack(&self, z: &[f64]) -> (Mat, Vec<f64>, Weights) {
        let (n_p, n_c, n_g) = (self.n_p, self.n_c, self.traded.len());
        let goods: Vec<usize> = (0..n_g).filter(|&g| self.traded[g]).collect();
        let mut at = 0;
        let mut q = self.level.clone();
        for p in 0..n_p {
            for &g in &goods {
                q[(p, g)] = z[at].exp();
                at += 1;
            }
        }
        let rebate = z[at..at + n_c]
            .iter()
            .map(|x| x * self.rebate_unit)
            .collect();
        at += n_c;
        let scale = z[at..at + n_c]
            .iter()
            .map(|x| x * self.scale_unit)
            .collect();
        at += n_c;
        let omega = Mat {
            rows: n_c,
            cols: N_CATEGORIES,
            data: z[at..at + n_c * N_CATEGORIES].to_vec(),
        };
        at += n_c * N_CATEGORIES;
        let mut block = || {
            let rows = if at < z.len() { n_c } else { 0 };
            let m = Mat {
                rows,
                cols: n_g,
                data: z[at..at + rows * n_g].to_vec(),
            };
            at += rows * n_g;
            m
        };
        let (within, gov, inv) = (block(), block(), block());
        (
            q,
            rebate,
            Weights {
                scale,
                omega,
                within,
                sigma: self.sigma.clone(),
                gov,
                inv,
            },
        )
    }
}

/// Stages 1, 2 and 4 at the data state, which the border friction and distance cost fits evaluate
/// at: the calibration's passes with the buyer prices held at the data state's
/// (`Inputs::base_price`, posted prices 1). Traded spending E (P, G) of households (transfers
/// included, ADR 0100) and enterprises at the data's output values, with the tariff rebates of
/// that spending at stage 2's origin prices and the PIGL weights inverted at the buyer prices on
/// the balanced final demand (ADR 0318), settled to [`PASS_TOL`] (the calibrated weights, if any,
/// are kept); and the sales value V / (1 + delta s) (P, G) of traded origins, their output value
/// less the spoilage it replaces (ADR 0091). The inputs' own border friction is the state's.
pub fn data_state_spending(inp: &Inputs, limits: Limits) -> Result<(Mat, Mat), CalibrationError> {
    let d = data_state_spending_from(inp, limits, None)?;
    Ok((d.spend, d.sales))
}

/// The data state of [`data_state_spending`] with the scalings' log weights and their stop rules.
pub struct DataState {
    pub spend: Mat,
    pub sales: Mat,
    /// The last pass's scaling's ln w, which later evaluations start from (RFC 0361 D5).
    pub log_weight: Mat,
    /// Each pass's scaling's stop tolerance and sweeps. The last tolerance is [`SINKHORN_TOL`].
    pub tols: Vec<f64>,
    pub sweeps: Vec<usize>,
}

/// [`data_state_spending`] with the first scaling started from log weights `start` (a function of
/// the caller's arguments alone, ADR 0097). Non-final scalings stop at a tolerance tied to the
/// pass change as [`calibrate_from`]'s do (pass 1 at [`INNER_TOL_MAX`]); the state returns only
/// from a pass whose change is at most [`PASS_TOL`] and whose scaling ran at [`SINKHORN_TOL`]
/// (RFC 0361 D6).
pub fn data_state_spending_from(
    inp: &Inputs,
    limits: Limits,
    start: Option<&Mat>,
) -> Result<DataState, CalibrationError> {
    let setup = Setup::new(inp)?;
    let (n_p, n_g, n_c) = (inp.n_provinces(), inp.n_goods(), inp.n_countries());
    let traded = &inp.traded;
    // traded goods at their base buyer prices, local goods at p_c (ADR 0098)
    let q = inp.base_price.clone();
    let ones = Mat::filled(n_p, n_g, 1.0);
    let m = Model::physical(inp)?;
    let sales = setup.sales_data();
    let mut lw: Option<Mat> = start.cloned();
    let mut rebate = vec![0.0; n_c];
    let mut change = f64::NAN;
    let (mut tols, mut sweeps) = (vec![], vec![]);
    // weights inverted at prices 1 would let every cost in q, another class's distance cost
    // included, move households off the data's final demand shares
    let mut weights = match &inp.calibrated_weights {
        Some(w) => w.clone(),
        None => inp.pigl_weights_at(&q)?,
    };
    let mut y_local = setup.local_start()?;
    let mut ras_start: Option<Vec<f64>> = None;
    let mut history: Vec<(usize, [f64; 3])> = Vec::new();
    // Anderson mixing of the passes' fixed point, as the calibration has it: plain passes contract
    // a few percent each on the pack (RFC 0355 D4). Prices are fixed, so q drops out of the mix.
    let mut state = State {
        n_p,
        n_c,
        traded: traded.clone(),
        sigma: inp.within_sigma(),
        rebate_unit: 0.0,
        scale_unit: block_unit(&weights.scale),
        level: q.clone(),
        split: weights.gov.rows > 0,
    };
    let (mut zs, mut fs): (Vec<Vec<f64>>, Vec<Vec<f64>>) = (Vec::new(), Vec::new());
    for _ in 0..limits.max_passes {
        let v = setup.settle(&rebate, &q, &weights, &y_local, limits.max_local)?;
        y_local = (0..v.len())
            .map(|e| if setup.traded_e[e] { 0.0 } else { v[e] })
            .collect();
        let hh = setup.households(&v, &rebate, &q, &weights);
        let spend_int = setup.input_spending(&v);
        let spend = Mat::from_fn(n_p, n_g, |p, g| {
            if traded[g] {
                hh.spend_hh[(p, g)] + spend_int[(p, g)]
            } else {
                0.0
            }
        });
        // stage 2 at this spending: who pays which tariff follows the solved origin prices, not
        // posted prices 1, where imports and so duties are several times the calibrated ones
        let tol = if change.is_finite() {
            inner_tol(change)
        } else {
            INNER_TOL_MAX
        };
        let scaling = sinkhorn_plateau(
            &m,
            &spend,
            &sales,
            lw.as_ref(),
            limits.max_sweeps,
            tol,
            limits.newton,
        )?;
        tols.push(tol);
        sweeps.push(scaling.sweeps);
        let l = &scaling.log_weight;
        let price = Mat::from_fn(n_p, n_g, |p, g| {
            if traded[g] && inp.active[p][g] {
                (-l[(p, g)] / inp.theta[g]).exp()
            } else {
                1.0
            }
        });
        let duty = m.flows(&price, &ones, &m.sourcing(&price)).tariff;
        lw = Some(scaling.log_weight);
        let duty_bill = Mat::from_fn(n_p, n_g, |p, g| duty[(p, g)] * spend[(p, g)]).row_sums();
        let rebate_new = bincount(&inp.province_country, duty_bill, n_c);
        let weights_new = if inp.calibrated_weights.is_some() {
            weights.clone()
        } else {
            let (w, ras) =
                setup.demand_weights(&hh, &spend_int, &duty, &q, ras_start.as_deref())?;
            ras_start = Some(ras.b);
            w
        };
        let parts = [
            relative(&rebate_new, &rebate),
            relative(&weights_new.scale, &weights.scale),
            relative(&weights_new.omega.data, &weights.omega.data),
        ];
        change = py_max(parts);
        if change <= PASS_TOL && tol == SINKHORN_TOL {
            return Ok(DataState {
                spend,
                sales,
                log_weight: lw.expect("set by this pass"),
                tols,
                sweeps,
            });
        }
        history.push((scaling.sweeps, parts));
        if state.rebate_unit == 0.0 {
            state.rebate_unit = block_unit(&rebate_new);
        }
        let z = state.pack(&q, &rebate, &weights);
        let fz: Vec<f64> = state
            .pack(&q, &rebate_new, &weights_new)
            .iter()
            .zip(&z)
            .map(|(f, z)| f - z)
            .collect();
        if zs.len() > ANDERSON_MEMORY {
            zs.remove(0);
            fs.remove(0);
        }
        zs.push(z);
        fs.push(fz.clone());
        if fs.len() > 1 {
            let (dz, df) = (diffs(&zs), diffs(&fs));
            let gamma = lstsq(&df, &fz)?;
            let f = state.pack(&q, &rebate_new, &weights_new);
            (_, rebate, weights) = state.unpack(&mix(&f, &dz, &df, &gamma));
        } else {
            (rebate, weights) = (rebate_new, weights_new);
        }
    }
    // the last passes' sweeps and change of rebates, weights' scale and omega: shrinking or cycling
    let tail = history
        .iter()
        .rev()
        .take(6)
        .rev()
        .map(|(sw, c)| format!("{sw} sweeps [{}, {}, {}]", sci(c[0]), sci(c[1]), sci(c[2])))
        .collect::<Vec<_>>()
        .join("; ");
    Err(format!(
        "the data state's rebates and weights did not settle in {} passes; last passes: {tail}",
        limits.max_passes
    )
    .into())
}

/// The steady state of ADR 0089 (module documentation) at natural rates `u_star` (C,).
/// `progress` gets one line per pass.
pub fn calibrate(
    inp: &Inputs,
    u_star: &[f64],
    progress: &mut dyn FnMut(&str),
) -> Result<Steady, CalibrationError> {
    calibrate_with(inp, u_star, Limits::default(), progress)
}

/// [`calibrate`] with explicit iteration caps, from the buyer prices of the data state.
pub fn calibrate_with(
    inp: &Inputs,
    u_star: &[f64],
    limits: Limits,
    progress: &mut dyn FnMut(&str),
) -> Result<Steady, CalibrationError> {
    // traded goods at their base buyer prices, local goods at p_c (ADR 0098)
    let start = inp.base_price.clone();
    calibrate_from(inp, u_star, limits, &start, progress)
}

/// [`calibrate_with`] from buyer prices `start` (P, G) in place of the data state's: the passes
/// begin at these q (local goods' are read as given). The fixed point does not depend on the
/// start where the calibration is unique (ADR 0106, `calibration_unique_from_eight_starts`).
pub fn calibrate_from(
    inp: &Inputs,
    u_star: &[f64],
    limits: Limits,
    start: &Mat,
    progress: &mut dyn FnMut(&str),
) -> Result<Steady, CalibrationError> {
    let t0 = Instant::now();
    if !inp.trends.is_zero() {
        return Err(
            "nonzero trends (ADR 0243) need the moving-reference stage 5, not built".into(),
        );
    }
    if inp.base_price.data.iter().any(|p| !p.is_finite()) {
        return Err("a traded good is unreachable at some province".into());
    }
    if (start.rows, start.cols) != (inp.n_provinces(), inp.n_goods())
        || start.data.iter().any(|&p| !(p.is_finite() && p > 0.0))
    {
        return Err("start prices must be positive and finite, one per province and good".into());
    }
    let coverage = inp
        .coverage
        .as_ref()
        .ok_or("the inputs carry no coverage")?;
    // the block map at the inputs' P02, theta and storage parameters (ADR 0091), the rest at
    // the defaults; the structural digest pins the storage parameters to the calibration's.
    // Theta reaches the limits through the money-anchored rule's own gain (ADR 0575): a fitted
    // pack runs at its fitted good-2 theta, so the stored limits are measured there (#1051)
    let default = TradeParams::default();
    let per_good = |v: &[f64], fallback: &[f64]| -> Vec<f64> {
        (0..fallback.len())
            .map(|g| v.get(g).copied().unwrap_or(fallback[g]))
            .collect()
    };
    let st = &inp.storage;
    let zero = vec![0.0; default.goods.n()];
    let trade = TradeParams {
        // P01 times P150 as exported, which is P01 at the run's P150 of 1; local goods have none
        theta: (0..default.goods.n())
            .map(|g| match inp.theta.get(g) {
                Some(&t) if t > 0.0 => t,
                _ => default.theta[g],
            })
            .collect(),
        coverage: per_good(coverage, &zero),
        storage_loss: per_good(&inp.storage_loss, &zero),
        storage_cost: per_good(&st.cost, &default.storage_cost),
        speculation: per_good(&st.speculation, &default.speculation),
        convenience: per_good(&st.convenience, &default.convenience),
        // inputs built without storage parameters keep the defaults
        storage_gain: if st.speculation.is_empty() {
            default.storage_gain
        } else {
            st.gain
        },
        // the block limits under the storage switch of an export made under it (RFC 0419 D7)
        re_storage: st.re.as_ref().map(|(sigma, normal_gain)| ReStorage {
            sigma: sigma.clone(),
            normal_gain: *normal_gain,
        }),
        ..default
    };
    trade.check_storage()?;
    let m = Model::physical(inp)?;
    let (n_p, n_g, n_c) = (inp.n_provinces(), inp.n_goods(), inp.n_countries());
    let (ep, eg) = (&inp.ent_province, &inp.ent_good);
    let n_e = eg.len();
    let traded = &inp.traded;
    let traded_e: Vec<bool> = eg.iter().map(|&g| traded[g]).collect();
    let setup = Setup::new(inp)?;
    let (a_e, a_va) = (setup.a_e.clone(), setup.a_va.clone());
    let c = &inp.province_country;
    let kp = &inp.pop_province;
    let sigma_within = inp.within_sigma();
    let omega_total = inp.omega.row_sums();
    let om = Mat::from_fn(n_c, n_g, |k, g| inp.omega[(k, g)] / omega_total[k]);
    let sales_data = setup.sales_data();
    let origin = |p: usize, g: usize| inp.active[p][g] && traded[g];
    let theta: Vec<f64> = (0..n_g)
        .map(|g| if traded[g] { inp.theta[g] } else { 1.0 })
        .collect();
    // local goods stay at their country's price level p_c (ADR 0098)
    let local_price = inp.data_state_price();

    let mut q = start.clone();
    let mut rebate = vec![0.0; n_c];
    let mut ras_start: Option<Vec<f64>> = None;
    let mut balanced = None;
    let mut y_local = setup.local_start()?;
    let mut weights = inp.pigl_weights()?;
    let mut state = State {
        n_p,
        n_c,
        traded: traded.clone(),
        sigma: sigma_within.clone(),
        rebate_unit: 0.0,
        scale_unit: block_unit(&weights.scale),
        level: local_price.clone(),
        split: weights.gov.rows > 0,
    };
    let mut lw: Option<Mat> = None;
    let mut history: Vec<Pass> = Vec::new();
    let (mut zs, mut fs): (Vec<Vec<f64>>, Vec<Vec<f64>>) = (Vec::new(), Vec::new());
    let mut best_change = f64::INFINITY;
    let ones = Mat::filled(n_p, n_g, 1.0);
    let mut settled = None;
    let mut change = f64::NAN;
    for passes in 1..=limits.max_passes {
        let v = setup.settle(&rebate, &q, &weights, &y_local, limits.max_local)?;
        y_local = (0..n_e)
            .map(|e| if traded_e[e] { 0.0 } else { v[e] })
            .collect();
        let hh = setup.households(&v, &rebate, &q, &weights);
        let spend_int = setup.input_spending(&v);
        let spend = Mat::from_fn(n_p, n_g, |p, g| {
            if traded[g] {
                hh.spend_hh[(p, g)] + spend_int[(p, g)]
            } else {
                0.0
            }
        });

        // the scaling need only be as exact as the pass it feeds is settled
        let tol = if change.is_finite() {
            inner_tol(change)
        } else {
            SINKHORN_TOL
        };
        let scaling = sinkhorn_with(
            &m,
            &spend,
            &sales_data,
            lw.as_ref(),
            limits.max_sweeps,
            Stop { tol, plateau: None },
            limits.accel,
            limits.newton,
        )?;
        let log_weight = scaling.log_weight.clone();
        let mut top = vec![f64::NEG_INFINITY; n_g];
        for p in 0..n_p {
            for (g, t) in top.iter_mut().enumerate() {
                let x = if origin(p, g) {
                    log_weight[(p, g)]
                } else {
                    f64::NEG_INFINITY
                };
                *t = np_max(*t, x);
            }
        }
        let raw = Mat::from_fn(n_p, n_g, |p, g| {
            if !traded[g] {
                local_price[(p, g)]
            } else if origin(p, g) {
                (-(log_weight[(p, g)] - top[g]) / theta[g]).exp()
            } else {
                0.0
            }
        });
        let index_weights = Mat::from_fn(n_p, n_g, |p, g| om[(c[p], g)] * hh.base[p]);
        let raw_index = m.sourcing(&raw).index;
        let (mut mass, mut level) = (vec![0.0; n_g], vec![0.0; n_g]);
        for p in 0..n_p {
            for g in 0..n_g {
                let index = if traded[g] { raw_index[(p, g)] } else { 1.0 };
                mass[g] += index_weights[(p, g)];
                level[g] += index_weights[(p, g)] * index;
            }
        }
        // Each traded good's part of the index is 1, so the index over traded goods is 1 (local
        // goods keep p_c, ADR 0098). A good without final demand has no weight in the index:
        // its price level stays as solved.
        let level: Vec<f64> = (0..n_g)
            .map(|g| divide_where(level[g], mass[g], mass[g] > 0.0, 1.0))
            .collect();
        let price = Mat::from_fn(n_p, n_g, |p, g| {
            raw[(p, g)] / if traded[g] { level[g] } else { 1.0 }
        });
        let src = m.sourcing(&price);
        let q_new = Mat::from_fn(n_p, n_g, |p, g| {
            if traded[g] {
                src.index[(p, g)]
            } else {
                local_price[(p, g)]
            }
        });
        let duty = m.flows(&price, &ones, &src).tariff;
        let duty_bill = Mat::from_fn(n_p, n_g, |p, g| duty[(p, g)] * spend[(p, g)]).row_sums();
        let rebate_new = bincount(c, duty_bill, n_c);
        let (weights_new, ras) =
            setup.demand_weights(&hh, &spend_int, &duty, &q, ras_start.as_deref())?;
        ras_start = Some(ras.b.clone());

        change = py_max([
            relative(&rebate_new, &rebate),
            relative(&q_new.data, &q.data),
            relative(&weights_new.scale, &weights.scale),
            relative(&weights_new.omega.data, &weights.omega.data),
            if state.split {
                relative(&weights_new.gov.data, &weights.gov.data)
                    .max(relative(&weights_new.inv.data, &weights.inv.data))
            } else {
                0.0
            },
        ]);
        let parts = [
            ("rebate", worst_cell(&rebate_new, &rebate), 1),
            ("price", worst_cell(&q_new.data, &q.data), n_g),
            (
                "pigl scale",
                worst_cell(&weights_new.scale, &weights.scale),
                1,
            ),
            (
                "pigl omega",
                worst_cell(&weights_new.omega.data, &weights.omega.data),
                weights.omega.cols,
            ),
        ];
        let (name, (_, cell), width) = parts
            .iter()
            .fold(parts[0], |m, x| if x.1.0 > m.1.0 { *x } else { m });
        let at = if width > 1 {
            format!("row {} good {}", cell / width, cell % width)
        } else {
            format!("index {cell}")
        };
        history.push(Pass {
            pass: passes,
            change,
            sweeps: scaling.sweeps,
            sinkhorn_residual: scaling.residual,
            column_factor: ras.column_factor.clone(),
        });
        let (lo, hi) = ras
            .column_factor
            .iter()
            .fold((f64::INFINITY, 0.0f64), |(lo, hi), &f| {
                (lo.min(f), hi.max(f))
            });
        progress(&format!(
            "pass {passes}: change {}, sinkhorn {} sweeps, residual {}, ras factors {lo:.3} to {hi:.3}, \
             moves most: {name} {at}",
            sci(change),
            scaling.sweeps,
            sci(scaling.residual)
        ));
        lw = Some(log_weight);
        if change <= PASS_TOL {
            (rebate, q, weights) = (rebate_new, q_new, weights_new);
            settled = Some((passes, price, src, top));
            balanced = Some((ras, scaling.r));
            break;
        }
        // Anderson mixing of the passes' fixed point (prices, rebates, r and the PIGL weights).
        if state.rebate_unit == 0.0 {
            state.rebate_unit = block_unit(&rebate_new);
        }
        let z = state.pack(&q, &rebate, &weights);
        let f = state.pack(&q_new, &rebate_new, &weights_new);
        let fz: Vec<f64> = f.iter().zip(&z).map(|(f, z)| f - z).collect();
        if limits
            .outer_restart
            .is_some_and(|k| change > k * best_change)
        {
            zs.clear();
            fs.clear();
        }
        best_change = best_change.min(change);
        if zs.len() > ANDERSON_MEMORY {
            zs.remove(0);
            fs.remove(0);
        }
        zs.push(z);
        fs.push(fz.clone());
        if fs.len() > 1 {
            let (dz, df) = (diffs(&zs), diffs(&fs));
            let gamma = lstsq(&df, &fz)?;
            (q, rebate, weights) = state.unpack(&mix(&f, &dz, &df, &gamma));
        } else {
            (rebate, q, weights) = (rebate_new, q_new, weights_new);
        }
    }
    let Some((passes, price, src, top)) = settled else {
        return Err(CalibrationError::NotSettled {
            passes: limits.max_passes,
            change,
        });
    };
    let lw = lw.expect("a pass ran");
    let (ras, r) = balanced.expect("the settled pass balanced");
    if let Some(&g) = ras.held.first() {
        return Err(format!(
            "final demand balance: at the settled passes good {g} has final demand but its world \
             sales do not exceed its intermediate use"
        )
        .into());
    }

    let v = setup.settle(&rebate, &q, &weights, &y_local, limits.max_local)?;
    let va0: Vec<f64> = a_va.iter().zip(&v).map(|(a, v)| a * v).collect();
    let hh = setup.households(&v, &rebate, &q, &weights);
    let mut spend_int = setup.input_spending(&v);
    for p in 0..n_p {
        for g in (0..n_g).filter(|&g| !traded[g]) {
            spend_int[(p, g)] = 0.0;
        }
    }

    let own: Vec<f64> = (0..n_e)
        .map(|e| {
            if traded_e[e] {
                price[(ep[e], eg[e])]
            } else {
                local_price[(ep[e], eg[e])]
            }
        })
        .collect();
    let output: Vec<f64> = v.iter().zip(&own).map(|(v, o)| v / o).collect();
    let s_l = &setup.s_l;
    let bill = bincount(ep, s_l.iter().zip(&va0).map(|(s, va)| s * va), n_p);
    let w0: Vec<f64> = (0..n_p)
        .map(|p| bill[p] / ((1.0 - u_star[c[p]]) * inp.labour_supply[p]))
        .collect();
    let mask = |g: usize| if traded[g] { 1.0 } else { 0.0 };
    let arrive: Vec<Mat> = arrivals(&m, &src)
        .into_iter()
        .map(|a| Mat::from_fn(n_p, n_g, |p, g| a[(p, g)] * mask(g)))
        .collect();
    let mut alpha = arrive[0].clone();
    let mut timed = Mat::from_fn(n_p, n_g, |p, g| 0.0 * arrive[0][(p, g)]);
    for (slot, a) in arrive.iter().enumerate().skip(1) {
        for i in 0..alpha.data.len() {
            alpha.data[i] += a.data[i];
            timed.data[i] += slot as f64 * a.data[i];
        }
    }
    let lead = Mat::from_fn(n_p, n_g, |p, g| {
        divide_where(timed[(p, g)], alpha[(p, g)], alpha[(p, g)] > 0.0, 0.0)
    });
    let mut supply = Mat::zeros(n_p, n_g);
    for e in 0..n_e {
        supply[(ep[e], eg[e])] += output[e];
    }
    let orders_of = |spend: &Mat| {
        let o = m.flows(&price, spend, &src).orders;
        Mat::from_fn(n_p, n_g, |p, g| o[(p, g)] * mask(g))
    };
    let orders = [orders_of(&spend_int), orders_of(&hh.spend_hh)];
    let spend_traded = Mat::from_fn(n_p, n_g, |p, g| {
        if traded[g] {
            spend_int[(p, g)] + hh.spend_hh[(p, g)]
        } else {
            0.0
        }
    });
    let demand_elasticity = elasticity::demand(&m, &src, &spend_traded);
    let supply_elasticity = elasticity::supply(inp, s_l, &a_va)?;
    let ent_spend = Mat::from_fn(
        n_e,
        n_g,
        |e, g| {
            if traded[g] { a_e[(e, g)] * v[e] } else { 0.0 }
        },
    );
    let min_log10_relative_weight = (0..n_g)
        .map(|g| {
            traded[g].then(|| {
                let low = (0..n_p).fold(f64::INFINITY, |lo, p| {
                    let x = if origin(p, g) {
                        lw[(p, g)] - top[g]
                    } else {
                        f64::INFINITY
                    };
                    np_min(lo, x)
                });
                low / LN_10
            })
        })
        .collect();
    let info = Info {
        column_factor: ras.column_factor.clone(),
        balance_residual: (0..n_g)
            .map(|g| if traded[g] { r[g] - 1.0 } else { 0.0 })
            .collect(),
        balance_mu: ras.mu - 1.0,
        passes,
        pass_history: history,
        min_log10_relative_weight,
        seconds: t0.elapsed().as_secs_f64(),
    };
    let coef = Mat::from_fn(n_e, n_g, |e, k| a_e[(e, k)] * own[e] / q[(ep[e], k)]);
    let l0 = (0..n_e).map(|e| s_l[e] * va0[e] / w0[ep[e]]).collect();
    let pop_wage: Vec<f64> = (0..kp.len())
        .map(|k| setup.wage_share[k] * bill[kp[k]])
        .collect();
    let pop_transfer = (0..kp.len())
        .map(|k| hh.spending[k] - hh.income[k])
        .collect();
    let pop_pipeline = in_flight(&arrive, &hh.pop_spend, kp);
    let ent_pipeline = in_flight(&arrive, &ent_spend, ep);
    let mut steady = Steady {
        u_star: u_star.to_vec(),
        column_factor: ras.column_factor,
        price: Mat::from_fn(n_p, n_g, |p, g| {
            if origin(p, g) || !traded[g] {
                price[(p, g)]
            } else {
                0.0
            }
        }),
        gamma: Mat::from_fn(n_p, n_g, |p, g| {
            let (q, ces) = (src.index[(p, g)], src.ces[(p, g)]);
            if traded[g] && q.is_finite() && ces.is_finite() {
                q / ces
            } else {
                1.0
            }
        }),
        consumer: q,
        lead,
        demand_elasticity,
        supply_elasticity,
        block_limit: [
            Mat::filled(n_p, n_g, f64::INFINITY),
            Mat::filled(n_p, n_g, f64::INFINITY),
        ],
        anchored_block_limit: [
            Mat::filled(n_p, n_g, f64::INFINITY),
            Mat::filled(n_p, n_g, f64::INFINITY),
        ],
        good_block_limit: [
            Mat::filled(n_p, n_g, f64::INFINITY),
            Mat::filled(n_p, n_g, f64::INFINITY),
        ],
        nominal_block_limit: [
            Mat::filled(n_p, n_g, f64::INFINITY),
            Mat::filled(n_p, n_g, f64::INFINITY),
        ],
        stock_limit: std::array::from_fn(|_| {
            std::array::from_fn(|_| Mat::filled(n_p, n_g, f64::INFINITY))
        }),
        blocks: vec![],
        arrive,
        weights,
        rebate,
        value: v,
        output,
        coef,
        a_va,
        a: own.iter().map(|o| 1.0 / o).collect(),
        va0,
        l0,
        w0,
        ent_spend,
        pop_income: hh.income,
        pop_wage,
        pop_transfer,
        pop_spend: hh.pop_spend,
        spend_hh: hh.spend_hh,
        spend_int,
        supply,
        orders,
        coverage: (0..n_g)
            .map(|g| if traded[g] { coverage[g] } else { 0.0 })
            .collect(),
        spoilage: setup.spoilage.clone(),
        pop_pipeline,
        ent_pipeline,
        info,
    };
    // the limits at the calibration's parameters, from the blocks a run measures its own from
    // (ADRs 0267, 0574, 0575, 0591, 0597)
    steady.blocks = block::maps(&m, &src, &steady, s_l, &trade);
    let limits = block::CalibratedLimits::measure(&m, &steady, &steady.blocks, &trade)?;
    steady.block_limit = limits.block;
    steady.anchored_block_limit = limits.anchored;
    steady.good_block_limit = limits.good;
    steady.nominal_block_limit = limits.nominal;
    steady.stock_limit = limits.stock;
    Ok(steady)
}

/// (buyers * G) rows of SLOTS: goods in flight at the start of a tick for buyers spending
/// `spend` (buyers, G) per month at `province`: j ticks ahead, one month of the shipments of
/// every arrival slot j or later.
pub fn in_flight(arrive: &[Mat], spend: &Mat, province: &[usize]) -> Vec<[f64; SLOTS]> {
    let mut out = Vec::with_capacity(spend.rows * spend.cols);
    for (b, &p) in province.iter().enumerate() {
        for g in 0..spend.cols {
            let mut row = [0.0; SLOTS];
            let mut acc = 0.0;
            for j in (0..SLOTS).rev() {
                let n = arrive[1 + j][(p, g)] * spend[(b, g)];
                acc = if j == SLOTS - 1 { n } else { acc + n };
                row[j] = acc;
            }
            out.push(row);
        }
    }
    out
}

/// The reference model's inputs at the calibrated point: A, VA0, L0, w0, the coefficients,
/// a_VA, the PIGL weights and the natural rates of `s` (labour clears at (1 - u*) L^s).
pub fn reference_inputs(inp: &Inputs, s: &Steady) -> Inputs {
    let mut out = inp.clone();
    out.ent_a.clone_from(&s.a);
    out.ent_va0.clone_from(&s.va0);
    out.ent_l0.clone_from(&s.l0);
    out.w0.clone_from(&s.w0);
    out.u_star.clone_from(&s.u_star);
    out.calibrated_coef = Some(s.coef.clone());
    out.calibrated_a_va = Some(s.a_va.clone());
    out.calibrated_weights = Some(s.weights.clone());
    out.gamma = Some(s.gamma.clone());
    out
}

/// x of the reference model: ln p of the active cells, ln w0.
pub fn reference_point(inp: &Inputs, s: &Steady) -> Vec<f64> {
    let mut x: Vec<f64> = inp
        .active_cells()
        .iter()
        .map(|&i| s.price.data[i].ln())
        .collect();
    x.extend(s.w0.iter().map(|w| w.ln()));
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The export the reference model reads is the one the simulator writes (the reference
    /// crate does not depend on econ, so the two constants are checked here).
    #[test]
    fn export_format_matches_the_reference_reader() {
        assert_eq!(
            ceteris_econ::export::EXPORT_FORMAT,
            ceteris_reference::io::EXPORT_FORMAT
        );
    }

    #[test]
    fn sci_matches_python_format() {
        for (x, want) in [
            (1.0, "1.000e+00"),
            (0.38041, "3.804e-01"),
            (9.5917e-14, "9.592e-14"),
            (1234.5, "1.234e+03"),
            (1e100, "1.000e+100"),
            (0.0, "0.000e+00"),
            (f64::NAN, "nan"),
            (f64::INFINITY, "inf"),
        ] {
            assert_eq!(sci(x), want, "{x}");
        }
    }

    /// The mixing state holds rebates and PIGL scales relative to their block's unit, the other
    /// blocks as they are, and unpacks back to the same values.
    #[test]
    fn state_packs_rebates_and_scales_relative_to_their_unit() {
        let state = State {
            n_p: 2,
            n_c: 2,
            traded: vec![true, false],
            sigma: vec![0.1, 0.2],
            rebate_unit: 4e9,
            scale_unit: 2.5,
            level: Mat::from_fn(2, 2, |p, g| if g == 0 { 1.0 } else { 1.0 + 0.3 * p as f64 }),
            split: true,
        };
        // the local good keeps its price level (ADR 0098), which the state does not carry
        let q = Mat::from_fn(2, 2, |p, g| {
            if g == 0 {
                1.5 + p as f64
            } else {
                1.0 + 0.3 * p as f64
            }
        });
        let rebate = vec![1e9, 4e9];
        let w = Weights {
            scale: vec![2.5, 0.5],
            omega: Mat::from_fn(2, N_CATEGORIES, |c, j| 0.1 * (c + j) as f64),
            within: Mat::from_fn(2, 2, |c, g| 0.3 + 0.1 * (c + g) as f64),
            sigma: state.sigma.clone(),
            gov: Mat::from_fn(2, 2, |c, g| 0.01 * (1 + c + g) as f64),
            inv: Mat::from_fn(2, 2, |c, g| 0.02 * (1 + c + g) as f64),
        };
        let z = state.pack(&q, &rebate, &w);
        assert_eq!(&z[..2], &[1.5f64.ln(), 2.5f64.ln()]);
        assert_eq!(&z[2..4], &[0.25, 1.0]);
        assert_eq!(&z[4..6], &[1.0, 0.2]);
        let (q2, rebate2, w2) = state.unpack(&z);
        let close = |a: &[f64], b: &[f64]| {
            a.iter()
                .zip(b)
                .all(|(x, y)| (x - y).abs() <= 1e-15 * y.abs())
        };
        assert!(close(&q2.data, &q.data) && close(&rebate2, &rebate));
        assert!(close(&w2.scale, &w.scale));
        assert_eq!(
            (w2.omega.data, w2.within.data, w2.gov, w2.inv),
            (w.omega.data, w.within.data, w.gov, w.inv)
        );
        assert_eq!(block_unit(&[0.0, 0.0]), 1.0);
        assert_eq!(block_unit(&[-3.0, 2.0]), 3.0);
    }

    #[test]
    fn solve_lu_pivots() {
        let mut a = vec![0.0, 2.0, 1.0, 1.0, 1.0, 0.0, 3.0, 0.0, 1.0];
        let mut b = vec![3.0, 2.0, 4.0];
        solve_lu(&mut a, 3, &mut b).unwrap();
        for (got, want) in b.iter().zip([1.0, 1.0, 1.0]) {
            assert!((got - want).abs() < 1e-15, "{b:?}");
        }
        let mut singular = vec![1.0, 2.0, 2.0, 4.0];
        assert!(solve_lu(&mut singular, 2, &mut [1.0, 1.0]).is_none());
    }
}
