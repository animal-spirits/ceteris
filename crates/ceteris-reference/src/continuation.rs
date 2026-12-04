//! Natural-parameter continuation (ADR 0565, #992): the equilibrium of an economy that differs
//! from a solved one only in its border crossings, reached along the homotopy that moves each
//! crossing's kernel entry and inverse loss geometrically, t from 0 (`from`) to 1 (`to`). For a
//! border multiplier shock the homotopy at t is the economy at multiplier m_0 (m_1 / m_0)^t, since
//! the shock scales k by m^-theta_g and inv_loss by 1/m. Each point is a tangent predictor and a
//! Newton-Krylov corrector whose GMRES is right-preconditioned by the province blocks of the
//! Jacobian; Newton from the data state stalls past border x2.2 on the CI pack, where Slovenia's
//! fuel enterprises sit at their shutdown edge and unpreconditioned GMRES cannot resolve the
//! step.

use std::time::Instant;

use crate::io::Inputs;
use crate::linalg::norm;
use crate::model::{self, Model, max_abs};
use crate::solve::{
    self, Equilibrium, Jacobian, STEP_CAP, SolveError, check, finish, gmres, no_convergence,
};

/// First homotopy step.
pub const FIRST_STEP: f64 = 0.02;
/// The step halves after a failed corrector and stops the continuation below this.
pub const MIN_STEP: f64 = 5e-5;
/// The step grows by this factor after a corrector of at most [`FAST_CORRECTOR`] steps.
pub const GROWTH: f64 = 1.5;
pub const FAST_CORRECTOR: usize = 4;
pub const MAX_CORRECTOR: usize = 15;
/// Newton steps of the solve at t = 0 when no root is given.
pub const MAX_START: usize = 60;
/// Krylov vectors of one preconditioned GMRES cycle.
pub const KRYLOV: usize = 200;
/// GMRES tolerance of the tangent.
pub const TANGENT_RTOL: f64 = 1e-8;
/// Forward-difference steps of the homotopy derivative and of the province blocks.
pub const TANGENT_DELTA: f64 = 1e-6;
pub const BLOCK_DELTA: f64 = 1e-7;
/// Provinces perturbed together when the blocks are differenced: those equal mod COLOURS.
pub const COLOURS: usize = 16;

/// The economy at homotopy parameter `t`: `from` with each crossing's k and inv_loss moved
/// geometrically toward `to`'s.
pub fn blend(from: &Inputs, to: &Inputs, t: f64) -> Inputs {
    let mix = |a: &[f64], b: &[f64]| -> Vec<f64> {
        a.iter()
            .zip(b)
            .map(|(&a, &b)| match t {
                _ if a == b || t == 0.0 => a,
                1.0 => b,
                _ => a * (b / a).powf(t),
            })
            .collect()
    };
    let mut out = from.clone();
    out.crossing.k = mix(&from.crossing.k, &to.crossing.k);
    out.crossing.inv_loss = mix(&from.crossing.inv_loss, &to.crossing.inv_loss);
    out
}

/// Errs unless `to` has `from`'s goods, provinces and crossings, and its k and inv_loss are
/// positive where `from`'s are.
fn same_crossings(from: &Inputs, to: &Inputs) -> Result<(), String> {
    let (a, b) = (&from.crossing, &to.crossing);
    if from.n_goods() != to.n_goods()
        || from.n_provinces() != to.n_provinces()
        || a.good != b.good
        || a.row != b.row
        || a.col != b.col
        || a.lag != b.lag
        || a.inv_duty != b.inv_duty
    {
        return Err("continuation needs two economies that differ only in k and inv_loss".into());
    }
    let positive = |x: &[f64], y: &[f64]| x.iter().zip(y).all(|(&x, &y)| (x > 0.0) == (y > 0.0));
    if !positive(&a.k, &b.k) || !positive(&a.inv_loss, &b.inv_loss) {
        return Err("continuation needs the same positive crossings at both ends".into());
    }
    Ok(())
}

/// Block-Jacobi preconditioner: each province's block of the Jacobian (its active cells, then
/// its wage), by forward differences that perturb one slot of every [`COLOURS`]-th province at
/// once, LU-factored with partial pivoting.
struct Blocks {
    members: Vec<Vec<usize>>,
    lu: Vec<Vec<f64>>,
    pivot: Vec<Vec<usize>>,
}

impl Blocks {
    fn new(m: &Model, x: &[f64], f0: &[f64]) -> Self {
        let g = m.inp.n_goods();
        let n_provinces = m.inp.n_provinces();
        let n_cells = m.active_cells.len();
        let slot = |i: usize| -> (usize, usize) {
            if i < n_cells {
                let c = m.active_cells[i];
                (c / g, c % g)
            } else {
                (i - n_cells, g)
            }
        };
        let mut members: Vec<Vec<usize>> = vec![Vec::new(); n_provinces];
        for i in 0..x.len() {
            members[slot(i).0].push(i);
        }
        let mut dense: Vec<Vec<f64>> = members
            .iter()
            .map(|mm| vec![0.0; mm.len() * mm.len()])
            .collect();
        for colour in 0..COLOURS {
            for s in 0..=g {
                let mut y = x.to_vec();
                let mut moved = false;
                for (i, yi) in y.iter_mut().enumerate() {
                    let (p, sl) = slot(i);
                    if p % COLOURS == colour && sl == s {
                        *yi += BLOCK_DELTA;
                        moved = true;
                    }
                }
                if !moved {
                    continue;
                }
                let f1 = model::residual(&y, m);
                for p in (colour..n_provinces).step_by(COLOURS) {
                    let mm = &members[p];
                    if let Some(col) = mm.iter().position(|&i| slot(i).1 == s) {
                        let n = mm.len();
                        for (r, &row) in mm.iter().enumerate() {
                            dense[p][r * n + col] = (f1[row] - f0[row]) / BLOCK_DELTA;
                        }
                    }
                }
            }
        }
        let mut pivot = Vec::with_capacity(n_provinces);
        for (a, mm) in dense.iter_mut().zip(&members) {
            pivot.push(lu_factor(a, mm.len()));
        }
        Blocks {
            members,
            lu: dense,
            pivot,
        }
    }

    fn apply(&self, v: &[f64]) -> Vec<f64> {
        let mut out = vec![0.0; v.len()];
        for ((mm, lu), piv) in self.members.iter().zip(&self.lu).zip(&self.pivot) {
            let b: Vec<f64> = mm.iter().map(|&i| v[i]).collect();
            for (&i, bi) in mm.iter().zip(lu_solve(lu, piv, &b)) {
                out[i] = bi;
            }
        }
        out
    }
}

/// In-place LU with partial pivoting of the row-major n x n `a`; an exactly zero pivot (a
/// shut-down cell's flat row) is set to 1, which leaves that unknown unpreconditioned.
fn lu_factor(a: &mut [f64], n: usize) -> Vec<usize> {
    let mut piv: Vec<usize> = (0..n).collect();
    for k in 0..n {
        let p = (k..n)
            .max_by(|&i, &j| a[i * n + k].abs().total_cmp(&a[j * n + k].abs()))
            .unwrap_or(k);
        if p != k {
            for j in 0..n {
                a.swap(k * n + j, p * n + j);
            }
            piv.swap(k, p);
        }
        if a[k * n + k] == 0.0 {
            a[k * n + k] = 1.0;
        }
        for i in k + 1..n {
            let l = a[i * n + k] / a[k * n + k];
            a[i * n + k] = l;
            for j in k + 1..n {
                a[i * n + j] -= l * a[k * n + j];
            }
        }
    }
    piv
}

fn lu_solve(lu: &[f64], piv: &[usize], b: &[f64]) -> Vec<f64> {
    let n = piv.len();
    let mut y: Vec<f64> = piv.iter().map(|&p| b[p]).collect();
    for i in 0..n {
        for j in 0..i {
            y[i] -= lu[i * n + j] * y[j];
        }
    }
    for i in (0..n).rev() {
        for j in i + 1..n {
            y[i] -= lu[i * n + j] * y[j];
        }
        y[i] /= lu[i * n + i];
    }
    y
}

/// `jac^-1 b` by GMRES right-preconditioned with `blocks`.
fn solve_linear(jac: &Jacobian, blocks: &Blocks, b: &[f64], rtol: f64) -> Result<Vec<f64>, String> {
    let u = gmres(&mut |v| jac.apply(&blocks.apply(v)), b, rtol, KRYLOV, 1)?;
    Ok(blocks.apply(&u))
}

/// Preconditioned Newton-Krylov from `x0` with steps capped at [`STEP_CAP`] and backtracked
/// until the residual's 2-norm falls (Armijo, 1e-4); the root and its step count, or `None`
/// after `max_steps`.
fn corrector(
    m: &Model,
    x0: &[f64],
    tol: f64,
    max_steps: usize,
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
        let blocks = Blocks::new(m, &x, &fx);
        let jac = Jacobian::new(m, x.clone(), fx.clone());
        let Ok(dx) = solve_linear(&jac, &blocks, &fx, size.min(0.1)) else {
            return Ok(None);
        };
        let cap = (STEP_CAP / max_abs(&dx)).min(1.0);
        let f0 = norm(&fx);
        let mut t = cap;
        loop {
            let xt: Vec<f64> = x.iter().zip(&dx).map(|(x, d)| x - t * d).collect();
            let ft = model::residual(&xt, m);
            let nt = norm(&ft);
            if (nt.is_finite() && nt <= (1.0 - 1e-4 * t) * f0) || t < 1e-4 * cap {
                x = xt;
                fx = ft;
                break;
            }
            t *= 0.5;
        }
    }
    Ok(None)
}

/// The equilibrium of `to` by continuation from `from`, whose root is `x0` or is solved by the
/// preconditioned corrector from the data state through its root at the natural rate
/// ([`Model::at_natural_rate`]), else by [`solve::equilibrium`]. Errs when the step falls below
/// [`MIN_STEP`] (the message gives the last t reached), past `deadline`, or for a root that is
/// not a Rust steady state.
pub fn equilibrium(
    from: &Inputs,
    to: &Inputs,
    x0: Option<&[f64]>,
    tol: f64,
    deadline: Option<Instant>,
    progress: &mut dyn FnMut(&str),
) -> Result<Equilibrium, SolveError> {
    let start = Instant::now();
    same_crossings(from, to).map_err(SolveError::NotSteady)?;
    let m0 = Model::new(from).map_err(SolveError::NotSteady)?;
    let mut x = match x0 {
        Some(x) => x.to_vec(),
        None => {
            let natural = m0.at_natural_rate().map_err(SolveError::NotSteady)?;
            let root = match corrector(&natural, &m0.data_state(), tol, MAX_START, progress)? {
                Some((x, _)) => corrector(&m0, &x, tol, MAX_START, progress)?,
                None => None,
            };
            match root {
                Some((x, _)) => x,
                None => solve::equilibrium(&m0, None, tol, deadline)?.x,
            }
        }
    };
    let (mut t, mut h, mut steps) = (0.0_f64, FIRST_STEP, 0);
    while t < 1.0 {
        check(deadline, || format!("continuation at t {t:.6}"))?;
        let at = blend(from, to, t);
        let m = Model::new(&at).map_err(SolveError::NotSteady)?;
        let f0 = model::residual(&x, &m);
        let ahead = blend(from, to, t + TANGENT_DELTA);
        let ma = Model::new(&ahead).map_err(SolveError::NotSteady)?;
        let dfdt: Vec<f64> = model::residual(&x, &ma)
            .iter()
            .zip(&f0)
            .map(|(a, b)| (a - b) / TANGENT_DELTA)
            .collect();
        let blocks = Blocks::new(&m, &x, &f0);
        let jac = Jacobian::new(&m, x.clone(), f0);
        // J dx/dt = -dF/dt
        let tangent = solve_linear(&jac, &blocks, &dfdt, TANGENT_RTOL)
            .map_err(|e| no_convergence(format!("continuation tangent at t {t:.6}: {e}")))?;
        loop {
            let next = (t + h).min(1.0);
            let dt = next - t;
            let guess: Vec<f64> = x.iter().zip(&tangent).map(|(x, d)| x - dt * d).collect();
            let inp = blend(from, to, next);
            let mn = Model::new(&inp).map_err(SolveError::NotSteady)?;
            match corrector(&mn, &guess, tol, MAX_CORRECTOR, progress)? {
                Some((root, k)) => {
                    progress(&format!(
                        "continuation t {next:.6} in {k} steps, step {dt:.2e}"
                    ));
                    x = root;
                    t = next;
                    steps = k;
                    if k <= FAST_CORRECTOR {
                        h *= GROWTH;
                    }
                    break;
                }
                None => {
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
    let m1 = Model::new(to).map_err(SolveError::NotSteady)?;
    finish(&x, &m1, "continuation", steps, start)
}

/// The unknown that moves fastest along the branch where the branch ends: ln p of an active
/// cell or ln w of a province.
fn fastest(m: &Model, tangent: &[f64]) -> String {
    let i = (0..tangent.len())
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
