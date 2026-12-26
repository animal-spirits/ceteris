//! Natural-parameter continuation (ADR 0565, #992): the equilibrium of an economy that differs
//! from a solved one in its crossings, its productivity and fixed factors or its wage floors,
//! reached along the homotopy that moves each of them geometrically, t from 0 (`from`) to 1
//! (`to`). For a border multiplier shock the homotopy at t is the economy at multiplier
//! m_0 (m_1 / m_0)^t, since the shock scales k by m^-theta_g and inv_loss by 1/m; for the initial
//! drift (ADR 0103), whose log multipliers all fade in at one rate, it is the economy of an
//! earlier month. Each point is a tangent predictor and a Newton-Krylov corrector whose GMRES is
//! right-preconditioned by the province blocks of the Jacobian. Newton from a far start stalls:
//! unpreconditioned GMRES cannot resolve the step near a sector's shutdown edge (border x2.2 on
//! the CI pack), and past the edge an idle cell's equation is flat in its own price, so nothing
//! leads back (the drifted tariff comparison on the full pack, #1702). Where the branch itself
//! runs along that edge, or a country's wages fall so far that prices are almost all input cost,
//! the labour of enterprises whose margins are thin is an unknown of its own
//! ([`Model::with_labour_unknowns`]).

use std::time::Instant;

use crate::io::Inputs;
use crate::linalg::norm;
use crate::model::{self, Model, max_abs};
use crate::precondition::{Blocks, solve_linear};
use crate::solve::{
    self, Equilibrium, Jacobian, STEP_CAP, SolveError, check, finish, no_convergence,
};

/// First homotopy step.
pub const FIRST_STEP: f64 = 0.02;
/// The step halves after a failed corrector and stops the continuation below this.
pub const MIN_STEP: f64 = 5e-5;
/// The step grows by this factor after a corrector of at most [`FAST_CORRECTOR`] steps, except
/// at the first point reached after a failed one.
pub const GROWTH: f64 = 2.0;
pub const FAST_CORRECTOR: usize = 8;
pub const MAX_CORRECTOR: usize = 15;
/// Newton steps of the solve at t = 0 when no root is given.
pub const MAX_START: usize = 60;
/// Largest GMRES tolerance of a corrector step.
pub const FORCING: f64 = 1e-3;
/// Largest size of a second Newton correction over the first where the pair is taken although the
/// residual grew.
pub const CONTRACTION: f64 = 0.5;
/// The tolerance the last point is taken to where Newton reaches it, over the solve's.
pub const POLISH: f64 = 1e-2;
/// GMRES tolerance of the tangent.
pub const TANGENT_RTOL: f64 = 1e-8;
/// Forward-difference step of the homotopy derivative.
pub const TANGENT_DELTA: f64 = 1e-6;
/// ln gap [`with_slack_floors`] leaves between a wage and a floor it lowers.
pub const SLACK: f64 = 0.05;

/// The columns the homotopy moves.
fn moving(inp: &Inputs) -> [&Vec<f64>; 7] {
    [
        &inp.ent_a,
        &inp.ent_l0,
        &inp.nonemployment,
        &inp.crossing.k,
        &inp.crossing.inv_loss,
        &inp.crossing.inv_duty,
        &inp.crossing.inv_tariff,
    ]
}

/// The economy at homotopy parameter `t`: `from` with each of its moving columns taken
/// geometrically toward `to`'s.
pub fn blend(from: &Inputs, to: &Inputs, t: f64) -> Inputs {
    let mut out = from.clone();
    let columns = [
        &mut out.ent_a,
        &mut out.ent_l0,
        &mut out.nonemployment,
        &mut out.crossing.k,
        &mut out.crossing.inv_loss,
        &mut out.crossing.inv_duty,
        &mut out.crossing.inv_tariff,
    ];
    for (a, b) in columns.into_iter().zip(moving(to)) {
        for (a, &b) in a.iter_mut().zip(b) {
            *a = match t {
                _ if *a == b || t == 0.0 => *a,
                1.0 => b,
                _ => *a * libm::pow(b / *a, t),
            };
        }
    }
    out
}

/// Errs unless `to` has `from`'s goods, provinces, enterprises and crossings, and its moving
/// columns are positive where `from`'s are.
fn same_economy(from: &Inputs, to: &Inputs) -> Result<(), String> {
    let (a, b) = (&from.crossing, &to.crossing);
    if from.n_goods() != to.n_goods()
        || from.n_provinces() != to.n_provinces()
        || from.ent_province != to.ent_province
        || from.ent_good != to.ent_good
        || a.good != b.good
        || a.row != b.row
        || a.col != b.col
        || a.lag != b.lag
    {
        return Err(
            "continuation needs two economies that differ only in productivity, fixed factors, \
             wage floors and their crossings' k, inv_loss, inv_duty and inv_tariff"
                .into(),
        );
    }
    let positive =
        |(x, y): (&Vec<f64>, &Vec<f64>)| x.iter().zip(y).all(|(&x, &y)| (x > 0.0) == (y > 0.0));
    if !moving(from).into_iter().zip(moving(to)).all(positive) {
        return Err("continuation needs the same positive columns at both ends".into());
    }
    Ok(())
}

/// `inp` with every wage floor that binds or is crossed at `x` lowered to e^-[`SLACK`] of the
/// wage there. Where `x` clears every market with employment at the natural rate, as a
/// calibration's own prices and wages do, it is this economy's root, whatever `inp`'s floors: the
/// exact start of a continuation to `inp`.
pub fn with_slack_floors(inp: &Inputs, x: &[f64]) -> Result<Inputs, String> {
    let m = Model::new(inp)?;
    let s = model::evaluate(x, &m, &inp.ent_a);
    let mut out = inp.clone();
    for (p, v) in out.nonemployment.iter_mut().enumerate() {
        let gap = libm::log(s.wage[p]) - m.ln_floor[p] - libm::log(s.consumer_index[p]);
        *v *= libm::exp((gap - SLACK).min(0.0));
    }
    Ok(out)
}

/// Whether an active cell has no output at `x`: its equation is then flat in its own price.
fn idle(m: &Model, x: &[f64]) -> bool {
    let q = model::evaluate(x, m, &m.inp.ent_a).q;
    m.flat(&q)
}

/// The full Newton step `dx` from `x` and the correction that follows it at the same Jacobian,
/// where the residual grows over the step but that correction is at most [`CONTRACTION`] of it:
/// the natural monotonicity test (Deuflhard 2004, Newton Methods for Nonlinear Problems, 3.3).
/// Along a nearly singular direction, a country's scale as it dies out, a step far below 1 moves
/// residuals by its square, which the residual test reads as divergence however close the root.
fn curved_step(
    jac: &Jacobian,
    blocks: &Blocks,
    x: &[f64],
    fx: &[f64],
    dx: &[f64],
    rtol: f64,
) -> Option<(Vec<f64>, Vec<f64>)> {
    let step = max_abs(dx);
    let less = |x: &[f64], d: &[f64]| -> Vec<f64> { x.iter().zip(d).map(|(x, d)| x - d).collect() };
    let full = less(x, dx);
    let f = model::residual(&full, jac.model());
    if step > STEP_CAP || norm(&f) <= norm(fx) || !norm(&f).is_finite() {
        return None;
    }
    let (next, _) = solve_linear(jac, blocks, &f, rtol).ok()?;
    if max_abs(&next) > CONTRACTION * step {
        return None;
    }
    let x = less(&full, &next);
    let f = model::residual(&x, jac.model());
    norm(&f).is_finite().then_some((x, f))
}

/// Preconditioned Newton-Krylov from `x0` with steps capped at [`STEP_CAP`] and backtracked
/// until the residual's 2-norm falls (Armijo, 1e-4); the root and its step count, or `None`
/// after `max_steps`. `blocks`, the preconditioner of a nearby point, serves every step until
/// GMRES misses its tolerance with it; it is then taken again at the iterate.
fn corrector(
    m: &Model,
    x0: &[f64],
    tol: f64,
    max_steps: usize,
    mut blocks: Option<Blocks>,
    progress: &mut dyn FnMut(&str),
) -> Result<Option<(Vec<f64>, usize)>, SolveError> {
    let mut x = x0.to_vec();
    let mut fx = model::residual(&x, m);
    for step in 0..=max_steps {
        let size = max_abs(&fx);
        if !size.is_finite() {
            return Ok(None);
        }
        if size <= tol {
            return Ok(Some((x, step)));
        }
        if step == max_steps {
            break;
        }
        progress(&format!("corrector {step} residual {size:.3e}"));
        let jac = Jacobian::new(m, x.clone(), fx.clone());
        let rtol = size.min(FORCING);
        let kept = match &blocks {
            Some(b) => solve_linear(&jac, b, &fx, rtol).ok().filter(|(_, ok)| *ok),
            None => None,
        };
        let dx = match kept {
            Some((dx, _)) => dx,
            None => {
                let fresh = blocks.insert(Blocks::new(m, &x, &fx));
                let Ok((dx, _)) = solve_linear(&jac, fresh, &fx, rtol) else {
                    return Ok(None);
                };
                dx
            }
        };
        if let Some(near) = &blocks
            && let Some(next) = curved_step(&jac, near, &x, &fx, &dx, rtol)
        {
            (x, fx) = next;
            continue;
        }
        let cap = (STEP_CAP / max_abs(&dx)).min(1.0);
        (x, fx) = solve::backtrack(m, &x, &dx, cap, norm(&fx));
    }
    Ok(None)
}

/// The equilibrium of `to` by continuation from `from` with steps in t from `first` (at least
/// [`MIN_STEP`]) on, `from`'s root being `x0` or solved by the preconditioned
/// corrector from the data state through its root at the natural rate
/// ([`Model::at_natural_rate`]), else by [`solve::equilibrium`]. Errs when the step falls below
/// [`MIN_STEP`] (the message gives the last t reached), past `deadline`, or for a root that is
/// not a Rust steady state.
pub fn equilibrium(
    from: &Inputs,
    to: &Inputs,
    x0: Option<&[f64]>,
    first: f64,
    tol: f64,
    deadline: Option<Instant>,
    progress: &mut dyn FnMut(&str),
) -> Result<Equilibrium, SolveError> {
    let start = Instant::now();
    same_economy(from, to).map_err(SolveError::NotSteady)?;
    let m0 = Model::new(from).map_err(SolveError::NotSteady)?;
    let mut x = match x0 {
        Some(x) => x.to_vec(),
        None => {
            let natural = m0.at_natural_rate().map_err(SolveError::NotSteady)?;
            let root = match corrector(&natural, &m0.data_state(), tol, MAX_START, None, progress)?
            {
                Some((x, _)) => corrector(&m0, &x, tol, MAX_START, None, progress)?,
                None => None,
            };
            match root {
                Some((x, _)) => x,
                None => solve::equilibrium(&m0, None, tol, deadline)?.x,
            }
        }
    };
    let (mut t, mut h, mut steps) = (0.0_f64, first.max(MIN_STEP), 0);
    let mut by_labour = Vec::new();
    while t < 1.0 {
        check(deadline, || format!("continuation at t {t:.6}"))?;
        let at = blend(from, to, t);
        let mut m = Model::new(&at).map_err(SolveError::NotSteady)?;
        m.set_labour(by_labour);
        x = m.with_labour_unknowns(&x);
        by_labour = m.by_labour.clone();
        let f0 = model::residual(&x, &m);
        let ahead = blend(from, to, t + TANGENT_DELTA);
        let mut ma = Model::new(&ahead).map_err(SolveError::NotSteady)?;
        ma.set_labour(m.by_labour.clone());
        let dfdt: Vec<f64> = model::residual(&x, &ma)
            .iter()
            .zip(&f0)
            .map(|(a, b)| (a - b) / TANGENT_DELTA)
            .collect();
        let blocks = Blocks::new(&m, &x, &f0);
        let jac = Jacobian::new(&m, x.clone(), f0);
        // J dx/dt = -dF/dt
        let (tangent, _) = solve_linear(&jac, &blocks, &dfdt, TANGENT_RTOL)
            .map_err(|e| no_convergence(format!("continuation tangent at t {t:.6}: {e}")))?;
        let mut failed = false;
        loop {
            let next = (t + h).min(1.0);
            let dt = next - t;
            let guess: Vec<f64> = x.iter().zip(&tangent).map(|(x, d)| x - dt * d).collect();
            let inp = blend(from, to, next);
            let mut mn = Model::new(&inp).map_err(SolveError::NotSteady)?;
            mn.set_labour(m.by_labour.clone());
            // a predictor past a sector's shutdown edge has no gradient back: a shorter step
            let corrected = if idle(&mn, &guess) {
                None
            } else {
                corrector(
                    &mn,
                    &guess,
                    tol,
                    MAX_CORRECTOR,
                    Some(blocks.clone()),
                    progress,
                )?
            };
            match corrected {
                Some((root, k)) => {
                    progress(&format!(
                        "continuation t {next:.6} in {k} steps, step {dt:.2e}, {}",
                        fastest(&m, &tangent)
                    ));
                    x = root;
                    t = next;
                    steps = k;
                    if k <= FAST_CORRECTOR && !failed {
                        h *= GROWTH;
                    }
                    break;
                }
                None => {
                    failed = true;
                    h *= 0.5;
                    if h < MIN_STEP {
                        return Err(no_convergence(format!(
                            "continuation stops at t {t:.6}: step below {MIN_STEP:e}; {}",
                            fastest(&m, &tangent)
                        )));
                    }
                }
            }
        }
    }
    let mut m1 = Model::new(to).map_err(SolveError::NotSteady)?;
    m1.set_labour(by_labour);
    // Newton's last digits: an error in a price is a larger one in a thin margin
    if let Some((root, k)) = corrector(&m1, &x, POLISH * tol, FAST_CORRECTOR, None, progress)? {
        (x, steps) = (root, steps + k);
    }
    finish(&x, &m1, "continuation", steps, start)
}

/// The price or wage that moves fastest along the branch: ln p of an active cell or ln w of a
/// province.
fn fastest(m: &Model, tangent: &[f64]) -> String {
    let i = (0..m.n_prices())
        .max_by(|&a, &b| tangent[a].abs().total_cmp(&tangent[b].abs()))
        .unwrap_or(0);
    let (n, g) = (m.active_cells.len(), m.inp.n_goods());
    let (what, province) = if i < n {
        let cell = m.active_cells[i];
        (format!("ln p of good {}", cell % g), cell / g)
    } else {
        ("ln w".to_owned(), i - n)
    };
    format!(
        "fastest unknown {what} in province {province} (country {}), d/dt {:.3e}",
        m.inp.province_country[province], -tangent[i]
    )
}
