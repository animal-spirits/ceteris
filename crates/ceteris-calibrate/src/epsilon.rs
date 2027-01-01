//! The dark distance cost on the crossings (ADR 0272, P158 epsilon): every crossing of good g
//! between countries A and B takes an iceberg factor `ln D = (epsilon / theta_g) (ln d_AB - ln
//! d_0c)` for its theta class c (d_0c the class's smallest linked distance, ADR 0412), and epsilon is found by Brent's method so that the model's
//! pooled PPML distance coefficient on distw equals the data's, each trial with the border
//! friction nu refitted to the ICIO shares ([`border::fit_border_nu`]).
//!
//! The model's coefficient is read at the data state: stage 2 at the stage 1 spending of
//! [`steady::data_state_spending`], where the border fit itself is evaluated, not at the
//! default run's last ticks that H2 reads.

use std::collections::BTreeMap;
use std::path::Path;

use ceteris_econ::EconInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_pack::econ::goods::Goods;
use ceteris_pack::read::natural_earth::{ADMIN0, IsoCodes, read_codes};
use ceteris_pack::read::tariffs::{GRAVITY, read_distances};
use ceteris_reference::io::Inputs;
use ceteris_reference::ppml;

use crate::fit_cache::{Steps, TrialCache, fit_of, fit_values};
use crate::gravity::baci_flows;
use crate::json::Json;
use crate::run_log::{RunLog, trial_json};
use crate::write::Table;

use crate::border::{self, Brent, Fit};
use crate::steady::{CalibrationError, ClassMismatch, Limits};
use ceteris_econ_io::PackInputs;

/// The bracket of epsilon searched; ADR 0272 expects about 0.35.
pub const EPSILON_MAX: f64 = 2.0;
/// Brent ends when the bracket is this narrow in epsilon.
pub const EPSILON_TOL: f64 = 1e-3;

/// Brent's bracket on a class's epsilon scale ends this narrow, within this many rounds.
const SCALE_TOL: f64 = 1e-6;
/// Good fitted for its own theta jointly with epsilon (RFC 0355 D3): coal and other mining.
pub const THETA_GOOD: usize = 2;
/// The band theta of [`THETA_GOOD`] is searched in: the Mining estimate 13.53 plus or minus two
/// s.e. (3.67, ADR 0023).
pub const THETA_BAND: (f64, f64) = (6.2, 20.9);
/// theta_2 moves less than this between refits: settled.
const THETA_SETTLE: f64 = 1e-4;

/// Whether a fit's theta_2 `fitted` is the inputs' `inputs` to within the fit's own settling,
/// so a calibration at the inputs' theta_2 is the one the fit made.
pub fn theta_matches(fitted: f64, inputs: f64) -> bool {
    (fitted - inputs).abs() <= THETA_SETTLE
}
const THETA_TOL: f64 = 1e-6;
const THETA_ROUNDS: usize = 100;
/// Half-width of the first bracket of the theta search around the theta it starts from, and by
/// how much it widens where the root lies outside.
const THETA_WARM: f64 = 0.1;
const THETA_WIDEN: f64 = 4.0;
/// The residual read at a theta whose Sinkhorn has no balanced scaling: far below any share miss.
const UNBALANCED_RESIDUAL: f64 = -1.0;
const SCALE_ROUNDS: usize = 100;
/// A residual at scale 1 this small counts as the target met there.
const SCALE_FLAT: f64 = 1e-9;
/// A root search whose residual at an end of its bracket is within this share of its target
/// counts as met at that end, not as a target outside the model's (#917). Six significant
/// digits: the shares and coefficients the fit matches are data whose mirror statistics
/// disagree at the percent level, and the chain that computes the model's side carries noise
/// near 1e-8 of the target (the flagship of 2026-12-01 stopped on a class 3 miss of 1.2e-8).
pub const MET_REL: f64 = 1e-6;

/// Whether residual `f` is within [`MET_REL`] of `target`.
fn met(f: f64, target: f64) -> bool {
    f.abs() <= MET_REL * target.abs()
}
/// Half-width of the first bracket of a class's s_c around the scale it starts from, and by how
/// much it widens where the root lies outside (RFC 0688).
const SCALE_WARM: f64 = 0.05;
const SCALE_WIDEN: f64 = 4.0;
/// A group of a scaled class whose nu is at most this counts as pinned at 0.
const PIN_NU: f64 = 1e-6;
/// Refits of nu and s_c against each other before the trial gives up.
const SCALE_PASSES: usize = 10;
/// The top of the bracket a class's s_c is fitted in to its own distance coefficient (ADR 0415);
/// the d5e2 study puts class 0 at about 1.42 (estimate).
pub const SCALE_MAX: f64 = 4.0;
/// Half-width in s_c of the band the settled class fit's root must lie in at the returned nu
/// ([`class_fit_met`], #1256). It is the sum of what the solvers leave between the point the
/// class's root was solved at and the point the trial is returned at, in units of s_c: the
/// root's own resolution, [`SCALE_TOL`] (Brent's bracket in [`held_root`] and
/// [`reduced_root`], the last step of [`joint_newton`]), and the settling of
/// [`fit_class_scales`], which settles once no class's s_c moved more than 10 [`SCALE_TOL`] in a
/// pass: the class's root used the border fit's nu at the scales that pass began with, the trial
/// is returned with the border fit's nu at the scales it left, so each of the
/// [`border::N_CLASSES`] scales lies within 10 [`SCALE_TOL`] between the two points. That is 1 + 10 [`border::N_CLASSES`] = 51
/// [`SCALE_TOL`] when a unit of another class's s_c, and the nu that follow it along the shares,
/// move the coefficient no more than a unit of the class's own; doubled and rounded, 100. A nu
/// that does not follow the scales (a group met on its share's floor at a shifted target, #1212)
/// is not in the sum: that is the mismatch the check names.
const CLASS_FIT_BAND: f64 = 100.0 * SCALE_TOL;

/// The regression sample of the gravity coefficient: ordered country pairs `a != b` with a
/// finite positive distw and finite contiguity, in row-major order of `n_countries` squared.
#[derive(Clone, Debug)]
pub struct Gravity {
    n: usize,
    exporter: Vec<usize>,
    importer: Vec<usize>,
    ln_distw: Vec<f64>,
    contig: Vec<f64>,
}

impl Gravity {
    /// `distw` and `contig` row-major `n` squared, absent pairs NaN.
    pub fn new(n: usize, distw: &[f64], contig: &[f64]) -> Self {
        let mut g = Self {
            n,
            exporter: vec![],
            importer: vec![],
            ln_distw: vec![],
            contig: vec![],
        };
        for k in (0..n * n).filter(|&k| k / n != k % n) {
            if distw[k].is_finite() && distw[k] > 0.0 && contig[k].is_finite() {
                g.exporter.push(k / n);
                g.importer.push(k % n);
                g.ln_distw.push(libm::log(distw[k]));
                g.contig.push(contig[k]);
            }
        }
        g
    }

    /// ln distw row-major `n` squared, NaN where the pair is not in the sample.
    pub fn ln_distw_matrix(&self) -> Vec<f64> {
        let mut m = vec![f64::NAN; self.n * self.n];
        for ((&e, &i), &l) in self.exporter.iter().zip(&self.importer).zip(&self.ln_distw) {
            m[e * self.n + i] = l;
        }
        m
    }

    /// PPML of the pair values (row-major `n` squared, exporter first) on ln distw and contiguity
    /// with exporter and importer effects, zero flows kept: the distance coefficient and its
    /// Eicker-Huber-White standard error.
    pub fn coefficient(&self, pair_value: &[f64]) -> Result<(f64, f64), String> {
        let value: Vec<f64> = self
            .exporter
            .iter()
            .zip(&self.importer)
            .map(|(&e, &i)| pair_value[e * self.n + i])
            .collect();
        let r = ppml::fit_robust(
            &value,
            &self.exporter,
            &self.importer,
            &[("ln_distw", &self.ln_distw), ("contig", &self.contig)],
        )
        .map_err(|e| format!("distance coefficient: {e:?}"))?;
        Ok((r.coef[0], r.se[0]))
    }

    /// [`ppml::identification`] of the distance coefficient on `pair_value`: whether the flows a
    /// double resolves identify it (#1211).
    pub fn identification(&self, pair_value: &[f64]) -> Result<ppml::Identification, String> {
        let value: Vec<f64> = self
            .exporter
            .iter()
            .zip(&self.importer)
            .map(|(&e, &i)| pair_value[e * self.n + i])
            .collect();
        ppml::identification(
            &value,
            &self.exporter,
            &self.importer,
            &[("ln_distw", &self.ln_distw), ("contig", &self.contig)],
            0,
        )
        .map_err(|e| format!("distance coefficient's identification: {e:?}"))
    }

    /// [`Gravity::coefficient`] with the standard error clustered on the unordered country pair
    /// (ADR 0272 D4, RFC 0369 D4).
    pub fn clustered(&self, pair_value: &[f64]) -> Result<(f64, f64), String> {
        let value: Vec<f64> = self
            .exporter
            .iter()
            .zip(&self.importer)
            .map(|(&e, &i)| pair_value[e * self.n + i])
            .collect();
        let pair: Vec<usize> = self
            .exporter
            .iter()
            .zip(&self.importer)
            .map(|(&e, &i)| e.min(i) * self.n + e.max(i))
            .collect();
        let r = ppml::fit_clustered(
            &value,
            &self.exporter,
            &self.importer,
            &[("ln_distw", &self.ln_distw), ("contig", &self.contig)],
            &pair,
        )
        .map_err(|e| format!("distance coefficient, pair-clustered: {e:?}"))?;
        Ok((r.coef[0], r.se[0]))
    }
}

/// Where the pair of a crossing's gateways lies: countries of its row and column gateway.
fn pair_of(inp: &Inputs, j: usize) -> (usize, usize) {
    let c = &inp.crossing;
    (inp.gateway_country[c.row[j]], inp.gateway_country[c.col[j]])
}

/// `ln d_0` per theta class (ADR 0412): the smallest `ln_d` of a country pair that a crossing of
/// one of the class's goods links, so every such crossing has `D >= 1`; NaN without such a pair.
pub fn class_offsets(inp: &Inputs, theta_class: &[usize], ln_d: &[f64]) -> Vec<f64> {
    let n_c = inp.n_countries();
    let mut min = vec![f64::NAN; border::n_classes(theta_class)];
    for j in 0..inp.crossing.good.len() {
        let g = inp.crossing.good[j];
        if g < theta_class.len() && inp.crossing.k[j] > 0.0 {
            let (a, b) = pair_of(inp, j);
            let l = ln_d[a.min(b) * n_c + a.max(b)];
            let c = theta_class[g];
            if l.is_finite() {
                min[c] = min[c].min(l);
            }
        }
    }
    min
}

/// `ln D` of a crossing of good `g` between the countries of `pair`.
fn ln_factor(inp: &Inputs, epsilon: f64, ln_rel: f64, g: usize) -> f64 {
    if ln_rel.is_finite() {
        epsilon / inp.theta[g] * ln_rel
    } else {
        0.0
    }
}

/// The inputs with every crossing multiplied by the dark distance cost `D` at `epsilon`:
/// `ln_d0` and the epsilon scale `scale` (s_c, ADR 0375) per theta class, `ln_d` the country-pair
/// distance row-major; a crossing of class c sees epsilon `scale[c] * epsilon`. K scales by `D^-theta`,
/// the share arriving by `1 / D`, and the base prices and selection constants are recomputed. The
/// inputs must not carry a distance cost already.
pub fn at_epsilon(
    inp: &Inputs,
    theta_class: &[usize],
    ln_d: &[f64],
    ln_d0: &[f64],
    scale: &[f64],
    epsilon: f64,
) -> Result<Inputs, String> {
    let mut out = inp.clone();
    if epsilon == 0.0 {
        return Ok(out);
    }
    let n_c = inp.n_countries();
    let cro = &mut out.crossing;
    for j in 0..cro.good.len() {
        let g = cro.good[j];
        if g >= theta_class.len() {
            continue;
        }
        let (a, b) = (
            inp.gateway_country[cro.row[j]],
            inp.gateway_country[cro.col[j]],
        );
        let c = theta_class[g];
        let ln_dd = ln_factor(inp, scale[c] * epsilon, ln_d[a * n_c + b] - ln_d0[c], g);
        cro.k[j] *= libm::exp(-inp.theta[g] * ln_dd);
        cro.inv_loss[j] *= libm::exp(-ln_dd);
    }
    border::reprice(&mut out)?;
    Ok(out)
}

/// The inputs at the dark distance cost a calibration was solved at ([`at_epsilon`]).
pub fn at_distance(inp: &Inputs, d: &crate::write::Distance) -> Result<Inputs, String> {
    let n_traded = inp.traded.iter().filter(|&&t| t).count();
    at_epsilon(
        inp,
        &inp.theta_class[..n_traded],
        &d.ln_d,
        &d.ln_d0,
        &d.scale,
        d.epsilon,
    )
}

/// One theta class's held-out distance coefficient, model against data.
#[derive(Clone, Debug, PartialEq)]
pub struct ClassCheck {
    pub class: usize,
    pub model: f64,
    pub data: f64,
    pub data_se: f64,
    /// `|model - data| <= 2 data_se`.
    pub within: bool,
}

/// The fit at one epsilon.
#[derive(Clone, Debug)]
pub struct Trial {
    pub epsilon: f64,
    /// theta of [`THETA_GOOD`] as used (fitted when `Targets::theta_fit`).
    pub theta2: f64,
    pub fit: Fit,
    /// `ln d_0` per theta class ([`class_offsets`]).
    pub ln_d0: Vec<f64>,
    /// The epsilon scale s_c per theta class (ADR 0375): 1 unless the class's nu clamped at 0.
    pub scale: Vec<f64>,
    pub pooled: f64,
    pub classes: Vec<f64>,
    /// Per theta_2 root search of the trial, in order, the thetas whose probe had no balanced
    /// scaling and read as [`UNBALANCED_RESIDUAL`] (#1498).
    pub theta_surrogates: Vec<Vec<f64>>,
}

impl Trial {
    /// The classes whose `d_0` is their smallest linked distance: every class with a linked pair
    /// (ADR 0412). Written as `floored` in the fit's files.
    pub fn floored(&self) -> Vec<usize> {
        (0..self.ln_d0.len())
            .filter(|&c| self.ln_d0[c].is_finite())
            .collect()
    }
}

/// The fitted epsilon.
#[derive(Clone, Debug)]
pub struct EpsilonFit {
    pub trial: Trial,
    /// The data's pooled coefficient on distw.
    pub data_pooled: f64,
    pub held_out: Vec<ClassCheck>,
    /// Trials, one nu fit each.
    pub evaluations: usize,
    /// The data's coefficient is already met at epsilon 0, which is kept.
    pub at_zero: bool,
    /// The epsilons of the root search whose trial had too little distance cost, so read as the
    /// data's coefficient's magnitude (#1498).
    pub too_little_cost: Vec<f64>,
}

/// What the epsilon fit reads besides the inputs.
pub struct Targets<'a> {
    /// Fit theta of [`THETA_GOOD`] at each epsilon trial so its cross-border share at nu 0 meets
    /// its target (RFC 0355 D3).
    pub theta_fit: bool,
    /// The ICIO cross-border share per friction group of [`border::friction_groups`].
    pub nu_target: &'a [f64],
    pub icio: &'a [bool],
    /// The theta class of each traded good.
    pub theta_class: &'a [usize],
    /// The model's country-pair distance, row-major, natural log, NaN where absent.
    pub ln_d: &'a [f64],
    pub gravity: &'a Gravity,
    /// The data's 2000 trade by exporter, importer and traded good,
    /// `[(o * C + d) * theta_class.len() + g]` as `gravity::baci_flows`.
    pub data_flows: &'a [f64],
}

/// `r` with `what` prefixed to its error: a fit that fails after hours says which probe it was on.
fn within<T>(
    r: Result<T, CalibrationError>,
    what: impl FnOnce() -> String,
) -> Result<T, CalibrationError> {
    r.map_err(|e| match e {
        CalibrationError::Failed(m) => format!("{}: {m}", what()).into(),
        CalibrationError::Unbalanced(m) => CalibrationError::Unbalanced(format!("{}: {m}", what())),
        other => other,
    })
}

fn sums(values: &[f64], n_pairs: usize, stride: usize, goods: &[usize]) -> Vec<f64> {
    (0..n_pairs)
        .map(|k| goods.iter().map(|&g| values[k * stride + g]).sum())
        .collect()
}

/// The pooled miss of the groups `ks` of class `c` at `scale` and `nu`: the value they buy from
/// abroad less their target share of the total, over their total, then the target over the
/// total, and the scalings to start the next evaluation from (RFC 0361 D5).
#[allow(clippy::too_many_arguments)]
fn pooled_miss(
    inp: &Inputs,
    t: &Targets,
    ln_d0: &[f64],
    scale: &[f64],
    epsilon: f64,
    c: usize,
    ks: &[usize],
    nu: &[f64],
    limits: Limits,
    start: Option<&border::Reference>,
) -> Result<(f64, f64, border::Reference), CalibrationError> {
    let groups = border::friction_groups(t.theta_class);
    let at = at_epsilon(inp, t.theta_class, t.ln_d, ln_d0, scale, epsilon)?;
    let p = within(
        border::data_state_parts_from(&at, nu, &groups, t.icio, limits, start),
        || {
            format!(
                "epsilon {epsilon}: s_c of class {c} probed at {}, scales {scale:?}",
                scale[c]
            )
        },
    )?;
    let (miss, target, all) = ks.iter().fold((0.0, 0.0, 0.0), |(m, g, a), &k| {
        (
            m + p.abroad[k] - t.nu_target[k] * p.total[k],
            g + t.nu_target[k] * p.total[k],
            a + p.total[k],
        )
    });
    Ok((miss / all, target / all, p.reference))
}

/// s in [0, `hi`] such that the groups `ks` of class `c`, held at nu 0 with the other groups at
/// `nu`, buy their target cross-border share pooled (ADR 0376), by Brent's method. The residual is
/// the value bought from abroad less the target share of the total, over the groups' total; the
/// share rises as s falls. A share at or above the target at `hi` returns `hi`: the groups' nu
/// takes up the rest. A share short of the target at s = 0 returns 0: the other classes' s_c and
/// nu may still move, so whether the target is met there is checked once they have settled
/// ([`check_short_at_zero`]).
#[allow(clippy::too_many_arguments)]
fn solve_scale(
    inp: &Inputs,
    t: &Targets,
    ln_d0: &[f64],
    scale: &[f64],
    epsilon: f64,
    c: usize,
    ks: &[usize],
    nu: &[f64],
    hi: f64,
    limits: Limits,
) -> Result<f64, CalibrationError> {
    // Every evaluation but the first starts its scalings from the s = 0 evaluation's (RFC 0361 D5):
    // f(s) is a function of s and the call's arguments, not of Brent's path.
    let eval = |s: f64, start: Option<&border::Reference>| {
        let mut sc = scale.to_vec();
        sc[c] = s;
        pooled_miss(inp, t, ln_d0, &sc, epsilon, c, ks, nu, limits, start)
    };
    let (f_lo, _, reference) = eval(0.0, None)?;
    if f_lo < -SCALE_FLAT {
        return Ok(0.0);
    }
    let f = |s: f64| -> Result<f64, CalibrationError> { Ok(eval(s, Some(&reference))?.0) };
    let f_hi = f(hi)?;
    if f_hi >= 0.0 {
        return Ok(hi);
    }
    let mut brent = Brent::new(0.0, f_lo, hi, f_hi);
    brent.solve(
        SCALE_TOL,
        SCALE_ROUNDS,
        || format!("epsilon {epsilon}: class {c}'s pooled scale"),
        f,
    )
}

/// A class's pooled miss `f_lo` at scale 0 against its `target` share, at the settled state:
/// short by more than [`MET_REL`] of the target is infeasible (ADR 0387), a miss within it is
/// met at s = 0.
fn floor_met(c: usize, f_lo: f64, target: f64) -> Result<(), CalibrationError> {
    if f_lo >= -SCALE_FLAT || met(f_lo, target) {
        return Ok(());
    }
    Err(CalibrationError::Infeasible(format!(
        "class {c}: target cross-border share {target} outside the model's even at scale 0 (residual {f_lo}, {} of the target)",
        f_lo / target
    )))
}

/// At the settled state of the class fit, every class at s_c 0 whose groups nu cannot bring to
/// their targets (clamped at nu 0, or at most [`PIN_NU`]) meets their pooled target there within
/// [`MET_REL`], or the fit is infeasible (ADR 0387). Checked here, not where s_c first reaches 0:
/// until every class's s_c and nu have settled, a shortfall there can still close.
#[allow(clippy::too_many_arguments)]
fn check_short_at_zero(
    inp: &Inputs,
    t: &Targets,
    ln_d0: &[f64],
    scale: &[f64],
    epsilon: f64,
    fit: &border::Fit,
    nu: &[f64],
    limits: Limits,
) -> Result<(), CalibrationError> {
    let groups = border::friction_groups(t.theta_class);
    for c in (0..border::n_classes(t.theta_class)).filter(|&c| scale[c] == 0.0) {
        let short: Vec<usize> = (0..groups.len())
            .filter(|&k| t.theta_class[groups[k][0]] == c && !fit.target[k].is_nan())
            .filter(|&k| fit.clamped[k] || fit.nu[k] <= PIN_NU)
            .collect();
        if short.is_empty() {
            continue;
        }
        let mut nu_k = nu.to_vec();
        for &g in short.iter().flat_map(|&k| &groups[k]) {
            nu_k[g] = 0.0;
        }
        let (f_lo, target, _) = pooled_miss(
            inp, t, ln_d0, scale, epsilon, c, &short, &nu_k, limits, None,
        )?;
        floor_met(c, f_lo, target).map_err(|e| match e {
            CalibrationError::Infeasible(e) => {
                CalibrationError::Infeasible(format!("epsilon {epsilon}: {e}"))
            }
            e => e,
        })?;
    }
    Ok(())
}

/// Whether a class fitted to its data distance coefficient meets it at the returned state
/// (#1256): `gap` is the returned coefficient less the data's `data`, `above` and `below` the
/// same at the returned nu with the class's s_c [`CLASS_FIT_BAND`] lower and higher. Met when
/// the gap is within [`MET_REL`] of the data's, or when the coefficient, which falls as s_c
/// rises, crosses the data's inside the band (an end within [`MET_REL`] counts as at it): the
/// returned s_c is then the class's root at the returned nu to the solvers' own resolution. The
/// criterion is in s_c because that is what the solvers bound; the coefficient's slope is not.
fn class_fit_met(gap: f64, above: f64, below: f64, data: f64) -> bool {
    met(gap, data) || ((above >= 0.0 || met(above, data)) && (below <= 0.0 || met(below, data)))
}

/// At the settled class fit, every class whose s_c was fitted to its distance coefficient at an
/// interior root (`rooted[c]` the nu per good that root used) has the returned coefficient
/// `classes[c]`, read at the border fit's `nu`, at `data[c]` by [`class_fit_met`], or the fit
/// ends in [`CalibrationError::ClassMismatch`] (#1256). The classes that miss their data by
/// design carry no `rooted`: capped by the share, at P179's floor, at [`SCALE_MAX`], fitted
/// through theta_2, or without a target.
#[allow(clippy::too_many_arguments)]
fn check_class_fit(
    inp: &Inputs,
    t: &Targets,
    ln_d0: &[f64],
    scale: &[f64],
    epsilon: f64,
    data: &[f64],
    classes: &[f64],
    rooted: &[Option<Vec<f64>>],
    fit: &border::Fit,
    nu: &[f64],
    limits: Limits,
) -> Result<(), CalibrationError> {
    let groups = border::friction_groups(t.theta_class);
    for (c, root_nu) in rooted.iter().enumerate() {
        let Some(root_nu) = root_nu else { continue };
        let gap = classes[c] - data[c];
        if met(gap, data[c]) {
            continue;
        }
        let probe = |s: f64| -> Result<f64, CalibrationError> {
            let mut sc = scale.to_vec();
            sc[c] = s;
            let at = at_epsilon(inp, t.theta_class, t.ln_d, ln_d0, &sc, epsilon)?;
            let (_, at_s) = within(model_coefficients(&at, t, nu, limits, Some(c)), || {
                format!("epsilon {epsilon}: class {c}'s settled coefficient probed at s_c {s}")
            })?;
            Ok(at_s[c] - data[c])
        };
        let above = probe((scale[c] - CLASS_FIT_BAND).max(0.0))?;
        let below = probe((scale[c] + CLASS_FIT_BAND).min(SCALE_MAX))?;
        if class_fit_met(gap, above, below, data[c]) {
            continue;
        }
        let own: Vec<usize> = (0..groups.len())
            .filter(|&k| t.theta_class[groups[k][0]] == c && !fit.target[k].is_nan())
            .collect();
        return Err(CalibrationError::ClassMismatch(Box::new(ClassMismatch {
            epsilon,
            class: c,
            scale: scale[c],
            model: classes[c],
            data: data[c],
            band: (below, above),
            border_nu: own.iter().map(|&k| fit.nu[k]).collect(),
            root_nu: own.iter().map(|&k| root_nu[groups[k][0]]).collect(),
            groups: own,
        })));
    }
    Ok(())
}

/// The traded goods of theta class `c`.
fn class_goods(t: &Targets, c: usize) -> Vec<usize> {
    (0..t.theta_class.len())
        .filter(|&g| t.theta_class[g] == c)
        .collect()
}

/// The model's pooled and per-class distance coefficients at `at` and `nu`, read at the data
/// state; with `only`, that class's alone (the rest NaN). A class without goods is NaN.
pub fn model_coefficients(
    at: &Inputs,
    t: &Targets,
    nu: &[f64],
    limits: Limits,
    only: Option<usize>,
) -> Result<(f64, Vec<f64>), CalibrationError> {
    let (spend, supply) = border::spending_at(at, nu, limits)?;
    let pairs = border::data_state_pair_values(at, nu, &spend, &supply, limits)?;
    let (n_c, n_g) = (at.n_countries(), at.n_goods());
    let coefficient = |goods: &[usize]| -> Result<f64, String> {
        if goods.is_empty() {
            return Ok(f64::NAN);
        }
        Ok(t.gravity
            .coefficient(&sums(&pairs, n_c * n_c, n_g, goods))?
            .0)
    };
    let pooled = match only {
        Some(_) => f64::NAN,
        None => coefficient(&(0..t.theta_class.len()).collect::<Vec<_>>())?,
    };
    let classes = (0..border::n_classes(t.theta_class))
        .map(|c| match only {
            Some(o) if o != c => Ok(f64::NAN),
            _ => coefficient(&class_goods(t, c)),
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok((pooled, classes))
}

/// [`Gravity::identification`] of class `c`'s model distance coefficient at `at` and `nu`.
fn model_identification(
    at: &Inputs,
    t: &Targets,
    nu: &[f64],
    limits: Limits,
    c: usize,
) -> Result<ppml::Identification, CalibrationError> {
    let (spend, supply) = border::spending_at(at, nu, limits)?;
    let pairs = border::data_state_pair_values(at, nu, &spend, &supply, limits)?;
    let (n_c, n_g) = (at.n_countries(), at.n_goods());
    Ok(t.gravity
        .identification(&sums(&pairs, n_c * n_c, n_g, &class_goods(t, c)))?)
}

/// The pairs, countries and flow share an identification rests on, and its residual.
fn resting(id: &ppml::Identification) -> String {
    format!(
        "{} pairs of {} exporters and {} importers ({} of the international flow, residual {})",
        id.pairs, id.exporters, id.importers, id.share, id.residual
    )
}

/// The verdict on a class whose model distance coefficient is still above the data's at
/// [`SCALE_MAX`] (`at` the point, `id` its identification): not identified when the flows a
/// double resolves leave ln distw absorbed by the country effects (#1211), else the miss.
fn above(
    what: &str,
    at: &str,
    data: f64,
    residual: f64,
    id: &ppml::Identification,
) -> CalibrationError {
    if id.identified {
        format!("{what}'s distance coefficient is still above the data's {data} at s_c {SCALE_MAX}{at} (residual {residual})")
    } else {
        format!(
            "{what}'s distance coefficient is not identified at s_c {SCALE_MAX}{at}: the flows a double resolves leave {}, on which the country effects absorb ln distw",
            resting(id)
        )
    }
    .into()
}

/// The verdict on a root (s_c first, then any nu) at which the model's distance coefficient is
/// not identified (#1211): the value it matches rests on flows a double does not resolve.
fn unidentified(what: &str, x: &[f64], id: &ppml::Identification) -> CalibrationError {
    format!(
        "{what}'s distance coefficient is not identified at its root {x:?}: the flows a double resolves leave {}, on which the country effects absorb ln distw",
        resting(id)
    )
    .into()
}

/// Where the root of a residual that falls as s_c rises lies.
enum Outward {
    /// At or below 0: the residual is not above 0 at s_c 0.
    Floor,
    /// Above [`SCALE_MAX`]: the residual there.
    Top(f64),
    /// Past an s_c above which the residual has no value.
    Cap,
    /// In a bracket.
    Inside(Brent),
}

/// The root in [0, [`SCALE_MAX`]] of `f`, falling in s_c, searched from `start` outwards: a class's
/// s_c is near the one it starts from, and far above it trade hardly balances, where one scaling
/// can take an hour (RFC 0688). An s_c without a value (None) is past the root.
fn outward(
    start: f64,
    mut f: impl FnMut(f64) -> Result<Option<f64>, CalibrationError>,
) -> Result<Outward, CalibrationError> {
    let mut width = SCALE_WARM;
    let mut lo = (start - width).max(0.0);
    let above = |v: Option<f64>| v.filter(|&f| f > 0.0);
    let mut v = f(lo)?;
    let (mut hi, mut v_hi) = (lo, v);
    let mut f_lo = loop {
        match above(v) {
            Some(f_lo) => break f_lo,
            None if lo == 0.0 => return Ok(Outward::Floor),
            None => {
                (hi, v_hi) = (lo, v);
                width *= SCALE_WIDEN;
                lo = (start - width).max(0.0);
                v = f(lo)?;
            }
        }
    };
    while hi == lo || above(v_hi).is_some() {
        if hi == SCALE_MAX {
            return Ok(Outward::Top(f_lo));
        }
        hi = (start + width).min(SCALE_MAX);
        width *= SCALE_WIDEN;
        v_hi = f(hi)?;
        if let Some(f_hi) = above(v_hi) {
            (lo, f_lo) = (hi, f_hi);
        }
    }
    let f_hi = loop {
        if let Some(f_hi) = v_hi {
            break f_hi;
        }
        if hi - lo <= SCALE_TOL {
            return Ok(Outward::Cap);
        }
        let mid = 0.5 * (lo + hi);
        let v = f(mid)?;
        match above(v) {
            Some(f_mid) => (lo, f_lo) = (mid, f_mid),
            None => (hi, v_hi) = (mid, v),
        }
    };
    Ok(Outward::Inside(Brent::new(lo, f_lo, hi, f_hi)))
}

/// Class `c`'s model distance coefficient at its s_c `s`, the other classes at `scale` and every
/// good at `nu`, and what each group buys there: both read from one data state, its scalings
/// started from `start`.
#[allow(clippy::too_many_arguments)]
fn class_state(
    inp: &Inputs,
    t: &Targets,
    ln_d0: &[f64],
    scale: &[f64],
    epsilon: f64,
    c: usize,
    s: f64,
    nu: &[f64],
    limits: Limits,
    start: Option<&border::Reference>,
) -> Result<(f64, border::Parts), CalibrationError> {
    let mut sc = scale.to_vec();
    sc[c] = s;
    let at = at_epsilon(inp, t.theta_class, t.ln_d, ln_d0, &sc, epsilon)?;
    let groups = border::friction_groups(t.theta_class);
    let p = within(
        border::data_state_parts_from(&at, nu, &groups, t.icio, limits, start),
        || format!("epsilon {epsilon}: class {c} probed at s_c {s}, scales {scale:?}, nu {nu:?}"),
    )?;
    let (n_c, n_g) = (at.n_countries(), at.n_goods());
    let own = sums(&p.pairs, n_c * n_c, n_g, &class_goods(t, c));
    Ok((t.gravity.coefficient(&own)?.0, p))
}

/// What sets the s_c of a class held at nu 0 ([`held_root`]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Bound {
    /// Its groups' pooled target share: a larger s_c would cut their trade below it.
    Share,
    /// The data's distance coefficient.
    Coefficient,
    /// Neither below [`SCALE_MAX`]: the coefficient's residual there.
    Top(f64),
}

/// s in [0, [`SCALE_MAX`]] of class `c` with its groups `ks` at nu 0 (`nu` holds the 0), the other
/// classes at `scale`: the smaller of the s at which its model distance coefficient equals `data`
/// and the s at which `ks` buy their target cross-border share pooled ([`pooled_miss`]), and which
/// of the two it is. Both residuals fall as s rises, so the smaller root is the root of the smaller
/// residual, and the larger, which may lie where trade hardly balances, is never looked for
/// (RFC 0688). A class with either residual at or below 0 at s = 0 takes 0 (P179's floor, ADR 0387).
#[allow(clippy::too_many_arguments)]
fn held_root(
    inp: &Inputs,
    t: &Targets,
    ln_d0: &[f64],
    scale: &[f64],
    epsilon: f64,
    c: usize,
    ks: &[usize],
    data: f64,
    nu: &[f64],
    limits: Limits,
    progress: &mut dyn FnMut(&str),
) -> Result<(f64, Bound), CalibrationError> {
    // every evaluation but the first starts from the first's scalings (RFC 0361 D5)
    let mut reference = None;
    let mut seen: Vec<(f64, f64, f64)> = vec![];
    let mut f = |s: f64| -> Result<f64, CalibrationError> {
        let (coefficient, p) = class_state(
            inp,
            t,
            ln_d0,
            scale,
            epsilon,
            c,
            s,
            nu,
            limits,
            reference.as_ref(),
        )?;
        let (miss, all) = ks.iter().fold((0.0, 0.0), |(m, a), &k| {
            (
                m + p.abroad[k] - t.nu_target[k] * p.total[k],
                a + p.total[k],
            )
        });
        reference.get_or_insert(p.reference);
        let (gap, miss) = (coefficient - data, miss / all);
        progress(&format!(
            "epsilon {epsilon}: class {c} at nu 0, s_c {s}: distance coefficient {gap} above the data's, cross-border share {miss} above its target"
        ));
        seen.push((s, gap, miss));
        Ok(gap.min(miss))
    };
    let root = match outward(scale[c], |s| f(s).map(Some))? {
        Outward::Floor => 0.0,
        Outward::Top(_) => SCALE_MAX,
        Outward::Inside(mut brent) => brent.solve(
            SCALE_TOL,
            SCALE_ROUNDS,
            || format!("epsilon {epsilon}: class {c}'s scale at nu 0"),
            &mut f,
        )?,
        Outward::Cap => unreachable!("every s_c has a value"),
    };
    let &(_, gap, miss) = seen
        .iter()
        .rfind(|e| e.0 == root)
        .expect("the root is a probed point");
    let bound = if gap > 0.0 && miss > 0.0 && root == SCALE_MAX {
        Bound::Top(gap)
    } else if miss <= gap || (root == 0.0 && miss <= 0.0) {
        Bound::Share
    } else {
        Bound::Coefficient
    };
    Ok((root, bound))
}

/// `x` solving the dense `a x = b` (row-major, n squared) by Gaussian elimination with partial
/// pivoting; None when singular.
fn solve_dense(mut a: Vec<f64>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for col in 0..n {
        let p = (col..n).max_by(|&i, &j| a[i * n + col].abs().total_cmp(&a[j * n + col].abs()))?;
        if a[p * n + col] == 0.0 {
            return None;
        }
        for k in 0..n {
            a.swap(col * n + k, p * n + k);
        }
        b.swap(col, p);
        for r in col + 1..n {
            let m = a[r * n + col] / a[col * n + col];
            for k in col..n {
                a[r * n + k] -= m * a[col * n + k];
            }
            b[r] -= m * b[col];
        }
    }
    let mut x = vec![0.0; n];
    for r in (0..n).rev() {
        let tail: f64 = (r + 1..n).map(|k| a[r * n + k] * x[k]).sum();
        x[r] = (b[r] - tail) / a[r * n + r];
    }
    Some(x)
}

/// Forward-difference step of [`joint_root`].
const JOINT_STEP: f64 = 1e-6;

/// What [`joint_root`] found.
enum Joined {
    /// s_c first, then the nu per group, and the coefficient's identification there.
    Root(Rooted),
    /// The groups the shares hold at nu 0, with their [`held_root`] where it was solved.
    Held(Vec<usize>, Option<(f64, Bound)>),
}

/// s_c and the nu of class `c`'s groups `ks` solved together (ADR 0415): the class's model
/// distance coefficient at `data` and each group's cross-border share at its target, the other
/// classes at `scale` and the other goods at `nu`, by [`joint_newton`] from `start` (s_c first,
/// then nu per group of `ks`), or by [`reduced_root`] when that does not settle or steps a nu
/// below 0. Groups whose nu the shares take below 0 at the root are returned instead: nu cannot
/// go below 0, so the share caps s_c there. A class of one group is first solved with the group at
/// nu 0: where its share sets s_c there, that s_c is the cap (RFC 0688).
#[allow(clippy::too_many_arguments)]
fn joint_root(
    inp: &Inputs,
    t: &Targets,
    ln_d0: &[f64],
    scale: &[f64],
    epsilon: f64,
    c: usize,
    ks: &[usize],
    data: f64,
    nu: &[f64],
    start: Vec<f64>,
    limits: Limits,
    progress: &mut dyn FnMut(&str),
) -> Result<Joined, CalibrationError> {
    let groups = border::friction_groups(t.theta_class);
    let nu_at = |x: &[f64]| {
        let mut nu_x = nu.to_vec();
        for (i, &k) in ks.iter().enumerate() {
            for &g in &groups[k] {
                nu_x[g] = x[1 + i];
            }
        }
        nu_x
    };
    let reference = std::cell::OnceCell::new();
    let lines = std::cell::RefCell::new(&mut *progress);
    let residual = |x: &[f64]| -> Result<Vec<f64>, CalibrationError> {
        let (coefficient, p) = class_state(
            inp,
            t,
            ln_d0,
            scale,
            epsilon,
            c,
            x[0],
            &nu_at(x),
            limits,
            reference.get(),
        )?;
        let mut r = vec![coefficient - data];
        r.extend(
            ks.iter()
                .map(|&k| p.abroad[k] / p.total[k] - t.nu_target[k]),
        );
        let _ = reference.set(p.reference);
        lines.borrow_mut()(&format!(
            "epsilon {epsilon}: class {c} at s_c {} and nu {:?}: residuals {r:?}",
            x[0],
            &x[1..]
        ));
        Ok(r)
    };
    let what = format!("epsilon {epsilon}: class {c}");
    let shares: Vec<f64> = ks.iter().map(|&k| t.nu_target[k]).collect();
    // a full step below nu 0 is no verdict in a near-singular valley: the reduced solve decides
    let found = match joint_newton(residual, start.clone())? {
        Joint::Unsettled(x) => Err(x),
        Joint::Below(_) => Err(start),
        found => Ok(found),
    };
    let found = match found {
        Ok(found) => found,
        Err(from) => {
            if let [_] = ks {
                let held = held_root(
                    inp,
                    t,
                    ln_d0,
                    scale,
                    epsilon,
                    c,
                    ks,
                    data,
                    &nu_at(&[scale[c], 0.0]),
                    limits,
                    &mut |l| lines.borrow_mut()(l),
                )?;
                if held.1 == Bound::Share {
                    return Ok(Joined::Held(ks.to_vec(), Some(held)));
                }
            }
            reduced_root(residual, from, data, &shares, &what)?
        }
    };
    let identified = |x: &[f64]| {
        let mut sc = scale.to_vec();
        sc[c] = x[0];
        let at = at_epsilon(inp, t.theta_class, t.ln_d, ln_d0, &sc, epsilon)?;
        model_identification(&at, t, &nu_at(x), limits, c)
    };
    match found {
        Joint::Root(x) => {
            let id = identified(&x)?;
            if !id.identified {
                return Err(unidentified(&what, &x, &id));
            }
            Ok(Joined::Root((x, id)))
        }
        Joint::Below(below) => Ok(Joined::Held(
            below.into_iter().map(|i| ks[i]).collect(),
            None,
        )),
        Joint::Above(x, f) => Err(above(
            &what,
            " with its nu at the shares",
            data,
            f,
            &identified(&x)?,
        )),
        Joint::Unsettled(x) => unreachable!("reduced_root settles or errs, at {x:?}"),
    }
}

/// A root of [`joint_root`] (s_c first, then nu) and its coefficient's identification.
type Rooted = (Vec<f64>, ppml::Identification);

/// The indices among the nu whose full Newton step goes below 0.
type Below = Vec<usize>;

/// A point of the joint solve (s_c first, then nu) and its residuals.
type Point = (Vec<f64>, Vec<f64>);

/// What [`joint_newton`] found.
#[derive(Debug, PartialEq)]
enum Joint {
    /// The root, s_c first.
    Root(Vec<f64>),
    /// The indices among the nu whose full step goes below 0.
    Below(Vec<usize>),
    /// A singular Jacobian, no halving that reduces the residual, or no settling in
    /// [`SCALE_ROUNDS`]: the last point, for [`reduced_root`] to start from.
    Unsettled(Vec<f64>),
    /// [`reduced_root`]'s coefficient still above the data's at [`SCALE_MAX`] with the nu at the
    /// shares, by more than [`MET_REL`]: that point and the residual, for the caller's verdict.
    Above(Vec<f64>, f64),
}

/// The root of `residual` (s_c's distance coefficient first, then one share per nu) by Newton's
/// method on forward differences from `start`, s_c in [0, [`SCALE_MAX`]], halving a step that
/// leaves that bracket or does not reduce the residual. A full step that takes a nu below 0
/// returns their indices among the nu.
///
/// A full step below s_c 0 that no halving keeps in the bracket while reducing the residual
/// holds s_c at 0, P179's floor as in [`held_root`], and solves the shares for the nu
/// alone (#928): the coefficient falls as s_c rises, so one still below the data's at s_c 0 has
/// its root below the bracket. That solution is the root when the coefficient there is at or
/// below the data's; otherwise the floor is released once and the whole system solved from it.
/// A step no larger than [`SCALE_TOL`] that no halving improves is settled where it stands.
/// A move that small which halving made of a longer step is no root (#1974): where the full step
/// goes below s_c 0 the floor is taken as above, elsewhere the point is unsettled.
fn joint_newton(
    residual: impl Fn(&[f64]) -> Result<Vec<f64>, CalibrationError>,
    start: Vec<f64>,
) -> Result<Joint, CalibrationError> {
    let n = start.len();
    let mut x = start;
    let mut r = residual(&x)?;
    let mut floor = false;
    let mut released = false;
    for _ in 0..SCALE_ROUNDS {
        // with s_c at its floor the coefficient row and s_c column drop out
        let free = usize::from(floor);
        let m = n - free;
        let norm = |r: &[f64]| r[free..].iter().map(|v| v * v).sum::<f64>();
        let mut jac = vec![0.0; m * m];
        for j in 0..m {
            let mut xh = x.clone();
            let h = JOINT_STEP * x[free + j].abs().max(1.0);
            xh[free + j] += h;
            let rh = residual(&xh)?;
            for i in 0..m {
                jac[i * m + j] = (rh[free + i] - r[free + i]) / h;
            }
        }
        let Some(step) = solve_dense(jac, r[free..].iter().map(|v| -v).collect()) else {
            return Ok(Joint::Unsettled(x));
        };
        let step = if floor {
            [&[0.0][..], &step].concat()
        } else {
            step
        };
        let below: Vec<usize> = (1..n)
            .filter(|&i| x[i] + step[i] < 0.0)
            .map(|i| i - 1)
            .collect();
        if !below.is_empty() {
            return Ok(Joint::Below(below));
        }
        let mut lambda = 1.0;
        let found = loop {
            let cand: Vec<f64> = x.iter().zip(&step).map(|(a, d)| a + lambda * d).collect();
            if (0.0..=SCALE_MAX).contains(&cand[0]) {
                let rc = residual(&cand)?;
                if norm(&rc) < norm(&r) {
                    break Some((cand, rc));
                }
            }
            lambda *= 0.5;
            if lambda < 1e-6 {
                break None;
            }
        };
        let settled = match found {
            Some((next, r_next)) => {
                let moved = next
                    .iter()
                    .zip(&x)
                    .fold(0.0f64, |m, (a, b)| m.max((a - b).abs()));
                let leaves = !floor && x[0] + step[0] < 0.0;
                x = next;
                r = r_next;
                if moved > SCALE_TOL {
                    false
                } else if lambda == 1.0 || step.iter().all(|d| d.abs() <= SCALE_TOL) {
                    true
                } else if leaves && !released {
                    floor = true;
                    x[0] = 0.0;
                    r = residual(&x)?;
                    continue;
                } else {
                    return Ok(Joint::Unsettled(x));
                }
            }
            None if !floor && !released && x[0] + step[0] < 0.0 => {
                floor = true;
                x[0] = 0.0;
                r = residual(&x)?;
                continue;
            }
            None if step.iter().all(|d| d.abs() <= SCALE_TOL) => true,
            None => return Ok(Joint::Unsettled(x)),
        };
        if settled {
            if floor && r[0] > 0.0 {
                floor = false;
                released = true;
                continue;
            }
            return Ok(Joint::Root(x));
        }
    }
    Ok(Joint::Unsettled(x))
}

/// The joint root reduced to s_c alone (#931): at each s_c the nu solve the shares
/// ([`nu_newton`]), and s_c is found by Brent's method on the coefficient's residual, which falls
/// as s_c rises. Where the coefficient and the shares answer s_c and nu almost alike, the joint
/// Jacobian is near singular and its Newton steps run along the valley without settling; the
/// shares alone are well conditioned in nu. The search goes from `start` outwards ([`outward`]): a
/// residual at or below 0 at s_c 0 takes 0 (P179's floor), one still above 0 at [`SCALE_MAX`] is an
/// error unless within [`MET_REL`] of `data`. A nu whose full step goes below 0 returns those groups. `shares`
/// are the groups' target shares, for [`nu_newton`].
fn reduced_root(
    residual: impl Fn(&[f64]) -> Result<Vec<f64>, CalibrationError>,
    start: Vec<f64>,
    data: f64,
    shares: &[f64],
    what: &str,
) -> Result<Joint, CalibrationError> {
    let mut warm = start[1..].to_vec();
    // the last probe's point, or its nu below 0
    let mut last: Result<Vec<f64>, Below> = Err(vec![]);
    let mut below: Below = vec![];
    let mut at = |s: f64| -> Result<Option<f64>, CalibrationError> {
        let mut x = vec![s];
        x.extend(&warm);
        Ok(match nu_newton(&residual, x, shares, what)? {
            Ok((x, r)) => {
                warm = x[1..].to_vec();
                last = Ok(x);
                Some(r[0])
            }
            Err(b) => {
                below = b.clone();
                last = Err(b);
                None
            }
        })
    };
    // Past the s_c where a nu reaches 0 the shares have no root at nu >= 0.
    let root = match outward(start[0], &mut at)? {
        Outward::Floor => {
            return Ok(match last {
                Ok(x) => Joint::Root(x),
                Err(below) => Joint::Below(below),
            });
        }
        Outward::Top(f) => {
            let x = last.expect("a point with a value");
            return Ok(if met(f, data) {
                Joint::Root(x)
            } else {
                Joint::Above(x, f)
            });
        }
        Outward::Cap => return Ok(Joint::Below(below)),
        Outward::Inside(mut brent) => {
            for _ in 0..SCALE_ROUNDS {
                let Some(s) = brent.next(SCALE_TOL) else {
                    break;
                };
                match at(s)? {
                    Some(f) => brent.update(f),
                    None => return Ok(Joint::Below(below)),
                }
            }
            brent.settled(SCALE_TOL, SCALE_ROUNDS, || format!("{what}: s_c"))?
        }
    };
    Ok(match at(root)? {
        Some(_) => Joint::Root(last.expect("a point with a value")),
        None => Joint::Below(below),
    })
}

/// The nu (`x[1..]`) at which the shares (`residual(x)[1..]`) meet their targets, s_c (`x[0]`)
/// held, by Newton's method on forward differences, halving a step that does not reduce them;
/// the point and its residuals. A full step that takes a nu below 0 returns their indices. Where
/// no step can be taken (a singular Jacobian, or no halving that reduces the residuals) and every
/// share is within [`MET_REL`] of its target in `shares`, the point is settled where it stands
/// (#973): on a share's floor nu is not identified and the share moves by the scaling's noise.
fn nu_newton(
    residual: impl Fn(&[f64]) -> Result<Vec<f64>, CalibrationError>,
    mut x: Vec<f64>,
    shares: &[f64],
    what: &str,
) -> Result<Result<Point, Below>, CalibrationError> {
    let m = x.len() - 1;
    let norm = |r: &[f64]| r[1..].iter().map(|v| v * v).sum::<f64>();
    let all_met = |r: &[f64]| (0..m).all(|i| met(r[1 + i], shares[i]));
    let mut r = residual(&x)?;
    for _ in 0..SCALE_ROUNDS {
        let mut jac = vec![0.0; m * m];
        for j in 0..m {
            let mut xh = x.clone();
            let h = JOINT_STEP * x[1 + j].abs().max(1.0);
            xh[1 + j] += h;
            let rh = residual(&xh)?;
            for i in 0..m {
                jac[i * m + j] = (rh[1 + i] - r[1 + i]) / h;
            }
        }
        let Some(step) = solve_dense(jac, r[1..].iter().map(|v| -v).collect()) else {
            if all_met(&r) {
                return Ok(Ok((x, r)));
            }
            return Err(format!(
                "{what}: singular share Jacobian at s_c {} and nu {:?}",
                x[0],
                &x[1..]
            )
            .into());
        };
        let below: Vec<usize> = (0..m).filter(|&i| x[1 + i] + step[i] < 0.0).collect();
        if !below.is_empty() {
            return Ok(Err(below));
        }
        let mut lambda = 1.0;
        let found = loop {
            let mut cand = x.clone();
            for i in 0..m {
                cand[1 + i] += lambda * step[i];
            }
            let rc = residual(&cand)?;
            if norm(&rc) < norm(&r) {
                break Some((cand, rc));
            }
            lambda *= 0.5;
            if lambda < 1e-6 {
                break None;
            }
        };
        match found {
            Some((next, r_next)) => {
                let moved = next
                    .iter()
                    .zip(&x)
                    .fold(0.0f64, |m, (a, b)| m.max((a - b).abs()));
                (x, r) = (next, r_next);
                if moved <= SCALE_TOL {
                    return Ok(Ok((x, r)));
                }
            }
            None if step.iter().all(|d| d.abs() <= SCALE_TOL) || all_met(&r) => {
                return Ok(Ok((x, r)));
            }
            None => {
                return Err(format!(
                    "{what}: the shares stalled at s_c {} and nu {:?}, residuals {:?}",
                    x[0],
                    &x[1..],
                    &r[1..]
                )
                .into());
            }
        }
    }
    Err(format!(
        "{what}: the shares did not settle at s_c {} and nu {:?}, residuals {:?}",
        x[0],
        &x[1..],
        &r[1..]
    )
    .into())
}

/// Class `c`'s s_c in one pass of [`fit_class_scales`], the other classes at `scale` and every
/// good at the border fit's `nu`, and the nu per good its coefficient root used, where it has an
/// interior one.
#[allow(clippy::too_many_arguments)]
fn class_root(
    inp: &Inputs,
    t: &Targets,
    ln_d0: &[f64],
    scale: &[f64],
    epsilon: f64,
    c: usize,
    data: f64,
    fit: &border::Fit,
    nu: &[f64],
    limits: Limits,
    progress: &mut dyn FnMut(&str),
) -> Result<(f64, Option<Vec<f64>>), CalibrationError> {
    let groups = border::friction_groups(t.theta_class);
    let interior = |s: f64| s > 0.0 && s < SCALE_MAX;
    let own: Vec<usize> = (0..groups.len())
        .filter(|&k| t.theta_class[groups[k][0]] == c && !fit.target[k].is_nan())
        .collect();
    let mut pinned: Vec<usize> = own
        .iter()
        .copied()
        .filter(|&k| fit.clamped[k] || fit.nu[k] <= PIN_NU)
        .collect();
    let mut held = None;
    if pinned.is_empty() {
        let mut start = vec![scale[c]];
        start.extend(own.iter().map(|&k| fit.nu[k]));
        match joint_root(
            inp, t, ln_d0, scale, epsilon, c, &own, data, nu, start, limits, progress,
        )? {
            Joined::Held(below, root) => (pinned, held) = (below, root),
            Joined::Root((x, id)) => {
                progress(&format!(
                    "epsilon {epsilon}: class {c} s_c {} to its distance coefficient {data}, nu {:?}, resting on {}",
                    x[0],
                    &x[1..],
                    resting(&id)
                ));
                let mut nu_x = nu.to_vec();
                for (i, &k) in own.iter().enumerate() {
                    for &g in &groups[k] {
                        nu_x[g] = x[1 + i];
                    }
                }
                return Ok((x[0], interior(x[0]).then_some(nu_x)));
            }
        }
    }
    let mut nu_k = nu.to_vec();
    for &g in pinned.iter().flat_map(|&k| &groups[k]) {
        nu_k[g] = 0.0;
    }
    let (s, bound) = match held {
        Some(root) => root,
        None => held_root(
            inp, t, ln_d0, scale, epsilon, c, &pinned, data, &nu_k, limits, progress,
        )?,
    };
    let mut sc = scale.to_vec();
    sc[c] = s;
    let at = at_epsilon(inp, t.theta_class, t.ln_d, ln_d0, &sc, epsilon)?;
    let id = model_identification(&at, t, &nu_k, limits, c)?;
    let what = format!("epsilon {epsilon}: class {c}");
    if let Bound::Top(f) = bound
        && !met(f, data)
    {
        return Err(above(&what, "", data, f, &id));
    }
    if !id.identified {
        return Err(unidentified(&what, &[s], &id));
    }
    let capped = match bound {
        Bound::Share => ", capped by the ICIO share",
        _ => "",
    };
    progress(&format!(
        "epsilon {epsilon}: class {c} s_c {s} to its distance coefficient {data}{capped}, resting on {}",
        resting(&id)
    ));
    let root_nu = (bound == Bound::Coefficient && interior(s)).then_some(nu_k);
    Ok((s, root_nu))
}

/// The trial `tr` with s_c fitted per theta class to the class's own distance coefficient on
/// distw (ADR 0415, P179), epsilon held as the common scale. Each pass refits nu to the ICIO
/// shares, then per class s_c and its groups' nu together ([`joint_root`]): s_c and nu trade off
/// against each other in both targets, so refitting them in turn settles too slowly. A class whose
/// joint nu falls below 0, or whose groups the border fit holds at nu 0, takes the smaller of its
/// share root and its coefficient root ([`held_root`]): nu cannot go below 0, so the share caps
/// it. The returned coefficients are read at the border fit's nu, not at the nu a class's root
/// used: a class fitted at an interior root meets its data there or the fit is a
/// [`CalibrationError::ClassMismatch`] ([`check_class_fit`]). With `theta_fit`, the class of
/// [`THETA_GOOD`] keeps its s_c: theta_2 carries that class's distance elasticity (RFC 0355 D3).
///
/// The first pass starts from the trial's own settled nu and theta_2. Each border fit, theta_2 and
/// s_c is kept in `cache` once found, and a fit started again replays them (RFC 0688).
pub fn fit_class_scales(
    inp: &Inputs,
    t: &Targets,
    tr: Trial,
    limits: Limits,
    cache: Option<&TrialCache>,
    progress: &mut dyn FnMut(&str),
) -> Result<Trial, CalibrationError> {
    let epsilon = tr.epsilon;
    if epsilon == 0.0 {
        return Ok(tr);
    }
    let groups = border::friction_groups(t.theta_class);
    let (n_c, n_t) = (inp.n_countries(), t.theta_class.len());
    // a class whose data coefficient the flows do not identify has no target: its s_c stays
    // where the trial put it, as a class without goods (#1211)
    let data = (0..border::n_classes(t.theta_class))
        .map(|c| {
            let goods = class_goods(t, c);
            if goods.is_empty() {
                return Ok(f64::NAN);
            }
            let flows = sums(t.data_flows, n_c * n_c, n_t, &goods);
            let id = t.gravity.identification(&flows)?;
            if !id.identified {
                progress(&format!(
                    "epsilon {epsilon}: class {c}'s data distance coefficient is not identified, s_c stays {}: the flows a double resolves leave {}, on which the country effects absorb ln distw",
                    tr.scale[c],
                    resting(&id)
                ));
                return Ok(f64::NAN);
            }
            progress(&format!(
                "epsilon {epsilon}: class {c}'s data distance coefficient rests on {}",
                resting(&id)
            ));
            Ok(t.gravity.coefficient(&flows)?.0)
        })
        .collect::<Result<Vec<_>, String>>()?;
    let theta_class = t.theta_class[THETA_GOOD];
    let fitted = |c: usize| {
        data[c].is_finite() && tr.classes[c].is_finite() && !(t.theta_fit && c == theta_class)
    };
    let mut inp = if inp.theta[THETA_GOOD] == tr.theta2 {
        inp.clone()
    } else {
        at_theta(inp, THETA_GOOD, tr.theta2)?
    };
    let mut steps = cache.map_or_else(Steps::default, |c| c.steps(&tr));
    let ln_d0 = tr.ln_d0;
    let mut scale = tr.scale;
    let mut theta_surrogates = tr.theta_surrogates;
    let mut trial_fit = Some(tr.fit);
    let mut passes = 0;
    let own = own_nu(&inp, &groups);
    // a pass that moved no class's s_c more than 10 SCALE_TOL settles the fit; one more border
    // fit at the scales it left gives the trial one state, its nu and coefficients read at the
    // scales it returns (#1426)
    let mut settled = false;
    // per class, the nu its coefficient root used in the settling pass, where it has an interior one
    let mut rooted: Vec<Option<Vec<f64>>> = vec![None; border::n_classes(t.theta_class)];
    loop {
        let at = at_epsilon(&inp, t.theta_class, t.ln_d, &ln_d0, &scale, epsilon)?;
        let first = trial_fit.is_some();
        let (fit, held) = if let Some(fit) = trial_fit.take() {
            (fit, vec![])
        } else if let Some(fit) = steps.next().and_then(|v| fit_of(&v, &groups, t.nu_target)) {
            progress(&format!(
                "epsilon {epsilon}: class fit, pass {passes}: border fit from the cache, nu {:?}",
                fit.nu
            ));
            (fit, vec![])
        } else {
            let (fit, held) = within(
                border::fit_border_nu_holding(
                    &at,
                    &groups,
                    t.nu_target,
                    t.icio,
                    limits,
                    Some(&own),
                    progress,
                ),
                || {
                    format!(
                        "epsilon {epsilon}: class fit, border fit at scales {scale:?}, pass {passes}"
                    )
                },
            )?;
            if held.is_empty() {
                steps.store(&fit_values(&fit))?;
            }
            (fit, held)
        };
        let nu = fit.nu_of_goods(&at.border_nu);
        if t.theta_fit && !first {
            let refit = match steps.next() {
                Some(v) => {
                    theta_surrogates.push(v[1..].to_vec());
                    at_theta(&inp, THETA_GOOD, v[0])?
                }
                None => {
                    let refit = fit_theta(
                        &inp,
                        t,
                        epsilon,
                        &ln_d0,
                        &scale,
                        &nu,
                        limits,
                        &mut theta_surrogates,
                    )?;
                    let hits = theta_surrogates.last().into_iter().flatten().copied();
                    let v: Vec<f64> = [refit.theta[THETA_GOOD]].into_iter().chain(hits).collect();
                    steps.store(&v)?;
                    refit
                }
            };
            progress(&format!(
                "epsilon {epsilon}: class fit, pass {passes}: theta_2 {}",
                refit.theta[THETA_GOOD]
            ));
            if (refit.theta[THETA_GOOD] - inp.theta[THETA_GOOD]).abs() > THETA_SETTLE {
                inp = refit;
                settled = false;
                passes += 1;
                if passes > SCALE_PASSES {
                    return Err("theta_2 and the class s_c did not settle".into());
                }
                continue;
            }
        }
        if settled {
            // a group held at its nu bracket is judged at the settled class scales (RFC 0422)
            if let Some(e) = held.into_iter().next() {
                return Err(e);
            }
            check_short_at_zero(&inp, t, &ln_d0, &scale, epsilon, &fit, &nu, limits)?;
            let (pooled, classes) = within(model_coefficients(&at, t, &nu, limits, None), || {
                format!("epsilon {epsilon}: pair values at the class fit, scales {scale:?}")
            })?;
            check_class_fit(
                &inp, t, &ln_d0, &scale, epsilon, &data, &classes, &rooted, &fit, &nu, limits,
            )?;
            return Ok(Trial {
                epsilon,
                theta2: inp.theta[THETA_GOOD],
                fit,
                ln_d0,
                scale,
                pooled,
                classes,
                theta_surrogates,
            });
        }
        let mut moved = false;
        for c in (0..border::n_classes(t.theta_class)).filter(|&c| fitted(c)) {
            let (s, root_nu) = match steps.next() {
                Some(v) => {
                    progress(&format!(
                        "epsilon {epsilon}: class {c} s_c {} from the cache",
                        v[0]
                    ));
                    (v[0], (v.len() > 1).then(|| v[1..].to_vec()))
                }
                None => {
                    let (s, root_nu) = class_root(
                        &inp, t, &ln_d0, &scale, epsilon, c, data[c], &fit, &nu, limits, progress,
                    )?;
                    let tail = root_nu.iter().flatten().copied();
                    steps.store(&[s].into_iter().chain(tail).collect::<Vec<_>>())?;
                    (s, root_nu)
                }
            };
            moved |= (s - scale[c]).abs() > 10.0 * SCALE_TOL;
            scale[c] = s;
            rooted[c] = root_nu;
        }
        if !moved {
            settled = true;
            continue;
        }
        passes += 1;
        if passes > SCALE_PASSES {
            return Err(format!("class s_c {scale:?} did not settle").into());
        }
    }
}

/// `inp` with the kernel of good `g` rebuilt at theta `theta`: every leg's K to the power `theta / theta_g`, for K is a power
/// of the leg factor, a crossing's without its gateway masses `m_a m_b` (ADR 0092), which theta does not touch; the base
/// prices and selection constants recomputed.
pub fn at_theta(inp: &Inputs, g: usize, theta: f64) -> Result<Inputs, String> {
    let mut out = inp.clone();
    let ratio = theta / inp.theta[g];
    for legs in [&mut out.domestic, &mut out.access] {
        for (k, _) in legs
            .k
            .iter_mut()
            .zip(&legs.good)
            .filter(|&(_, &of)| of == g)
        {
            *k = libm::pow(*k, ratio);
        }
    }
    let cro = &mut out.crossing;
    for j in (0..cro.good.len()).filter(|&j| cro.good[j] == g) {
        let mass = inp.gateway_mass[cro.row[j]] * inp.gateway_mass[cro.col[j]];
        if mass > 0.0 {
            cro.k[j] = mass * libm::pow(cro.k[j] / mass, ratio);
        }
    }
    out.theta[g] = theta;
    border::reprice(&mut out)?;
    Ok(out)
}

/// `inp` at the theta of [`THETA_GOOD`] whose group's cross-border share at nu 0, at `epsilon`
/// with the good's class at scale 0 (no distance cost of its own; the other classes still move its
/// prices at their `scale` and `nu`) and `ln_d0`, meets its target, found by Brent's method in
/// [`THETA_BAND`] (see [`theta_root`]); the share falls as theta rises.
#[allow(clippy::too_many_arguments)]
fn fit_theta(
    inp: &Inputs,
    t: &Targets,
    epsilon: f64,
    ln_d0: &[f64],
    scale: &[f64],
    nu_of: &[f64],
    limits: Limits,
    surrogates: &mut Vec<Vec<f64>>,
) -> Result<Inputs, CalibrationError> {
    let groups = border::friction_groups(t.theta_class);
    let k = groups
        .iter()
        .position(|goods| goods.contains(&THETA_GOOD))
        .ok_or("no friction group holds the good whose theta is fitted")?;
    let target = t.nu_target[k];
    if target.is_nan() {
        return Ok(inp.clone());
    }
    let mut scale = scale.to_vec();
    scale[t.theta_class[THETA_GOOD]] = 0.0;
    let f = |theta: f64| -> Result<f64, CalibrationError> {
        let at = at_epsilon(
            &at_theta(inp, THETA_GOOD, theta)?,
            t.theta_class,
            t.ln_d,
            ln_d0,
            &scale,
            epsilon,
        )?;
        let mut nu = nu_of.to_vec();
        for &g in &groups[k] {
            nu[g] = 0.0;
        }
        let shares = within(
            border::data_state_shares(&at, &nu, &groups, t.icio, limits),
            || format!("epsilon {epsilon}: theta_2 probed at {theta}, scales {scale:?}"),
        )?;
        Ok(shares[k] - target)
    };
    let (theta, hits) = theta_root(f, target, inp.theta[THETA_GOOD], |f_lo, f_hi| {
        format!(
            "epsilon {epsilon}: good {THETA_GOOD}'s share at nu 0 misses its target {target} for every theta in {THETA_BAND:?} (residuals {f_lo} and {f_hi})"
        )
    })?;
    surrogates.push(hits);
    Ok(at_theta(inp, THETA_GOOD, theta)?)
}

/// The root of `f` (share minus target, falling in theta) in [`THETA_BAND`], searched from
/// `start` outwards: the bracket's far end moves out by [`THETA_WIDEN`] until the root is inside,
/// so the band's upper end, where a scaling can take hours, is probed only if the root is near it
/// (RFC 0675). A probe whose Sinkhorn has no balanced scaling is past the root and reads as
/// [`UNBALANCED_RESIDUAL`]; the band's lower end must balance. A band that does not bracket the
/// root is an error, not a clamp, unless an end is within [`MET_REL`] of `target`: then the root
/// is that end. Returns the root and the thetas, in probe order, read as the surrogate (#1498).
fn theta_root(
    f: impl Fn(f64) -> Result<f64, CalibrationError>,
    target: f64,
    start: f64,
    misses: impl FnOnce(f64, f64) -> String,
) -> Result<(f64, Vec<f64>), CalibrationError> {
    let mut hits = vec![];
    let mut probe = |theta: f64| match f(theta) {
        Err(CalibrationError::Unbalanced(_)) if theta > THETA_BAND.0 => {
            hits.push(theta);
            Ok(UNBALANCED_RESIDUAL)
        }
        r => r,
    };
    let start = start.clamp(THETA_BAND.0, THETA_BAND.1);
    let mut width = THETA_WARM;
    let mut lo = (start - width).max(THETA_BAND.0);
    let mut hi = (start + width).min(THETA_BAND.1);
    let (mut f_lo, mut f_hi) = (probe(lo)?, probe(hi)?);
    while f_lo < 0.0 && lo > THETA_BAND.0 || f_hi > 0.0 && hi < THETA_BAND.1 {
        width *= THETA_WIDEN;
        if f_lo < 0.0 {
            (hi, f_hi) = (lo, f_lo);
            lo = (start - width).max(THETA_BAND.0);
            f_lo = probe(lo)?;
        } else {
            (lo, f_lo) = (hi, f_hi);
            hi = (start + width).min(THETA_BAND.1);
            f_hi = probe(hi)?;
        }
    }
    if (f_lo < 0.0 && !met(f_lo, target)) || (f_hi > 0.0 && !met(f_hi, target)) {
        return Err(misses(f_lo, f_hi).into());
    }
    let root = if f_lo < 0.0 {
        THETA_BAND.0
    } else if f_hi > 0.0 {
        THETA_BAND.1
    } else {
        Brent::new(lo, f_lo, hi, f_hi).solve(
            THETA_TOL,
            THETA_ROUNDS,
            || format!("theta at target share {target}"),
            &mut probe,
        )?
    };
    Ok((root, hits))
}

/// The inputs' own nu per friction group, from which a trial's border fits search (RFC 0675): the
/// nu fitted last time, and the same for every pass, so a fit depends on the state it is made at
/// and not on the passes before it.
pub fn own_nu(inp: &Inputs, groups: &[Vec<usize>]) -> Vec<f64> {
    groups.iter().map(|goods| inp.border_nu[goods[0]]).collect()
}

/// Whether a group takes part in its class's s_c solve. `scale` is the class's s_c once solved. A
/// class left at s_c = 0 by an unsettled solve stays in it whatever nu the refit gave: s_c = 0
/// with nu > 0 would drop the class's distance cost although an s_c in (0, 1) at nu 0 may exist.
fn is_pinned(clamped: bool, nu: f64, scale: Option<f64>) -> bool {
    clamped || scale.is_some_and(|s| nu <= PIN_NU || s == 0.0)
}

/// The fit at one `epsilon`: nu per group, `d_0` and the epsilon scale per class.
pub fn fit_at_epsilon(
    inp: &Inputs,
    t: &Targets,
    epsilon: f64,
    limits: Limits,
    progress: &mut dyn FnMut(&str),
) -> Result<Trial, CalibrationError> {
    trial(inp, t, epsilon, limits, progress)
}

fn trial(
    inp: &Inputs,
    t: &Targets,
    epsilon: f64,
    limits: Limits,
    progress: &mut dyn FnMut(&str),
) -> Result<Trial, CalibrationError> {
    let groups = border::friction_groups(t.theta_class);
    let ln_d0 = class_offsets(inp, t.theta_class, t.ln_d);
    let refit_theta = t.theta_fit && epsilon > 0.0;
    let mut theta_surrogates = vec![];
    let mut inp = if refit_theta {
        fit_theta(
            inp,
            t,
            epsilon,
            &ln_d0,
            &vec![1.0; border::n_classes(t.theta_class)],
            &inp.border_nu,
            limits,
            &mut theta_surrogates,
        )?
    } else {
        inp.clone()
    };
    if refit_theta {
        progress(&format!(
            "epsilon {epsilon}: theta_2 {} at scales 1",
            inp.theta[THETA_GOOD]
        ));
    }
    let inp = &mut inp;
    let mut scale = vec![1.0; border::n_classes(t.theta_class)];
    let mut scaled = vec![false; border::n_classes(t.theta_class)];
    let mut passes = 0;
    let own = own_nu(inp, &groups);
    loop {
        let at = at_epsilon(inp, t.theta_class, t.ln_d, &ln_d0, &scale, epsilon)?;
        let (fit, held) = within(
            border::fit_border_nu_holding(
                &at,
                &groups,
                t.nu_target,
                t.icio,
                limits,
                Some(&own),
                progress,
            ),
            || {
                format!(
                    "epsilon {epsilon}: border fit at scales {scale:?}, theta_2 {}, pass {passes}",
                    inp.theta[THETA_GOOD]
                )
            },
        )?;
        let nu = fit.nu_of_goods(&at.border_nu);
        // theta_2 was fitted before the other classes' s_c and nu were known; refit it at
        // the current state so its share at nu 0 meets the target there too
        if refit_theta {
            let refit = fit_theta(
                inp,
                t,
                epsilon,
                &ln_d0,
                &scale,
                &nu,
                limits,
                &mut theta_surrogates,
            )?;
            let moved = (refit.theta[THETA_GOOD] - inp.theta[THETA_GOOD]).abs() > THETA_SETTLE;
            progress(&format!(
                "epsilon {epsilon}: theta_2 {} at the current scales",
                refit.theta[THETA_GOOD]
            ));
            if moved {
                *inp = refit;
                passes += 1;
                if passes > SCALE_PASSES {
                    return Err("theta_2 and the epsilon scales did not settle".into());
                }
                continue;
            }
        }
        // A class with groups pinned at nu 0 takes its own s_c (ADR 0376), solved on the
        // pinned groups pooled, so a per-good class has one s_c too. s_c is re-solved at the
        // refitted nu of the other groups until it settles.
        let mut moved = false;
        // epsilon 0 has no distance cost to scale
        for c in (0..border::n_classes(t.theta_class)).filter(|_| epsilon > 0.0) {
            let pinned: Vec<usize> = (0..groups.len())
                .filter(|&k| t.theta_class[groups[k][0]] == c && !fit.target[k].is_nan())
                .filter(|&k| is_pinned(fit.clamped[k], fit.nu[k], scaled[c].then_some(scale[c])))
                .collect();
            if pinned.is_empty() {
                continue;
            }
            let mut nu_k = nu.clone();
            for &g in pinned.iter().flat_map(|&k| &groups[k]) {
                nu_k[g] = 0.0;
            }
            let s = solve_scale(
                inp, t, &ln_d0, &scale, epsilon, c, &pinned, &nu_k, 1.0, limits,
            )?;
            moved |= !scaled[c] || (s - scale[c]).abs() > 10.0 * SCALE_TOL;
            scale[c] = s;
            scaled[c] = true;
            progress(&format!(
                "epsilon {epsilon}: class {c} groups {pinned:?} at nu 0, epsilon scale {s}"
            ));
        }
        if moved {
            passes += 1;
            if passes > SCALE_PASSES {
                return Err(format!("epsilon scales {scale:?} did not settle").into());
            }
            continue;
        }
        // a group held at its nu bracket is judged at the settled class scales (RFC 0422)
        if let Some(e) = held.into_iter().next() {
            return Err(e);
        }
        let (pooled, classes) = within(model_coefficients(&at, t, &nu, limits, None), || {
            format!("epsilon {epsilon}: pair values at the settled state, scales {scale:?}")
        })?;
        return Ok(Trial {
            epsilon,
            theta2: inp.theta[THETA_GOOD],
            fit,
            ln_d0,
            scale,
            pooled,
            classes,
            theta_surrogates,
        });
    }
}

/// epsilon in `[0, EPSILON_MAX]` such that the model's pooled distance coefficient equals the
/// data's, by Brent's method; the coefficient falls as epsilon rises. A model already at or
/// below the data's keeps epsilon 0. Held-out: each class's coefficient against the data's.
pub fn fit_epsilon(
    inp: &Inputs,
    t: &Targets,
    limits: Limits,
    progress: &mut dyn FnMut(&str),
) -> Result<EpsilonFit, CalibrationError> {
    fit_epsilon_cached(inp, t, limits, None, progress)
}

/// [`fit_epsilon`] replaying and storing its trials in `cache` ([`TrialCache`]); the result is
/// bit-identical to the uncached fit.
pub fn fit_epsilon_cached(
    inp: &Inputs,
    t: &Targets,
    limits: Limits,
    cache: Option<&Path>,
    progress: &mut dyn FnMut(&str),
) -> Result<EpsilonFit, CalibrationError> {
    fit_epsilon_inner(inp, t, limits, cache, None, None, None, progress)
}

/// One trial at the given `epsilon`, no search: nu, `d_0` and s_c fitted there, the pooled and
/// held-out coefficients reported as [`fit_epsilon`] does. For checking a known epsilon in
/// minutes rather than hours.
pub fn fit_epsilon_at(
    inp: &Inputs,
    t: &Targets,
    epsilon: f64,
    limits: Limits,
    cache: Option<&Path>,
    progress: &mut dyn FnMut(&str),
) -> Result<EpsilonFit, CalibrationError> {
    fit_epsilon_inner(inp, t, limits, cache, Some(epsilon), None, None, progress)
}

/// [`fit_epsilon_cached`], or [`fit_epsilon_at`] with `fixed`, writing a checkpoint per trial to
/// `log`; the result is bit-identical. Progress lines reach `live` as the trial produces them,
/// stamped with the seconds since the fit began and tagged with their epsilon, not when the
/// trial ends (the two end trials run at once, hence `Sync`); a failing trial emits its exact
/// error there at once.
pub fn fit_epsilon_logged(
    inp: &Inputs,
    t: &Targets,
    limits: Limits,
    cache: Option<&Path>,
    fixed: Option<f64>,
    log: &RunLog,
    live: &(dyn Fn(&str) + Sync),
) -> Result<EpsilonFit, CalibrationError> {
    fit_epsilon_inner(
        inp,
        t,
        limits,
        cache,
        fixed,
        Some(log),
        Some(live),
        &mut |_| {},
    )
}

/// Checks that take seconds and would otherwise fail hours into the fit: the data's coefficient
/// exists, every crossing pair has a finite distance, and the inputs price at both ends of the
/// epsilon bracket. Returns one report line per check.
pub fn preflight(inp: &Inputs, t: &Targets) -> Result<Vec<String>, String> {
    let n_c = inp.n_countries();
    let n_t = t.theta_class.len();
    let all: Vec<usize> = (0..n_t).collect();
    let (data_pooled, _) = t
        .gravity
        .coefficient(&sums(t.data_flows, n_c * n_c, n_t, &all))
        .map_err(|e| format!("preflight: the data's distance coefficient: {e}"))?;
    if !data_pooled.is_finite() {
        return Err(format!(
            "preflight: the data's distance coefficient is {data_pooled}"
        ));
    }
    // A crossing without a finite distance carries no distance cost (`ln_factor`) and is left out
    // of d_0 (`class_offsets`), as on the real pack; it is reported, not refused.
    let mut unlinked = std::collections::BTreeSet::new();
    for j in 0..inp.crossing.good.len() {
        if inp.crossing.good[j] >= n_t || inp.crossing.k[j] <= 0.0 {
            continue;
        }
        let (a, b) = pair_of(inp, j);
        if a != b && !t.ln_d[a * n_c + b].is_finite() {
            unlinked.insert((a, b));
        }
    }
    let ln_d0 = class_offsets(inp, t.theta_class, t.ln_d);
    let mut report = vec![format!("preflight: data pooled coefficient {data_pooled}")];
    if !unlinked.is_empty() {
        report.push(format!(
            "preflight: {} country pairs with crossings have no finite ln distance and carry no distance cost: {unlinked:?}",
            unlinked.len()
        ));
    }
    for eps in [0.0, EPSILON_MAX] {
        at_epsilon(
            inp,
            t.theta_class,
            t.ln_d,
            &ln_d0,
            &vec![1.0; border::n_classes(t.theta_class)],
            eps,
        )
        .map_err(|e| format!("preflight: inputs at epsilon {eps}: {e}"))?;
        report.push(format!("preflight: epsilon {eps} bracket end feasible"));
    }
    Ok(report)
}

struct Computed {
    lines: Vec<String>,
    result: Result<Option<Trial>, CalibrationError>,
    cached: bool,
}

#[allow(clippy::too_many_arguments)]
fn fit_epsilon_inner(
    inp: &Inputs,
    t: &Targets,
    limits: Limits,
    cache: Option<&Path>,
    fixed: Option<f64>,
    log: Option<&RunLog>,
    live: Option<&(dyn Fn(&str) + Sync)>,
    progress: &mut dyn FnMut(&str),
) -> Result<EpsilonFit, CalibrationError> {
    let start = std::time::Instant::now();
    let stamp = |eps: f64, l: &str| {
        let tag = if l.starts_with("epsilon ") {
            String::new()
        } else {
            format!("epsilon {eps}: ")
        };
        format!("[{:.0}s] {tag}{l}", start.elapsed().as_secs_f64())
    };
    let cache = cache.map(|dir| TrialCache::new(dir, inp, t, limits));
    let n_c = inp.n_countries();
    let n_t = t.theta_class.len();
    let all: Vec<usize> = (0..n_t).collect();
    let data_pooled = t
        .gravity
        .coefficient(&sums(t.data_flows, n_c * n_c, n_t, &all))?
        .0;
    let mut evaluations = 0;
    let mut too_little_cost = vec![];
    // A trial where no nu reaches a group's target share (its share at NU_MAX is still above
    // it) has too little distance cost: None, and f counts as the data's magnitude above.
    // Computing a trial touches nothing shared, so two can run at once; `commit` then applies
    // their progress lines, cache store and log checkpoint in the sequential order.
    let compute = |eps: f64| -> Computed {
        if let Some(hit) = cache.as_ref().and_then(|c| c.load(eps)) {
            let line = format!("epsilon {eps}: trial from the cache");
            if let Some(live) = live {
                live(&stamp(eps, &line));
            }
            return Computed {
                lines: vec![line],
                result: Ok(hit),
                cached: true,
            };
        }
        let mut lines = vec![];
        let result = match trial(inp, t, eps, limits, &mut |l| {
            if let Some(live) = live {
                live(&stamp(eps, l));
            }
            lines.push(l.to_string())
        }) {
            Ok(r) => {
                lines.push(format!(
                    "epsilon {eps}: pooled distance coefficient {} against the data's {data_pooled}",
                    r.pooled
                ));
                Ok(Some(r))
            }
            Err(CalibrationError::TooLittleCost(e)) => {
                lines.push(format!(
                    "epsilon {eps}: no nu reaches the target shares: {e}"
                ));
                Ok(None)
            }
            Err(CalibrationError::Infeasible(e)) => {
                Err(CalibrationError::Infeasible(format!("epsilon {eps}: {e}")))
            }
            Err(e) => Err(e),
        };
        if let (Some(live), Err(e)) = (live, &result) {
            live(&stamp(eps, &format!("FAILED: {e}")));
        }
        Computed {
            lines,
            result,
            cached: false,
        }
    };
    let mut commit = |eps: f64, c: Computed| -> Result<Option<Trial>, CalibrationError> {
        evaluations += 1;
        if live.is_none() {
            for l in &c.lines {
                progress(l);
            }
        }
        let result = c.result?;
        if result.is_none() {
            too_little_cost.push(eps);
        }
        if c.cached {
            return Ok(result);
        }
        if let Some(c) = &cache {
            c.store(eps, &result)?;
        }
        if let Some(l) = log {
            l.checkpoint(
                "trial",
                result
                    .as_ref()
                    .map_or(Json::Null, |r| trial_json(r, data_pooled)),
            );
        }
        Ok(result)
    };
    let f_of = |r: &Option<Trial>| {
        r.as_ref()
            .map_or(data_pooled.abs(), |r| r.pooled - data_pooled)
    };
    // The two ends of the bracket are independent; the top is committed only if the search
    // reaches it, so a wasted top trial leaves no trace.
    let (zero, mut top_ahead) = match fixed {
        Some(_) => (None, None),
        None => {
            let (z, h) = rayon::join(|| compute(0.0), || compute(EPSILON_MAX));
            (commit(0.0, z)?, Some(h))
        }
    };
    let f_lo = f_of(&zero);
    let (best, at_zero) = if let Some(eps) = fixed {
        let r = commit(eps, compute(eps))?;
        (
            r.ok_or_else(|| format!("no nu reaches the target shares at epsilon {eps}"))?,
            false,
        )
    } else if f_lo <= 0.0 {
        (zero.expect("a trial at f <= 0"), true)
    } else {
        let top = commit(
            EPSILON_MAX,
            top_ahead.take().expect("computed with the zero"),
        )?;
        let f_hi = f_of(&top);
        if f_hi > 0.0 {
            return Err(format!(
                "the pooled distance coefficient is still above the data's {data_pooled} at epsilon {EPSILON_MAX}"
            )
            .into());
        }
        let mut brent = Brent::new(0.0, f_lo, EPSILON_MAX, f_hi);
        let mut last = top;
        while let Some(x) = brent.next(EPSILON_TOL) {
            let r = commit(x, compute(x))?;
            brent.update(f_of(&r));
            if r.is_some() {
                last = r;
            }
        }
        let root = brent.root();
        if last.as_ref().map(|r| r.epsilon) != Some(root) {
            last = commit(root, compute(root))?;
        }
        (
            last.ok_or_else(|| format!("no nu reaches the target shares at epsilon {root}"))?,
            false,
        )
    };
    // The class s_c fit at the pooled root (ADR 0415): epsilon 0 has no distance cost to scale.
    let best = if at_zero {
        best
    } else {
        let eps = best.epsilon;
        fit_class_scales(inp, t, best, limits, cache.as_ref(), &mut |l| match live {
            Some(live) => live(&stamp(eps, l)),
            None => progress(l),
        })?
    };
    if let Some(l) = log {
        l.checkpoint("class_fit", trial_json(&best, data_pooled));
    }
    // a class whose data coefficient is not identified has no target, so no check (ADR 0645)
    let mut held_out = vec![];
    for c in (0..border::n_classes(t.theta_class)).filter(|&c| !best.classes[c].is_nan()) {
        let flows = sums(t.data_flows, n_c * n_c, n_t, &class_goods(t, c));
        if !t.gravity.identification(&flows)?.identified {
            continue;
        }
        let (data, data_se) = t.gravity.clustered(&flows)?;
        let model = best.classes[c];
        held_out.push(ClassCheck {
            class: c,
            model,
            data,
            data_se,
            within: (model - data).abs() <= 2.0 * data_se,
        });
    }
    Ok(EpsilonFit {
        trial: best,
        data_pooled,
        held_out,
        evaluations,
        at_zero,
        too_little_cost,
    })
}

/// The held-out checks of ADR 0415 (#707) at a fitted trial: the model's data-state pair values at
/// the trial's epsilon, scales, theta_2 and nu, against the pack's tariffs, distw and BACI flows.
pub fn held_out_checks(
    inp: &Inputs,
    t: &Targets,
    tr: &Trial,
    data: &PackData,
    limits: Limits,
) -> Result<crate::held_out::HeldOut, CalibrationError> {
    let inp = if inp.theta[THETA_GOOD] == tr.theta2 {
        inp.clone()
    } else {
        at_theta(inp, THETA_GOOD, tr.theta2)?
    };
    let at = at_epsilon(
        &inp,
        t.theta_class,
        t.ln_d,
        &tr.ln_d0,
        &tr.scale,
        tr.epsilon,
    )?;
    let nu = tr.fit.nu_of_goods(&at.border_nu);
    let (spend, supply) = border::spending_at(&at, &nu, limits)?;
    let pairs = border::data_state_pair_values(&at, &nu, &spend, &supply, limits)?;
    let (n_c, n_g) = (at.n_countries(), t.theta_class.len());
    let tariff: Vec<f64> = (0..n_c * n_c * n_g)
        .map(|k| {
            let (e, m, g) = (k / (n_c * n_g), k / n_g % n_c, k % n_g);
            data.tariff[(m * n_c + e) * 2 + data.tariff_group[g]]
        })
        .collect();
    let theta_c: Vec<f64> = (0..border::n_classes(t.theta_class))
        .map(|c| class_goods(t, c).first().map_or(f64::NAN, |&g| at.theta[g]))
        .collect();
    let ln_distw = t.gravity.ln_distw_matrix();
    let panel = crate::held_out::Panel {
        n_c,
        n_g,
        ln_distw: &ln_distw,
        tariff: &tariff,
        theta_class: t.theta_class,
    };
    Ok(crate::held_out::held_out(
        &panel,
        &pairs,
        t.data_flows,
        &theta_c,
    )?)
}

/// The countries the pack's rest of world absorbed and their GDP, if the pack has them.
#[allow(clippy::type_complexity)]
fn read_members(pack: &Path) -> Result<Option<(Vec<String>, Vec<f64>)>, String> {
    let file = pack.join("row_members.arrow");
    if !file.exists() {
        return Ok(None);
    }
    let t = Table::open(&file)?;
    Ok(Some((t.strings("code")?, t.f64("gdp")?)))
}

/// BACI flows, CEPII distw and contiguity of a pack whose last country is the rest of world:
/// flows into and out of it are the sums over its members; its distance to a country is the
/// members' mean weighted by GDP (members without a CEPII pair skipped; unweighted if the weights
/// vanish). Row-major `n` squared, the rest of world's own pair NaN in distw and contig.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn row_data(
    goods: &Goods,
    codes: &[String],
    iso3: &[String],
    iso: &IsoCodes,
    cache: &ceteris_pack::cache::Cache,
    cepii: &BTreeMap<(String, String), (f64, f64)>,
    members: &[String],
    gdp: &[f64],
    year: i64,
) -> Result<(Vec<f64>, Vec<f64>, Vec<f64>), String> {
    let n = codes.len();
    let r = n - 1;
    let mut ext: Vec<String> = codes[..r].to_vec();
    ext.extend(members.iter().cloned());
    let nc = ext.len();
    let flows = baci_flows(goods, cache, &ext, iso, year)?;
    let n_g = flows.len() / (nc * nc);
    let at = |i: usize| i.min(r);
    let mut data_flows = vec![0.0; n * n * n_g];
    for o in 0..nc {
        for d in 0..nc {
            let cell = (at(o) * n + at(d)) * n_g;
            for g in 0..n_g {
                data_flows[cell + g] += flows[(o * nc + d) * n_g + g];
            }
        }
    }
    let member_iso: Vec<String> = members
        .iter()
        .map(|c| iso.get(c).cloned().unwrap_or_else(|| c.clone()))
        .collect();
    let (mut distw, mut contig) = (vec![f64::NAN; n * n], vec![f64::NAN; n * n]);
    for o in 0..n {
        for d in (0..n).filter(|&d| d != o) {
            let pair = |k: usize| -> Option<(f64, f64, f64)> {
                let key = match (o == r, d == r) {
                    (false, false) => (iso3[o].clone(), iso3[d].clone()),
                    (false, true) => (iso3[o].clone(), member_iso[k].clone()),
                    (true, false) => (member_iso[k].clone(), iso3[d].clone()),
                    (true, true) => return None,
                };
                let w = if o == r || d == r { gdp[k] } else { 1.0 };
                cepii.get(&key).map(|&(a, b)| (a, b, w))
            };
            let found: Vec<(f64, f64, f64)> = if o == r || d == r {
                (0..members.len()).filter_map(pair).collect()
            } else {
                pair(0).into_iter().collect()
            };
            // each quantity over the members that have it, GDP-weighted (unweighted if the
            // weights vanish)
            let mean = |pick: fn(&(f64, f64, f64)) -> f64| -> f64 {
                let have: Vec<&(f64, f64, f64)> =
                    found.iter().filter(|p| pick(p).is_finite()).collect();
                let total: f64 = have.iter().map(|p| p.2).sum();
                if have.is_empty() {
                    f64::NAN
                } else if total > 0.0 {
                    have.iter().map(|p| p.2 * pick(p)).sum::<f64>() / total
                } else {
                    have.iter().map(|p| pick(p)).sum::<f64>() / have.len() as f64
                }
            };
            distw[o * n + d] = mean(|p| p.0);
            contig[o * n + d] = mean(|p| p.1);
        }
    }
    Ok((data_flows, distw, contig))
}

/// What [`Targets`] borrows besides the inputs, read from the pack and the data cache.
pub struct PackData {
    pub ln_d: Vec<f64>,
    pub gravity: Gravity,
    pub data_flows: Vec<f64>,
    /// The importer's tariff rate on the exporter's goods, `[(importer * C + exporter) * 2 + group]`
    /// (`econ_tariffs`).
    pub tariff: Vec<f64>,
    /// The tariff group of each traded good (`econ_goods`).
    pub tariff_group: Vec<usize>,
}

/// The model's country-pair distance (pop-weighted distw of the pack's provinces), the data's
/// BACI flows and the CEPII distw and contiguity of the pack's countries at the pack's origin
/// year, from the pack in `pack` and the source files in `cache`. None of it depends on the legs:
/// the graph gives the provinces' places, people and countries and the goods' tariff groups, so a
/// fit on least-iceberg legs takes them from the inputs it fits (`calibrate --iceberg-paths`,
/// ADR 0839).
pub fn pack_data(pack: &Path, cache: &ceteris_pack::cache::Cache) -> Result<PackData, String> {
    let year = ceteris_pack::manifest::year(pack)?;
    let goods = Goods::of_count(crate::benchmark::n_goods(pack)?)?;
    let codes = Table::open(&pack.join("countries.arrow"))?.strings("code")?;
    let n = codes.len();
    let (iso, _) = read_codes(&cache.open(ADMIN0)?)?;
    let iso3: Vec<String> = codes
        .iter()
        .map(|c| iso.get(c).cloned().unwrap_or_else(|| c.clone()))
        .collect();
    let cepii: BTreeMap<(String, String), (f64, f64)> =
        read_distances(&cache.open(GRAVITY)?, year)?
            .into_iter()
            .map(|r| ((r.iso3_o, r.iso3_d), (r.distw, r.contig)))
            .collect();
    // A small pack's last country is the rest of world, with the countries it absorbed in
    // `row_members` (RFC 0357); a pack without that table is read as before.
    let members = read_members(pack)?;
    let (data_flows, distw, contig) = match &members {
        None => {
            let data_flows = baci_flows(goods, cache, &codes, &iso, year)?;
            let (mut distw, mut contig) = (vec![f64::NAN; n * n], vec![f64::NAN; n * n]);
            for o in 0..n {
                for d in (0..n).filter(|&d| d != o) {
                    if let Some(&(w, c)) = cepii.get(&(iso3[o].clone(), iso3[d].clone())) {
                        (distw[o * n + d], contig[o * n + d]) = (w, c);
                    }
                }
            }
            (data_flows, distw, contig)
        }
        Some((member_codes, gdp)) => row_data(
            goods,
            &codes,
            &iso3,
            &iso,
            cache,
            &cepii,
            member_codes,
            gdp,
            year,
        )?,
    };

    let graph = Pack::load(pack, &TransportParams::default()).map_err(|e| e.to_string())?;
    let econ = EconInputs::from_pack_data(&graph, pack).map_err(|e| e.to_string())?;
    if econ.n_countries() != n {
        return Err(format!(
            "{} pack countries, {} in the economy",
            n,
            econ.n_countries()
        ));
    }
    let ln_d = econ
        .country_distw(&graph)
        .iter()
        .map(|d| libm::log(*d))
        .collect();
    let (tariff, tariff_group) = pack_tariffs(pack, &econ)?;
    Ok(PackData {
        ln_d,
        gravity: Gravity::new(n, &distw, &contig),
        data_flows,
        tariff,
        tariff_group,
    })
}

/// The pack's 2000 tariff rates by importer, exporter and tariff group (`econ_tariffs`), and the
/// tariff group of each traded good. The groups come from the goods `econ` read from
/// `econ_goods`, which holds them only as columns in packs with goods other than P2's.
pub fn pack_tariffs(pack: &Path, econ: &EconInputs) -> Result<(Vec<f64>, Vec<usize>), String> {
    let n = econ.n_countries();
    let tariffs = Table::open(&pack.join("econ_tariffs.arrow"))?;
    let (importer, exporter, group, rate) = (
        tariffs.f64("importer")?,
        tariffs.f64("exporter")?,
        tariffs.f64("group")?,
        tariffs.f64("rate")?,
    );
    let mut tariff = vec![0.0; n * n * 2];
    for r in 0..rate.len() {
        tariff[(importer[r] as usize * n + exporter[r] as usize) * 2 + group[r] as usize] = rate[r];
    }
    let goods = &econ.goods;
    let tariff_group = goods
        .traded_goods()
        .map(|g| goods.tariff_group(g))
        .collect();
    Ok((tariff, tariff_group))
}

/// The numbers of an `epsilon.json` ([`EpsilonFit::json`]) a calibration applies.
#[derive(Clone, Debug, PartialEq)]
pub struct FitFile {
    pub epsilon: f64,
    pub ln_d0: Vec<f64>,
    /// s_c per class; 1 in a file written before ADR 0375.
    pub scale: Vec<f64>,
    pub nu: Vec<f64>,
    /// theta of [`THETA_GOOD`]; `None` in a file written before RFC 0355.
    pub theta2: Option<f64>,
}

/// Reads an `epsilon.json` written by the fit.
pub fn read_fit(file: &std::path::Path) -> Result<FitFile, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let v: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    let list = |k: &str| -> Result<Vec<f64>, String> {
        v[k].as_array()
            .and_then(|a| a.iter().map(serde_json::Value::as_f64).collect())
            .ok_or(format!("{}: no numbers under \"{k}\"", file.display()))
    };
    let epsilon = v["epsilon"]
        .as_f64()
        .ok_or(format!("{}: no epsilon", file.display()))?;
    let ln_d0 = list("ln_d0")?;
    let scale = if v.get("scale").is_some() {
        list("scale")?
    } else {
        vec![1.0; ln_d0.len()]
    };
    Ok(FitFile {
        epsilon,
        ln_d0,
        scale,
        nu: list("nu")?,
        theta2: v["theta2"].as_f64(),
    })
}

impl FitFile {
    /// nu per friction group a calibration applies with this fit, `at` the inputs at the fit's
    /// distance cost ([`at_distance`]). Without `refit` it is the file's own nu. With `refit`,
    /// the pack's ICIO cross-border share per group and its ICIO flags
    /// ([`border::target_shares`]), nu is fitted on `at` to those targets as the joint fit does
    /// at a fixed epsilon, and the file's nu is not read: a pack that takes another pack's
    /// epsilon, ln d_0 and scale still runs its own border friction (RFC 0490 D1, ADR 0736). The
    /// search starts from the inputs' own nu (RFC 0675).
    pub fn border_nu(
        &self,
        at: &Inputs,
        groups: &[Vec<usize>],
        refit: Option<(&[f64], &[bool])>,
        limits: Limits,
        progress: &mut dyn FnMut(&str),
    ) -> Result<Vec<f64>, CalibrationError> {
        let Some((target, icio)) = refit else {
            return Ok(self.nu.clone());
        };
        let own = own_nu(at, groups);
        let fit =
            border::fit_border_nu_seeded(at, groups, target, icio, limits, Some(&own), progress)?;
        progress(&format!(
            "border friction: refitted at epsilon {}, share {:?}, clamped at nu 0 {:?}, {} \
             evaluations",
            self.epsilon, fit.share, fit.clamped, fit.evaluations
        ));
        Ok(fit.nu)
    }
}

/// Per root search, the points read as a surrogate (#1498).
pub fn surrogates_json(searches: &[Vec<f64>]) -> Json {
    Json::List(
        searches
            .iter()
            .map(|s| Json::List(s.iter().map(|&x| Json::Float(x)).collect()))
            .collect(),
    )
}

impl EpsilonFit {
    /// The fit as printed and written: epsilon, the pooled coefficient against the data's, the
    /// nu, the floored classes ([`Trial::floored`]) and each class's held-out check.
    pub fn json(&self) -> Json {
        let floats = |v: &[f64]| Json::List(v.iter().map(|&x| Json::Float(x)).collect());
        let t = &self.trial;
        Json::object([
            ("epsilon", Json::Float(t.epsilon)),
            ("at_zero", Json::Int(i64::from(self.at_zero))),
            ("evaluations", Json::Int(self.evaluations as i64)),
            ("too_little_cost", floats(&self.too_little_cost)),
            ("theta2", Json::Float(t.theta2)),
            ("theta_surrogates", surrogates_json(&t.theta_surrogates)),
            ("model_pooled", Json::Float(t.pooled)),
            ("data_pooled", Json::Float(self.data_pooled)),
            ("nu", floats(&t.fit.nu)),
            ("ln_d0", floats(&t.ln_d0)),
            ("scale", floats(&t.scale)),
            (
                "floored",
                Json::List(t.floored().iter().map(|&c| Json::Int(c as i64)).collect()),
            ),
            (
                "held_out",
                Json::List(
                    self.held_out
                        .iter()
                        .map(|c| {
                            Json::object([
                                ("class", Json::Int(c.class as i64)),
                                ("model", Json::Float(c.model)),
                                ("data", Json::Float(c.data)),
                                ("data_se", Json::Float(c.data_se)),
                                ("within", Json::Int(i64::from(c.within))),
                            ])
                        })
                        .collect(),
                ),
            ),
        ])
    }
}

#[cfg(test)]
mod row_members_tests {
    use super::read_members;

    /// A pack without `row_members.arrow` takes pack_data's unchanged path (RFC 0357); checked
    /// bit-for-bit on the full pack against the previous code when this table was added.
    #[test]
    fn a_pack_without_the_table_has_no_members() {
        let dir = tempfile::tempdir().unwrap();
        assert!(read_members(dir.path()).unwrap().is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fit's theta_2 within its settling of the inputs' is the inputs' (calibrated as it
    /// stands); one further off is a theta_2 the run does not take.
    #[test]
    fn a_fit_theta_within_its_settling_is_the_inputs_theta() {
        let inputs = ceteris_trade::params::GOOD2_THETA_FITTED;
        assert!(theta_matches(inputs, inputs));
        assert!(theta_matches(inputs + 0.5 * THETA_SETTLE, inputs));
        assert!(!theta_matches(inputs + 2.0 * THETA_SETTLE, inputs));
        assert!(!theta_matches(9.27, inputs));
    }

    #[test]
    fn an_unbalanced_theta_probe_is_past_the_root() {
        let root = 9.04;
        let f = |theta: f64| {
            if theta > 12.0 {
                Err(CalibrationError::Unbalanced("flat".into()))
            } else {
                Ok(0.01 * (root - theta))
            }
        };
        let (got, hits) = theta_root(f, 0.5, 12.5, |_, _| "miss".into()).unwrap();
        assert!((got - root).abs() < 1e-5, "{got}");
        assert!(
            !hits.is_empty() && hits.iter().all(|&t| t > 12.0),
            "{hits:?}"
        );
    }

    /// #1498: a search that never reads a surrogate records no hits.
    #[test]
    fn a_balanced_theta_search_records_no_surrogate() {
        let f = |theta: f64| Ok(0.01 * (9.04 - theta));
        let (_, hits) = theta_root(f, 0.5, 11.9, |_, _| "miss".into()).unwrap();
        assert!(hits.is_empty(), "{hits:?}");
    }

    #[test]
    fn an_unbalanced_lower_end_of_the_band_is_an_error() {
        let f = |_: f64| Err(CalibrationError::Unbalanced("flat".into()));
        assert!(theta_root(f, 0.5, 11.9, |_, _| "miss".into()).is_err());
    }

    /// #1256, figures of the P2 fixture. A settled class is read at the scales its last pass
    /// began with, up to 10 SCALE_TOL from its root: the full search at epsilon 0.4000029 returns
    /// class 0 with s_c 7.3e-6 from there and its coefficient 1.1e-6 of the data's away, past
    /// MET_REL but a fourteenth of the way to the band's ends. A class fitted at nu 9.9 and read
    /// at the border fit's 3.16 on a share's floor misses by 25.9 across the whole band.
    #[test]
    fn a_settled_class_meets_its_data_within_the_solvers_band_of_s_c() {
        let data = -2.519163547277782;
        assert!(!met(-2.768665368524381e-6, data));
        assert!(class_fit_met(
            -2.768665368524381e-6,
            3.822472498749008e-5,
            -3.821063447650985e-5,
            data
        ));
        assert!(class_fit_met(1e-9, 1e-9, 1e-9, data));
        // an end of the band at the data's within MET_REL is at it (s_c next to 0 or SCALE_MAX)
        assert!(class_fit_met(-4e-6, -1e-7, -4.2e-5, data));
        assert!(!class_fit_met(-4e-6, -3e-6, -4.2e-5, data));
        assert!(!class_fit_met(4e-5, 8e-5, 3e-6, data));
        assert!(!class_fit_met(
            25.90151316161871,
            25.901618829857277,
            25.90140750986938,
            -67.08214744978841
        ));
    }

    /// #917: the flagship of 2026-12-01 (run-20261201T151213Z) stopped at epsilon 0.3597 on
    /// class 3 short at scale 0 by 3.0e-9 of a 0.2583 target, 1.2e-8 of it.
    #[test]
    fn a_miss_at_the_solvers_noise_is_met_at_the_end() {
        let (f_lo, target) = (-0.00000000301639720812642, 0.258297870570);
        assert!(floor_met(3, f_lo, target).is_ok());
        assert!(floor_met(3, -1e-3, target).is_err());
        assert!(floor_met(3, 1e-3, target).is_ok());
        // theta's band: an end within MET_REL of the target is the root, a wider miss an error
        let shifted = |by: f64| move |theta: f64| Ok(0.01 * (THETA_BAND.0 - theta) + by);
        assert_eq!(
            theta_root(shifted(-1e-8), 0.25, 11.9, |_, _| "miss".into())
                .unwrap()
                .0,
            THETA_BAND.0
        );
        assert!(theta_root(shifted(-1e-3), 0.25, 11.9, |_, _| "miss".into()).is_err());
    }

    /// #928: the flagship of 2026-12-02 (run-20261202T004133Z) stopped at epsilon 0.3895 on
    /// class 2: s_c at 5.6e-8, its coefficient 0.0138 below the data's and falling in s_c, its
    /// share met. No halving of the Newton step kept s_c in [0, SCALE_MAX]; the class takes s_c 0
    /// with its nu at the share, as `held_root` gives a class short at s_c 0.
    #[test]
    fn a_coefficient_below_the_data_at_s_c_zero_takes_the_floor() {
        let residual = |x: &[f64]| -> Result<Vec<f64>, CalibrationError> {
            Ok(vec![
                -0.013835563346393576 - 0.01 * x[0] + 0.002 * (x[1] - 0.4099),
                0.8 * (0.4099 - x[1]) - 0.05 * x[0],
            ])
        };
        for start in [
            vec![5.5889382413726375e-8, 0.4099007743624449],
            vec![0.0, 0.4099007743624449],
            vec![0.3, 0.2],
        ] {
            let Joint::Root(x) = joint_newton(residual, start.clone()).unwrap() else {
                panic!("{start:?}");
            };
            assert_eq!(x[0], 0.0, "{start:?}");
            assert!((x[1] - 0.4099).abs() < 1e-9, "{start:?}: {x:?}");
        }
    }

    /// #1974: the full map of 2026-12-30 stopped at epsilon 0.3899 on class 2 at s_c 8.5e-8, its coefficient 0.0188 below the
    /// data's. Each halved step kept s_c above 0 and reduced the residual a little, down to a move under SCALE_TOL, which the
    /// search took for its root. A step that short only because the bracket cut it goes to the floor.
    #[test]
    fn halved_steps_that_creep_to_s_c_zero_take_the_floor() {
        for k in 0..200 {
            let slope = 0.05 * libm::pow(1.03, f64::from(k));
            let residual = |x: &[f64]| -> Result<Vec<f64>, CalibrationError> {
                Ok(vec![
                    -0.0188 - slope * x[0] + 0.002 * (x[1] - 0.4026),
                    0.8 * (0.4026 - x[1]) - 0.05 * x[0],
                ])
            };
            for start in [vec![1.0, 0.1052], vec![0.0474, 0.4], vec![1.5e-6, 0.4026]] {
                let Joint::Root(x) = joint_newton(residual, start.clone()).unwrap() else {
                    panic!("{slope} {start:?}");
                };
                assert_eq!(x[0], 0.0, "{slope} {start:?}");
                assert!((x[1] - 0.4026).abs() < 1e-9, "{slope} {start:?}: {x:?}");
            }
        }
    }

    /// RFC 0688: the search for s_c goes out from where it starts and brackets the root without
    /// probing the far end of [0, SCALE_MAX]; a root at or below 0 is the floor, one past the top
    /// the top, and s_c without a value are past the root, or the cap where none has one below 0.
    #[test]
    fn the_scale_search_goes_outwards_from_its_start() {
        let search = |start: f64, f: &dyn Fn(f64) -> Option<f64>| {
            let mut probed = vec![];
            let found = outward(start, |s| {
                probed.push(s);
                Ok(f(s))
            })
            .unwrap();
            (found, probed)
        };
        let to_root = |found: Outward, f: &dyn Fn(f64) -> Option<f64>| {
            let Outward::Inside(mut brent) = found else {
                panic!("no bracket");
            };
            brent
                .solve(SCALE_TOL, SCALE_ROUNDS, String::new, |s| {
                    Ok::<_, CalibrationError>(f(s).unwrap())
                })
                .unwrap()
        };
        for (start, root) in [
            (1.0, 1.02),
            (1.0, 1.3),
            (1.0, 0.3),
            (0.0, 0.001),
            (3.9, 4.0 - 1e-3),
        ] {
            let f = |s: f64| Some(root - s);
            let (found, probed) = search(start, &f);
            let far = 8.0 * (root - start).abs().max(SCALE_WARM);
            assert!(
                probed.iter().all(|s| (s - start).abs() <= far),
                "{start} {root}: {probed:?}"
            );
            assert!(
                (to_root(found, &f) - root).abs() <= SCALE_TOL,
                "{start} {root}"
            );
        }
        assert!(matches!(search(0.6, &|s| Some(-s)).0, Outward::Floor));
        assert!(matches!(search(0.6, &|s| Some(5.0 - s)).0, Outward::Top(f) if f == 1.0));
        // no value from 1.1 on: the root below it, or none
        let cut = |root: f64| move |s: f64| (s < 1.1).then_some(root - s);
        let (found, probed) = search(1.08, &cut(1.05));
        assert!(probed.len() < 10, "{probed:?}");
        assert!((to_root(found, &cut(1.05)) - 1.05).abs() <= SCALE_TOL);
        assert!(matches!(search(1.08, &cut(2.0)).0, Outward::Cap));
    }

    /// #931: a coefficient and a share that answer s_c and nu almost alike (the Jacobian's
    /// determinant 1.6e-4 of its scale, as class 3 on the P2 fixture at epsilon 0.39), with
    /// curvature along the valley: the reduced solve finds the root, the nu at its share, and
    /// gives P179's floor and the error past SCALE_MAX as `held_root` does; a nu taken
    /// below 0 above the root caps the search there, and one below 0 throughout is returned.
    #[test]
    fn the_reduced_solve_finds_a_root_in_a_near_singular_valley() {
        let bent = |root: f64, nu: f64, bend: f64| {
            move |x: &[f64]| -> Result<Vec<f64>, CalibrationError> {
                let nu_of = nu - 0.0307 * (x[0] - root) + bend * (x[0] - root).powi(2);
                Ok(vec![
                    -0.8207 * (x[0] - root) - 26.71 * (x[1] - nu_of)
                        + 26.71 * 0.0307 * (x[0] - root)
                        - 0.0063 * (x[0] - root),
                    -0.025 * (x[1] - nu_of),
                ])
            }
        };
        let valley = |root: f64| bent(root, 0.2, 0.01);
        let Joint::Root(x) =
            reduced_root(valley(1.0256), vec![1.1389, 0.1966], -2.7, &[0.2], "c").unwrap()
        else {
            panic!("interior");
        };
        assert!((x[0] - 1.0256).abs() < 1e-5, "{x:?}");
        assert!((x[1] - 0.2).abs() < 1e-6, "{x:?}");
        let Joint::Root(x) = reduced_root(valley(-0.5), vec![1.0, 0.2], -2.7, &[0.2], "c").unwrap()
        else {
            panic!("floor");
        };
        assert_eq!(x[0], 0.0);
        assert!(matches!(
            reduced_root(valley(5.0), vec![1.0, 0.2], -2.7, &[0.2], "c"),
            Ok(Joint::Above(..))
        ));
        // the shares take nu below 0 at SCALE_MAX, above the root: the cap is searched below it
        let Joint::Root(x) =
            reduced_root(bent(1.0, 0.2, -0.02), vec![1.0, 0.2], -2.7, &[0.2], "c").unwrap()
        else {
            panic!("below the cap");
        };
        assert!((x[0] - 1.0).abs() < 1e-5, "{x:?}");
        // nu below 0 at the root and at s_c 0: the groups are returned
        assert_eq!(
            reduced_root(bent(1.0, -0.05, -0.02), vec![1.0, 0.0], -2.7, &[0.2], "c").unwrap(),
            Joint::Below(vec![0])
        );
    }

    /// A share on its floor: no step moves it, so nu is not identified. Within MET_REL of its
    /// target it settles where it stands; further off it is the singular Jacobian's error (#973).
    #[test]
    fn a_share_met_on_its_floor_settles_where_it_stands() {
        let floor = |gap: f64| {
            move |_: &[f64]| -> Result<Vec<f64>, CalibrationError> { Ok(vec![0.0, gap]) }
        };
        let target = 0.0272;
        let (x, r) = nu_newton(floor(1e-12), vec![0.5, 3.0], &[target], "c")
            .unwrap()
            .unwrap();
        assert_eq!((x, r[1]), (vec![0.5, 3.0], 1e-12));
        assert!(nu_newton(floor(1e-3), vec![0.5, 3.0], &[target], "c").is_err());
    }

    /// An interior root is the joint root; a nu whose full step goes below 0 is returned; a
    /// coefficient that rises in s_c at the floor is an error, not the floor.
    #[test]
    fn the_joint_newton_keeps_interior_roots_and_its_bounds() {
        let interior = |x: &[f64]| -> Result<Vec<f64>, CalibrationError> {
            Ok(vec![
                0.001 - 0.01 * x[0] + 0.002 * (x[1] - 0.4),
                0.8 * (0.4 - x[1]) - 0.05 * x[0],
            ])
        };
        let Joint::Root(x) = joint_newton(interior, vec![0.0, 0.3]).unwrap() else {
            panic!("interior");
        };
        // s_c = 0.001 / 0.010125, nu = 0.4 - s_c / 16
        assert!((x[0] - 0.001 / 0.010125).abs() < 1e-9, "{x:?}");
        assert!((x[1] - (0.4 - x[0] / 16.0)).abs() < 1e-9, "{x:?}");
        let below = |x: &[f64]| -> Result<Vec<f64>, CalibrationError> {
            Ok(vec![0.001 - 0.01 * x[0], -0.5 - x[1], 0.1 - x[2]])
        };
        assert_eq!(
            joint_newton(below, vec![0.5, 0.2, 0.2]).unwrap(),
            Joint::Below(vec![0])
        );
        let rising = |x: &[f64]| -> Result<Vec<f64>, CalibrationError> {
            Ok(vec![0.0138 + 0.01 * x[0], 0.8 * (0.41 - x[1])])
        };
        let Joint::Unsettled(x) = joint_newton(rising, vec![5.6e-8, 0.41]).unwrap() else {
            panic!("rising");
        };
        assert!(matches!(
            reduced_root(rising, x, -0.75, &[0.41], "c"),
            Ok(Joint::Above(..))
        ));
    }

    #[test]
    fn a_class_at_scale_zero_is_resolved_whatever_its_nu() {
        // first pass, unsettled: only a clamped group is in the solve
        assert!(is_pinned(true, 0.0, None));
        assert!(!is_pinned(false, 0.3, None));
        // settled: pinned by nu, or by s_c = 0 even at nu above PIN_NU (was dropped)
        assert!(is_pinned(false, 0.0, Some(0.5)));
        assert!(!is_pinned(false, 0.3, Some(0.5)));
        assert!(is_pinned(false, 0.3, Some(0.0)));
    }
}
