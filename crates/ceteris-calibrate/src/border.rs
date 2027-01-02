//! The border friction (P05; ADRs 0092, 0276; `specs/econ/SPEC.md`, Calibration): one nu per
//! friction group, a theta class's goods (fuels and mining, once one class, have a class each).
//! nu solves, given theta, the cross-border share of the group's goods in
//! ICIO 2000.
//!
//! The moment of a group is the share of the ICIO economies' use of its goods that comes from
//! abroad, sum over those economies and goods of (1 - home share) absorption over sum of
//! absorption: from `econ_home_shares.arrow` for the target ([`target_shares`]), and from the
//! value the model's destinations buy, at origin prices, for the model ([`cross_border_shares`]).
//! Each evaluation is stage 2 of ADR 0089 (the scaling that makes every origin sell its output)
//! at stage 1's spending of the data state, held for every trial: a group's share then depends
//! on its own nu only, and the groups are 1-D roots, found together by Brent's method in nu.

use std::path::Path;

use ceteris_reference::io::{Inputs, Mat};
use ceteris_reference::model::Model;

use crate::epsilon::MET_REL;
use crate::steady::{self, CalibrationError, Limits};
use crate::write::Table;

pub use ceteris_trade::N_CLASSES;
/// The bracket of nu searched: no friction, and a friction ten times the good's value, which cuts
/// the frictionless kernel to 9e-4 at theta 2.91 and 2e-18 at 16.91.
pub const NU_MAX: f64 = 10.0;
/// Brent ends when every group's bracket is this narrow in nu on the computed shares. The root
/// itself is known only to the scaling's noise in the share over the share's slope in nu: on the
/// fixture about 7e-9 for class 3, whose share moves by 2.7e-7 per unit nu (the scaling stops
/// at 1e-13, which leaves about 1e-15 in that share), and 2e-10 or better for the others.
pub const NU_TOL: f64 = 1e-9;
/// Halvings of the upper end of a group's bracket where the scaling fails there.
pub const MAX_HALVINGS: usize = 10;
/// Rounds of Brent's method before the fit gives up.
pub const MAX_ROUNDS: usize = 200;
/// The fit's data state is settled when, from one round to the next, every group's nu moves by
/// at most this (ten brackets of [`NU_TOL`], above the root's resolution of a flat share), or
/// its share at the fitted nu moves by at most [`STATE_SHARE_TOL`] once the spending is taken
/// there (the scaling's noise, below which nu cannot be told).
pub const STATE_TOL: f64 = 1e-8;
pub const STATE_SHARE_TOL: f64 = 1e-13;
/// Rounds of fit and spending before the fit gives up.
pub const STATE_ROUNDS: usize = 20;

/// How many theta classes the traded goods fall in, no fewer than the [`N_CLASSES`] of the ten goods.
pub fn n_classes(theta_class: &[usize]) -> usize {
    (theta_class.iter().max()).map_or(N_CLASSES, |&c| N_CLASSES.max(c + 1))
}

/// The goods of each theta class, `theta_class` given per traded good; classes without goods
/// are left out.
pub fn class_groups(theta_class: &[usize]) -> Vec<Vec<usize>> {
    (0..n_classes(theta_class))
        .map(|c| {
            (0..theta_class.len())
                .filter(|&g| theta_class[g] == c)
                .collect()
        })
        .filter(|goods: &Vec<usize>| !goods.is_empty())
        .collect()
}

/// The friction groups: the goods of each theta class.
pub fn friction_groups(theta_class: &[usize]) -> Vec<Vec<usize>> {
    class_groups(theta_class)
}

/// The P05 of each friction group and the moments at it.
#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    /// The goods of each group.
    pub groups: Vec<Vec<usize>>,
    pub nu: Vec<f64>,
    pub target: Vec<f64>,
    /// The model's share at `nu`, stage 1 at the data state.
    pub share: Vec<f64>,
    /// Evaluations, each one scaling of every good: the bracket's ends, the rounds and the
    /// share at the result.
    pub evaluations: usize,
    /// Groups whose target is above their share at nu 0, held at nu = 0 (ADR 0092, Amendment
    /// 2026-10-30); `share` then falls short of `target`.
    pub clamped: Vec<bool>,
}

impl Fit {
    /// The border friction of every good: its group's nu, `own` for a good in no group.
    pub fn nu_of_goods(&self, own: &[f64]) -> Vec<f64> {
        nu_of_goods(&self.groups, &self.nu, own)
    }
}

/// The border friction of every good, `nu` per group of `groups`, `own` for a good in no group.
pub fn nu_of_goods(groups: &[Vec<usize>], nu: &[f64], own: &[f64]) -> Vec<f64> {
    let mut out = own.to_vec();
    for (goods, &v) in groups.iter().zip(nu) {
        for &g in goods {
            out[g] = v;
        }
    }
    out
}

/// The inputs with every crossing at the border friction `nu` of its good (one per good) in place
/// of the inputs' own (`Inputs::border_nu`): K scaled by ((1 + nu) / (1 + nu_0))^-theta, the share
/// of units arriving by (1 + nu_0) / (1 + nu), and the base buyer prices (sourcing at prices 1)
/// and their selection constants Gamma (ADR 0200) recomputed; the inputs as they are at their
/// own nu.
pub fn at_border_nu(inp: &Inputs, nu: &[f64]) -> Result<Inputs, String> {
    let n_g = inp.n_goods();
    if inp.border_nu.len() != n_g || nu.len() != n_g {
        return Err(format!(
            "{} border frictions in the inputs and {} given, not one per good of {n_g}",
            inp.border_nu.len(),
            nu.len()
        ));
    }
    if nu.iter().any(|v| !(v.is_finite() && *v >= 0.0)) {
        return Err(format!(
            "border friction must be finite and nonnegative: {nu:?}"
        ));
    }
    let mut out = inp.clone();
    if nu == inp.border_nu.as_slice() {
        return Ok(out);
    }
    let cro = &mut out.crossing;
    for j in 0..cro.good.len() {
        let g = cro.good[j];
        let ratio = (1.0 + nu[g]) / (1.0 + inp.border_nu[g]);
        cro.k[j] *= libm::pow(ratio, -inp.theta[g]);
        cro.inv_loss[j] /= ratio;
    }
    out.border_nu = nu.to_vec();
    reprice(&mut out)?;
    Ok(out)
}

/// Base buyer prices (sourcing at prices 1) and selection constants Gamma (ADR 0200) of the
/// inputs' own crossings.
pub(crate) fn reprice(out: &mut Inputs) -> Result<(), String> {
    let ones = Mat::filled(out.n_provinces(), out.n_goods(), 1.0);
    let src = Model::physical(out)?.sourcing(&ones);
    let mut gamma = Mat::filled(out.n_provinces(), out.n_goods(), 1.0);
    for p in 0..out.n_provinces() {
        for g in (0..out.n_goods()).filter(|&g| out.traded[g]) {
            let (q, ces) = (src.index[(p, g)], src.ces[(p, g)]);
            out.base_price[(p, g)] = q;
            if q.is_finite() && ces.is_finite() {
                gamma[(p, g)] = q / ces;
            }
        }
    }
    out.gamma = Some(gamma);
    Ok(())
}

/// The group of every good of `n_goods`, if any.
fn group_of(groups: &[Vec<usize>], n_goods: usize) -> Result<Vec<Option<usize>>, String> {
    let mut of = vec![None; n_goods];
    for (k, goods) in groups.iter().enumerate() {
        for &g in goods {
            if g >= n_goods || of[g].is_some() {
                return Err(format!("good {g} is not a good, or in two friction groups"));
            }
            of[g] = Some(k);
        }
    }
    Ok(of)
}

fn ratio(abroad: &[f64], total: &[f64]) -> Vec<f64> {
    abroad
        .iter()
        .zip(total)
        .map(|(&a, &t)| if t > 0.0 { a / t } else { f64::NAN })
        .collect()
}

/// The cross-border share of each group of `groups` over the countries flagged `icio`: the value
/// the destinations of those countries buy from other countries over all they buy, at origin
/// prices (net of tariffs), for spending `spend` (P, G) at posted prices `price` (P, G). A group
/// without purchases in those countries has NaN.
pub fn cross_border_shares(
    inp: &Inputs,
    price: &Mat,
    spend: &Mat,
    icio: &[bool],
    groups: &[Vec<usize>],
) -> Result<Vec<f64>, String> {
    let b = bought(inp, price, spend, icio, groups)?;
    Ok(ratio(&b.abroad, &b.total))
}

/// The value bought from abroad and the total value of each group, as [`cross_border_shares`]
/// divides them.
pub fn cross_border_parts(
    inp: &Inputs,
    price: &Mat,
    spend: &Mat,
    icio: &[bool],
    groups: &[Vec<usize>],
) -> Result<(Vec<f64>, Vec<f64>), String> {
    let b = bought(inp, price, spend, icio, groups)?;
    Ok((b.abroad, b.total))
}

/// [`cross_border_parts`] and the country-pair values they are summed from.
struct Bought {
    abroad: Vec<f64>,
    total: Vec<f64>,
    pairs: Vec<f64>,
}

fn bought(
    inp: &Inputs,
    price: &Mat,
    spend: &Mat,
    icio: &[bool],
    groups: &[Vec<usize>],
) -> Result<Bought, String> {
    let m = Model::new(inp)?;
    let (n_p, n_g, n_c) = (inp.n_provinces(), inp.n_goods(), inp.n_countries());
    if icio.len() != n_c {
        return Err(format!("{} ICIO flags for {n_c} countries", icio.len()));
    }
    let of = group_of(groups, n_g)?;
    let src = m.sourcing(price);
    let flows = m.flows(price, spend, &src);
    let (mut abroad, mut total) = (vec![0.0; groups.len()], vec![0.0; groups.len()]);
    for g in (0..n_g).filter(|&g| inp.traded[g]) {
        let Some(k) = of[g] else { continue };
        for e in 0..n_c {
            for i in (0..n_c).filter(|&i| icio[i]) {
                let v = flows.pair_value[(e * n_c + i) * n_g + g];
                total[k] += v;
                if e != i {
                    abroad[k] += v;
                }
            }
        }
        // what each destination buys from its own province, which the pairs leave out
        for p in (0..n_p).filter(|&p| icio[inp.province_country[p]]) {
            let i = g * n_p + p;
            if src.phi[i] > 0.0 {
                total[k] += src.w[i] * spend[(p, g)] / src.phi[i];
            }
        }
    }
    Ok(Bought {
        abroad,
        total,
        pairs: flows.pair_value,
    })
}

/// ICIO 2000 cross-border share of each group of `groups` (`econ_home_shares.arrow` of `pack`):
/// absorption weighted over the ICIO economies. Also returns the ICIO flag of every pack country.
pub fn target_shares(pack: &Path, groups: &[Vec<usize>]) -> Result<(Vec<f64>, Vec<bool>), String> {
    let t = Table::open(&pack.join("econ_home_shares.arrow"))?;
    let (country, good) = (t.usize("country")?, t.usize("good")?);
    let (share, absorption, icio) = (t.f64("home_share")?, t.f64("absorption")?, t.bool("icio")?);
    let n_c = country.iter().max().map_or(0, |c| c + 1);
    let n_g = good.iter().max().map_or(0, |g| g + 1);
    // one row per country and traded good: check the grid before sizing anything by its ids
    if n_c.checked_mul(n_g) != Some(country.len()) {
        return Err(format!(
            "econ_home_shares: {} rows for {n_c} countries and {n_g} goods; expected one row per \
             country and good",
            country.len()
        ));
    }
    let of = group_of(
        groups,
        n_g.max(groups.iter().flatten().max().map_or(0, |g| g + 1)),
    )?;
    let mut flag = vec![false; n_c];
    let (mut abroad, mut total) = (vec![0.0; groups.len()], vec![0.0; groups.len()]);
    for r in 0..country.len() {
        flag[country[r]] = icio[r];
        // an ICIO economy without use of the good has a NaN share and no weight
        if let Some(k) = of[good[r]]
            && icio[r]
            && absorption[r] > 0.0
        {
            total[k] += absorption[r];
            abroad[k] += (1.0 - share[r]) * absorption[r];
        }
    }
    Ok((ratio(&abroad, &total), flag))
}

/// A country's home share and use in million dollars of each traded good in ICIO 2000; `None` where ICIO doesn't have the country.
pub type HomeShares = Option<Vec<(f64, f64)>>;

/// The [`HomeShares`] of every country of `pack` (`econ_home_shares.arrow`).
pub fn home_shares(pack: &Path) -> Result<Vec<HomeShares>, String> {
    let t = Table::open(&pack.join("econ_home_shares.arrow"))?;
    let (country, good) = (t.usize("country")?, t.usize("good")?);
    let (share, absorption, icio) = (t.f64("home_share")?, t.f64("absorption")?, t.bool("icio")?);
    let n_c = crate::benchmark::codes(pack)?.len();
    let mut out: Vec<HomeShares> = vec![None; n_c];
    for r in 0..country.len() {
        let of = out
            .get_mut(country[r])
            .ok_or("econ_home_shares: no such country")?;
        if icio[r] {
            let of = of.get_or_insert_default();
            if of.len() != good[r] {
                return Err("econ_home_shares: goods out of order".into());
            }
            of.push((share[r], absorption[r]));
        }
    }
    Ok(out)
}

/// Why an evaluation of the shares failed: the scaling of stage 2 (it did not converge or left
/// f64), which a smaller nu may cure, or anything else.
enum Failure {
    Scaling(CalibrationError),
    Other(CalibrationError),
}

impl From<Failure> for CalibrationError {
    fn from(f: Failure) -> Self {
        match f {
            Failure::Scaling(e) | Failure::Other(e) => e,
        }
    }
}

/// Shares of every group at border frictions `nu` (per good), stage 2 at `spend` and `supply`
/// (P, G), the scaling started from `start`; and the scaling's log weights.
#[allow(clippy::too_many_arguments)]
fn shares_at(
    inp: &Inputs,
    nu: &[f64],
    groups: &[Vec<usize>],
    spend: &Mat,
    supply: &Mat,
    icio: &[bool],
    start: Option<&Mat>,
    limits: Limits,
) -> Result<(Vec<f64>, Mat), Failure> {
    let other = |e: String| Failure::Other(e.into());
    let (at, price, scaling) = solve_at(inp, nu, spend, supply, start, limits)?;
    let share = cross_border_shares(&at, &price, spend, icio, groups).map_err(other)?;
    Ok((share, scaling.log_weight))
}

/// The inputs at border frictions `nu` (per good), and stage 2's posted prices and log weights.
fn solve_at(
    inp: &Inputs,
    nu: &[f64],
    spend: &Mat,
    supply: &Mat,
    start: Option<&Mat>,
    limits: Limits,
) -> Result<(Inputs, Mat, steady::Scaling), Failure> {
    let other = |e: String| Failure::Other(e.into());
    let at = at_border_nu(inp, nu).map_err(other)?;
    let m = Model::new(&at).map_err(other)?;
    let scaling = steady::sinkhorn_plateau(
        &m,
        spend,
        supply,
        start,
        limits.max_sweeps,
        steady::SINKHORN_TOL,
        limits.newton,
    )
    .map_err(Failure::Scaling)?;
    let (n_p, n_g) = (at.n_provinces(), at.n_goods());
    let lw = &scaling.log_weight;
    let mut top = vec![f64::NEG_INFINITY; n_g];
    for p in 0..n_p {
        for (g, t) in top.iter_mut().enumerate() {
            if at.traded[g] && at.active[p][g] {
                *t = t.max(lw[(p, g)]);
            }
        }
    }
    let price = Mat::from_fn(n_p, n_g, |p, g| {
        if at.traded[g] && at.active[p][g] {
            libm::exp(-(lw[(p, g)] - top[g]) / at.theta[g])
        } else {
            1.0
        }
    });
    Ok((at, price, scaling))
}

/// Country-pair value by good, `[(exporter * C + importer) * G + g]`, at border frictions `nu`
/// (per good) and stage 2 at the stage 1 spending of the data state of `inp`; domestic pairs
/// are not in it.
pub fn data_state_pair_values(
    inp: &Inputs,
    nu: &[f64],
    spend: &Mat,
    supply: &Mat,
    limits: Limits,
) -> Result<Vec<f64>, CalibrationError> {
    let (at, price, _) = solve_at(inp, nu, spend, supply, None, limits)?;
    let m = Model::new(&at)?;
    let src = m.sourcing(&price);
    Ok(m.flows(&price, spend, &src).pair_value)
}

/// [`cross_border_parts`] at border frictions `nu` (per good), at the stage 1 spending of the data
/// state of `inp`, as [`data_state_shares`] evaluates it.
pub fn data_state_parts(
    inp: &Inputs,
    nu: &[f64],
    groups: &[Vec<usize>],
    icio: &[bool],
    limits: Limits,
) -> Result<(Vec<f64>, Vec<f64>), CalibrationError> {
    let p = data_state_parts_from(inp, nu, groups, icio, limits, None)?;
    Ok((p.abroad, p.total))
}

/// The scalings of one [`data_state_parts_from`] evaluation: log weights for a later evaluation's
/// start, and the sweeps each took.
pub struct Reference {
    pub data_log_weight: Mat,
    pub final_log_weight: Mat,
    pub data_sweeps: Vec<usize>,
    pub final_sweeps: usize,
}

pub struct Parts {
    pub abroad: Vec<f64>,
    pub total: Vec<f64>,
    /// Country-pair value by good, as [`data_state_pair_values`].
    pub pairs: Vec<f64>,
    pub reference: Reference,
}

/// [`data_state_parts`] with the data state's first scaling and the final scaling started from
/// `start` (RFC 0361 D5), cold where None.
pub fn data_state_parts_from(
    inp: &Inputs,
    nu: &[f64],
    groups: &[Vec<usize>],
    icio: &[bool],
    limits: Limits,
    start: Option<&Reference>,
) -> Result<Parts, CalibrationError> {
    let d = steady::data_state_spending_from(
        &at_border_nu(inp, nu)?,
        limits,
        start.map(|r| &r.data_log_weight),
    )?;
    let (at, price, scaling) = solve_at(
        inp,
        nu,
        &d.spend,
        &d.sales,
        start.map(|r| &r.final_log_weight),
        limits,
    )?;
    let b = bought(&at, &price, &d.spend, icio, groups)?;
    Ok(Parts {
        abroad: b.abroad,
        total: b.total,
        pairs: b.pairs,
        reference: Reference {
            data_log_weight: d.log_weight,
            final_log_weight: scaling.log_weight,
            data_sweeps: d.sweeps,
            final_sweeps: scaling.sweeps,
        },
    })
}

/// The cross-border share of every group at border frictions `nu` (per good), over the countries
/// flagged `icio`: stage 2 at the stage 1 spending of the data state of `inp`, as the fit
/// evaluates it.
pub fn data_state_shares(
    inp: &Inputs,
    nu: &[f64],
    groups: &[Vec<usize>],
    icio: &[bool],
    limits: Limits,
) -> Result<Vec<f64>, CalibrationError> {
    let (spend, supply) = spending_at(inp, nu, limits)?;
    Ok(shares_at(inp, nu, groups, &spend, &supply, icio, None, limits)?.0)
}

/// [`steady::data_state_spending`] of `inp` at border frictions `nu` (per good): rebates and the
/// final demand balance follow the sourcing, so the data state is one per nu.
pub fn spending_at(
    inp: &Inputs,
    nu: &[f64],
    limits: Limits,
) -> Result<(Mat, Mat), CalibrationError> {
    steady::data_state_spending(&at_border_nu(inp, nu)?, limits)
}
/// Brent's method (Brent 1973, `zeroin`) on one bracket, driven from outside: [`Brent::next`]
/// names the point to evaluate, [`Brent::update`] takes f there, so several brackets can share
/// one evaluation.
#[derive(Clone, Debug)]
pub(crate) struct Brent {
    a: f64,
    b: f64,
    c: f64,
    fa: f64,
    fb: f64,
    fc: f64,
    d: f64,
    e: f64,
}

impl Brent {
    /// A bracket [a, b] with f(a) and f(b) of opposite signs (or one of them zero).
    pub(crate) fn new(a: f64, fa: f64, b: f64, fb: f64) -> Brent {
        Brent {
            a,
            b,
            c: a,
            fa,
            fb,
            fc: fa,
            d: b - a,
            e: b - a,
        }
    }

    /// The point to evaluate next, or None once the root is within `tol` (half-width about
    /// `tol` / 2 plus rounding).
    pub(crate) fn next(&mut self, tol: f64) -> Option<f64> {
        if self.fb * self.fc > 0.0 {
            (self.c, self.fc) = (self.a, self.fa);
            self.d = self.b - self.a;
            self.e = self.d;
        }
        if self.fc.abs() < self.fb.abs() {
            (self.a, self.fa) = (self.b, self.fb);
            (self.b, self.fb) = (self.c, self.fc);
            (self.c, self.fc) = (self.a, self.fa);
        }
        let tol1 = 2.0 * f64::EPSILON * self.b.abs() + 0.5 * tol;
        let xm = 0.5 * (self.c - self.b);
        if xm.abs() <= tol1 || self.fb == 0.0 {
            return None;
        }
        if self.e.abs() >= tol1 && self.fa.abs() > self.fb.abs() {
            let s = self.fb / self.fa;
            let (mut p, mut q) = if self.a == self.c {
                (2.0 * xm * s, 1.0 - s)
            } else {
                let (q, r) = (self.fa / self.fc, self.fb / self.fc);
                (
                    s * (2.0 * xm * q * (q - r) - (self.b - self.a) * (r - 1.0)),
                    (q - 1.0) * (r - 1.0) * (s - 1.0),
                )
            };
            if p > 0.0 {
                q = -q;
            }
            p = p.abs();
            if 2.0 * p < (3.0 * xm * q - (tol1 * q).abs()).min((self.e * q).abs()) {
                self.e = self.d;
                self.d = p / q;
            } else {
                self.d = xm;
                self.e = xm;
            }
        } else {
            self.d = xm;
            self.e = xm;
        }
        (self.a, self.fa) = (self.b, self.fb);
        self.b += if self.d.abs() > tol1 {
            self.d
        } else {
            tol1.copysign(xm)
        };
        Some(self.b)
    }

    pub(crate) fn update(&mut self, fb: f64) {
        self.fb = fb;
    }

    pub(crate) fn root(&self) -> f64 {
        self.b
    }

    /// The root within `tol`, `f` evaluated at each point [`Brent::next`] names, in at most
    /// `rounds` evaluations. A bracket still wider than `tol` at the cap is an error that names
    /// `what`, not its last point (#1452).
    pub(crate) fn solve<E: From<CalibrationError>>(
        &mut self,
        tol: f64,
        rounds: usize,
        what: impl FnOnce() -> String,
        mut f: impl FnMut(f64) -> Result<f64, E>,
    ) -> Result<f64, E> {
        for _ in 0..rounds {
            let Some(x) = self.next(tol) else {
                return Ok(self.b);
            };
            self.fb = f(x)?;
        }
        self.settled(tol, rounds, what).map_err(E::from)
    }

    /// After the last of `rounds` evaluations: the root if the bracket is within `tol`, an
    /// error that names `what` otherwise. Only a settled bracket takes [`Brent::next`]'s step,
    /// so an error reports the last point evaluated.
    pub(crate) fn settled(
        &mut self,
        tol: f64,
        rounds: usize,
        what: impl FnOnce() -> String,
    ) -> Result<f64, CalibrationError> {
        let mut probe = self.clone();
        if probe.next(tol).is_none() {
            *self = probe;
            return Ok(self.b);
        }
        Err(CalibrationError::Unconverged(format!(
            "{}: Brent did not converge in {rounds} rounds, f {} at its last point {}",
            what(),
            self.fb,
            self.b
        )))
    }
}

/// nu per group of `groups` such that the model's cross-border share of the group equals
/// `target`, over the countries flagged `icio`, at the stage 1 spending of the data state of
/// `inp`. Each group's share falls as its nu rises. A target above the share at nu 0 clamps the
/// group at nu = 0, the corner of nu >= 0 (`Fit::clamped`; ADR 0092, Amendment 2026-10-30); a
/// target below the share at the bracket's upper end ([`NU_MAX`], lower where the scaling fails
/// there) is an error naming the group. A group with a NaN target (no ICIO use) keeps the
/// inputs' nu of its first good. Brent's method per group, its bracket to [`NU_TOL`] in nu (the
/// root's resolution is coarser where a group's share is flat, see [`NU_TOL`]); the groups share
/// each evaluation, and every scaling starts from the scaling at nu 0, so the fit does not depend
/// on the order of its evaluations.
pub fn fit_border_nu(
    inp: &Inputs,
    groups: &[Vec<usize>],
    target: &[f64],
    icio: &[bool],
    limits: Limits,
    progress: &mut dyn FnMut(&str),
) -> Result<Fit, CalibrationError> {
    fit_border_nu_seeded(inp, groups, target, icio, limits, None, progress)
}

/// Relative half-width of the first warm bracket around a seed nu, and its floor.
const WARM_REL: f64 = 0.02;
const WARM_MIN: f64 = 1e-3;
/// Widenings of a warm bracket (each times 4) before a group falls back to the cold bracket:
/// enough to reach [`NU_MAX`] from a seed of 0.
const WARM_WIDEN: usize = 7;

/// [`fit_border_nu`] with a seed nu per group: each group's Brent bracket starts tight around its
/// seed and widens on failure, falling back to the cold bracket [0, NU_MAX]. Same objective and
/// tolerance, but the root is only within [`NU_TOL`] of the cold fit's. A seed from outside the
/// inputs, as in the development loop, makes the fit non-authoritative, never for a golden or
/// `epsilon.json` (RFC 0353 D4 C, ADR 0373); the inputs' own nu does not
/// (RFC 0675).
pub fn fit_border_nu_seeded(
    inp: &Inputs,
    groups: &[Vec<usize>],
    target: &[f64],
    icio: &[bool],
    limits: Limits,
    seed: Option<&[f64]>,
    progress: &mut dyn FnMut(&str),
) -> Result<Fit, CalibrationError> {
    let (fit, held) = fit_border_nu_holding(inp, groups, target, icio, limits, seed, progress)?;
    match held.into_iter().next() {
        Some(e) => Err(e),
        None => Ok(fit),
    }
}

/// [`fit_border_nu_seeded`] that returns, beside the fit, the error of each group whose target is
/// outside its shares at the settled data state, the group held at its bracket end, rather than
/// failing on the first: the epsilon fit judges them only once its class scales have settled
/// (RFC 0422).
pub fn fit_border_nu_holding(
    inp: &Inputs,
    groups: &[Vec<usize>],
    target: &[f64],
    icio: &[bool],
    limits: Limits,
    seed: Option<&[f64]>,
    progress: &mut dyn FnMut(&str),
) -> Result<(Fit, Vec<CalibrationError>), CalibrationError> {
    // The data state's rebates and balance follow the sourcing, so its spending is one per nu
    // ([`spending_at`]). Each round fits at a spending held fixed, where a group's share moves
    // with its own nu alone, then takes the spending at the fitted nu, until nu settles.
    let (mut spend, supply) = steady::data_state_spending(inp, limits)?;
    let mut evaluations = 0;
    let mut last: Option<Vec<f64>> = None;
    for round in 1..=STATE_ROUNDS {
        let (mut fit, held) = fit_at_spending(
            inp, groups, target, icio, limits, seed, &spend, &supply, progress,
        )?;
        let nu = fit.nu_of_goods(&inp.border_nu);
        spend = spending_at(inp, &nu, limits)?.0;
        let (share, _) = shares_at(inp, &nu, groups, &spend, &supply, icio, None, limits)?;
        evaluations += fit.evaluations + 1;
        let settled = (0..groups.len()).all(|k| {
            fit.target[k].is_nan()
                || (share[k] - fit.share[k]).abs() <= STATE_SHARE_TOL
                || last
                    .as_ref()
                    .is_some_and(|l| (fit.nu[k] - l[k]).abs() <= STATE_TOL)
        });
        progress(&format!(
            "border friction: data state round {round}, nu {:?}",
            fit.nu
        ));
        if settled {
            // a target still outside a group's shares at the settled spending has no root
            (fit.share, fit.evaluations) = (share, evaluations);
            return Ok((fit, held));
        }
        last = Some(fit.nu);
    }
    Err(format!("the data state of the border fit did not settle in {STATE_ROUNDS} rounds").into())
}

/// [`fit_border_nu_seeded`] at the data state's spending `spend` and sales `supply` (P, G) held
/// fixed. A group whose target is below its share at the bracket's upper end stays at that end
/// and its error is returned beside the fit: the spending of another round may bring the target
/// back inside, and the caller fails on it only once the spending is settled.
#[allow(clippy::too_many_arguments)]
fn fit_at_spending(
    inp: &Inputs,
    groups: &[Vec<usize>],
    target: &[f64],
    icio: &[bool],
    limits: Limits,
    seed: Option<&[f64]>,
    spend: &Mat,
    supply: &Mat,
    progress: &mut dyn FnMut(&str),
) -> Result<(Fit, Vec<CalibrationError>), CalibrationError> {
    let n = groups.len();
    if target.len() != n || inp.border_nu.len() != inp.n_goods() {
        return Err(format!(
            "{} targets for {n} friction groups, {} border frictions for {} goods",
            target.len(),
            inp.border_nu.len(),
            inp.n_goods()
        )
        .into());
    }
    group_of(groups, inp.n_goods())?;
    let own: Vec<f64> = groups.iter().map(|goods| inp.border_nu[goods[0]]).collect();
    let mut fitted: Vec<usize> = (0..n).filter(|&k| !target[k].is_nan()).collect();
    let mut evaluations = 0;
    let target_of = fitted.clone();
    let at = |nu: &[f64]| -> Vec<f64> {
        let per_group: Vec<f64> = (0..n)
            .map(|k| {
                if target_of.contains(&k) {
                    nu[k]
                } else {
                    own[k]
                }
            })
            .collect();
        nu_of_goods(groups, &per_group, &inp.border_nu)
    };
    // Every scaling starts from that at nu 0, so an evaluation depends on nu alone, not on the
    // path of the search.
    evaluations += 1;
    let (at_zero, start) = shares_at(
        inp,
        &at(&vec![0.0; n]),
        groups,
        spend,
        supply,
        icio,
        None,
        limits,
    )?;
    progress(&format!("border friction: shares at nu 0 {at_zero:?}"));
    let mut shares = |nu: &[f64]| {
        evaluations += 1;
        shares_at(
            inp,
            &at(nu),
            groups,
            spend,
            supply,
            icio,
            Some(&start),
            limits,
        )
        .map(|s| s.0)
        .map_err(|f| {
            let at_nu = |e: CalibrationError| match e {
                CalibrationError::Failed(m) => format!("nu probed at {nu:?}: {m}").into(),
                other => other,
            };
            match f {
                Failure::Scaling(e) => Failure::Scaling(at_nu(e)),
                Failure::Other(e) => Failure::Other(at_nu(e)),
            }
        })
    };
    let name = |k: usize| format!("group {k} (goods {:?})", groups[k]);
    // f = share - target, falling in nu
    let mut hi = vec![NU_MAX; n];
    let mut brent: Vec<Option<Brent>> = vec![None; n];
    // The upper end, one group at a time: where the scaling fails there (its log-domain weights
    // leave the range of f64 when a group's imports are cut that far), the end comes down by
    // halves until it solves.
    if let Some(&k) = fitted.iter().find(|&&k| at_zero[k].is_nan()) {
        return Err(format!("{}: no cross-border share at nu 0", name(k)).into());
    }
    // a target above the share at nu 0, the largest, has no root: the group stays at the corner
    let clamped: Vec<bool> = (0..n)
        .map(|k| target_of.contains(&k) && at_zero[k] < target[k])
        .collect();
    for k in (0..n).filter(|&k| clamped[k]) {
        progress(&format!(
            "border friction: {} clamped at nu 0, target {} above the model's {}",
            name(k),
            target[k],
            at_zero[k]
        ));
    }
    fitted.retain(|&k| !clamped[k]);
    // Warm brackets: both ends of every seeded group evaluated together, widened together.
    let mut warm = vec![false; n];
    if let Some(seed) = seed.filter(|sd| sd.len() == n) {
        let mut half: Vec<f64> = (0..n).map(|k| (WARM_REL * seed[k]).max(WARM_MIN)).collect();
        let mut ends: Vec<Option<(f64, f64, f64, f64)>> = vec![None; n];
        let mut open: Vec<usize> = fitted.clone();
        for _ in 0..=WARM_WIDEN {
            if open.is_empty() {
                break;
            }
            let (mut lo, mut hi_v) = (vec![0.0; n], vec![0.0; n]);
            for &k in &fitted {
                let (a, b) = match ends[k] {
                    Some((a, _, b, _)) => (a, b),
                    None => (
                        (seed[k] - half[k]).max(0.0),
                        (seed[k] + half[k]).min(NU_MAX),
                    ),
                };
                (lo[k], hi_v[k]) = (a, b);
            }
            let (Ok(s_lo), Ok(s_hi)) = (shares(&lo), shares(&hi_v)) else {
                break;
            };
            let mut next_open = Vec::new();
            for &k in &open {
                let (f_lo, f_hi) = (s_lo[k] - target[k], s_hi[k] - target[k]);
                // a share on its floor at the upper end needs the cold bracket's care (#973)
                if f_lo >= 0.0 && f_hi <= -MET_REL * target[k].abs() {
                    ends[k] = Some((lo[k], f_lo, hi_v[k], f_hi));
                    warm[k] = true;
                } else {
                    half[k] *= 4.0;
                    ends[k] = None;
                    next_open.push(k);
                }
            }
            open = next_open;
        }
        for &k in &fitted {
            if let (true, Some((a, fa, b, fb))) = (warm[k], ends[k]) {
                brent[k] = Some(Brent::new(a, fa, b, fb));
            }
        }
        progress(&format!(
            "border friction: warm brackets for groups {warm:?}"
        ));
    }
    let mut held: Vec<(usize, CalibrationError)> = Vec::new();
    // the residual's offset per group: MET_REL of its target where the target is met at the
    // share's floor
    let mut off = vec![0.0; n];
    for &k in fitted.iter().filter(|&&k| !warm[k]) {
        let mut halvings = 0;
        let f_hi = loop {
            let mut nu = vec![0.0; n];
            nu[k] = hi[k];
            match shares(&nu) {
                Ok(share) => {
                    progress(&format!(
                        "border friction: {} share {} at nu {}",
                        name(k),
                        share[k],
                        hi[k]
                    ));
                    break share[k] - target[k];
                }
                Err(Failure::Scaling(e)) if halvings < MAX_HALVINGS => {
                    progress(&format!(
                        "{}: no scaling at nu {} ({e}); halving",
                        name(k),
                        hi[k]
                    ));
                    hi[k] *= 0.5;
                    halvings += 1;
                }
                Err(Failure::Scaling(e) | Failure::Other(e)) => {
                    return Err(format!("{}: {e}", name(k)).into());
                }
            }
        };
        let f_lo = at_zero[k] - target[k];
        // A target within MET_REL of the share's floor (its share at the bracket's upper end)
        // is met at the root of share = target + MET_REL target, not at a root on the floor or
        // held at the upper end: nu is not identified on the floor, where the share moves by the
        // scaling's noise, and the scaling is marginal near the upper end (#973).
        let tol = MET_REL * target[k].abs();
        if f_hi.abs() <= tol && f_lo >= tol {
            off[k] = tol;
            progress(&format!(
                "border friction: {} meets its target at the share's floor {}",
                name(k),
                f_hi + target[k]
            ));
        }
        let (f_lo, f_hi) = (f_lo - off[k], f_hi - off[k]);
        if !(f_lo >= 0.0 && f_hi <= 0.0) {
            let e = format!(
                "{}: target cross-border share {} outside the model's {} (nu 0) to {} (nu {})",
                name(k),
                target[k],
                at_zero[k],
                f_hi + target[k],
                hi[k]
            );
            progress(&format!("border friction: {e}; held at nu {}", hi[k]));
            held.push((
                k,
                if f_lo < 0.0 {
                    CalibrationError::Infeasible(e)
                } else {
                    CalibrationError::TooLittleCost(e)
                },
            ));
            continue;
        }
        brent[k] = Some(Brent::new(0.0, f_lo, hi[k], f_hi));
    }
    fitted.retain(|k| held.iter().all(|(h, _)| h != k));
    let mut nu = own.clone();
    for (k, _) in &held {
        nu[*k] = hi[*k];
    }
    for k in (0..n).filter(|&k| clamped[k]) {
        nu[k] = 0.0;
    }
    for round in 1..=MAX_ROUNDS {
        let mut open = Vec::new();
        for &k in &fitted {
            let b = brent[k].as_mut().expect("a bracket per fitted group");
            match b.next(NU_TOL) {
                Some(x) => {
                    nu[k] = x;
                    open.push(k);
                }
                None => nu[k] = b.root(),
            }
        }
        if open.is_empty() {
            let share = shares(&nu)?;
            return Ok((
                Fit {
                    groups: groups.to_vec(),
                    nu,
                    target: target.to_vec(),
                    share,
                    evaluations,
                    clamped,
                },
                held.into_iter().map(|(_, e)| e).collect(),
            ));
        }
        let share = shares(&nu)?;
        for &k in &open {
            brent[k]
                .as_mut()
                .expect("a bracket per fitted group")
                .update(share[k] - target[k] - off[k]);
        }
        progress(&format!("border round {round}: nu {nu:?}, share {share:?}"));
    }
    Err(format!("the border friction fit did not converge in {MAX_ROUNDS} rounds").into())
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::sync::Arc;

    use arrow_array::{ArrayRef, BooleanArray, Float64Array, RecordBatch, UInt32Array};
    use arrow_ipc::writer::FileWriter;

    use super::target_shares;

    use super::Brent;
    use crate::steady::CalibrationError;

    fn cubic(x: f64) -> Result<f64, CalibrationError> {
        Ok(x * x * x - 2.0)
    }

    #[test]
    fn brent_at_its_round_cap_is_an_error() {
        let mut brent = Brent::new(0.0, -2.0, 2.0, 6.0);
        let err = brent.solve(1e-12, 2, || "cubic".into(), cubic).unwrap_err();
        assert!(matches!(err, CalibrationError::Unconverged(_)), "#1452");
        assert!(
            err.to_string()
                .starts_with("cubic: Brent did not converge in 2 rounds")
        );
    }

    #[test]
    fn brent_within_its_cap_returns_the_root_the_loop_did() {
        let mut old = Brent::new(0.0, -2.0, 2.0, 6.0);
        for _ in 0..100 {
            let Some(x) = old.next(1e-12) else {
                break;
            };
            old.update(cubic(x).unwrap());
        }
        let mut brent = Brent::new(0.0, -2.0, 2.0, 6.0);
        let root = brent.solve(1e-12, 100, || "cubic".into(), cubic).unwrap();
        assert_eq!(root.to_bits(), old.root().to_bits());
        assert!((root - libm::cbrt(2f64)).abs() < 1e-11);
    }

    fn home_shares(dir: &std::path::Path, country: Vec<u32>, good: Vec<u32>) {
        let n = country.len();
        let cols: Vec<(&str, ArrayRef)> = vec![
            ("country", Arc::new(UInt32Array::from(country))),
            ("good", Arc::new(UInt32Array::from(good))),
            ("home_share", Arc::new(Float64Array::from(vec![0.5; n]))),
            ("absorption", Arc::new(Float64Array::from(vec![1.0; n]))),
            ("icio", Arc::new(BooleanArray::from(vec![true; n]))),
        ];
        let batch = RecordBatch::try_from_iter(cols).unwrap();
        let file = File::create(dir.join("econ_home_shares.arrow")).unwrap();
        let mut w = FileWriter::try_new(file, &batch.schema()).unwrap();
        w.write(&batch).unwrap();
        w.finish().unwrap();
    }

    #[test]
    fn target_shares_read_a_full_grid() {
        let dir = tempfile::tempdir().unwrap();
        home_shares(dir.path(), vec![0, 0, 1, 1], vec![0, 1, 0, 1]);
        let (share, icio) = target_shares(dir.path(), &[vec![0, 1]]).unwrap();
        assert_eq!(share, [0.5]);
        assert_eq!(icio, [true, true]);
    }

    #[test]
    fn ids_beyond_the_grid_are_refused_before_allocating() {
        let dir = tempfile::tempdir().unwrap();
        home_shares(dir.path(), vec![0, u32::MAX - 1], vec![0, u32::MAX - 1]);
        let err = target_shares(dir.path(), &[vec![0]]).unwrap_err();
        assert!(err.contains("one row per country and good"), "{err}");
    }
}
