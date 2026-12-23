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
//! runs along that edge, a country shrinking toward no output, the cells near it take their
//! equation from their marginal cost ([`Model::near_shutdown`]).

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
/// GMRES tolerance of the tangent.
pub const TANGENT_RTOL: f64 = 1e-8;
/// Forward-difference step of the homotopy derivative.
pub const TANGENT_DELTA: f64 = 1e-6;
/// ln gap [`with_slack_floors`] leaves between a wage and a floor it lowers.
pub const SLACK: f64 = 0.05;

/// The columns the homotopy moves.
fn moving(inp: &Inputs) -> [&Vec<f64>; 6] {
    [
        &inp.ent_a,
        &inp.ent_l0,
        &inp.nonemployment,
        &inp.crossing.k,
        &inp.crossing.inv_loss,
        &inp.crossing.inv_duty,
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
    ];
    for (a, b) in columns.into_iter().zip(moving(to)) {
        for (a, &b) in a.iter_mut().zip(b) {
            *a = match t {
                _ if *a == b || t == 0.0 => *a,
                1.0 => b,
                _ => *a * (b / *a).powf(t),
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
             wage floors and their crossings' k, inv_loss and inv_duty"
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
        let gap = s.wage[p].ln() - m.ln_floor[p] - s.consumer_index[p].ln();
        *v *= (gap - SLACK).min(0.0).exp();
    }
    Ok(out)
}

/// Whether an active cell read as ln(D / Q) over the market floor has no output at `x`: the
/// equation is then flat in its own price.
fn idle(m: &Model, x: &[f64]) -> bool {
    let q = model::evaluate(x, m, &m.inp.ent_a).q;
    m.flat(&q)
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
        if size <= tol && m.imbalance(&x) <= tol {
            return Ok(Some((x, step)));
        }
        if step == max_steps {
            break;
        }
        progress(&format!(
            "corrector {step} residual {size:.3e} imbalance {:.3e} costed {}",
            m.imbalance(&x),
            m.by_cost.iter().flatten().count()
        ));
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
    while t < 1.0 {
        check(deadline, || format!("continuation at t {t:.6}"))?;
        let at = blend(from, to, t);
        let mut m = Model::new(&at).map_err(SolveError::NotSteady)?;
        m.near_shutdown(&x);
        let f0 = model::residual(&x, &m);
        let ahead = blend(from, to, t + TANGENT_DELTA);
        let mut ma = Model::new(&ahead).map_err(SolveError::NotSteady)?;
        ma.by_cost.clone_from(&m.by_cost);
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
            mn.by_cost.clone_from(&m.by_cost);
            // a predictor past a sector's shutdown edge has no gradient back: a shorter step
            let corrected = if idle(&mn, &guess) {
                progress(&format!("IDLE refusal h {h:.2e} at t {t:.6}"));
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
                        if let Err(e) = diagnose(from, to, t, &x, &tangent, progress) {
                            progress(&format!("D failed: {e}"));
                        }
                        match arclength(from, to, t, &x, &tangent, 60, progress) {
                            Ok(Some(z)) => {
                                let at = blend(from, to, z[z.len() - 1]);
                                let m = Model::new(&at).map_err(SolveError::NotSteady)?;
                                progress(&format!(
                                    "A residual {:.2e}",
                                    m.imbalance(&z[..z.len() - 1])
                                ));
                            }
                            Ok(None) => {}
                            Err(e) => progress(&format!("A failed: {e}")),
                        }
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

/// The unknown that moves fastest along the branch: ln p of an active cell or ln w of a province.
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

/// Diagnostic of a stopped continuation (#1702, temporary): the economy near the last root `x` at
/// `t`, each corrector step past it row by row, the kinks its rows cross, the busiest country's
/// block of the Jacobian and whether longer steps get past.
pub fn diagnose(
    from: &Inputs,
    to: &Inputs,
    t: f64,
    x: &[f64],
    tangent: &[f64],
    say: &mut dyn FnMut(&str),
) -> Result<(), String> {
    let at = blend(from, to, t);
    let mut m = Model::new(&at)?;
    m.near_shutdown(x);
    let g = m.inp.n_goods();
    let n = m.active_cells.len();
    let country = |p: usize| m.inp.province_country[p];
    let s = model::evaluate(x, &m, &at.ent_a);
    let base = at.base_output();
    say(&format!(
        "D state t {t:.6} unknowns {} costed {} residual {:.2e} imbalance {:.2e}",
        x.len(),
        m.by_cost.iter().flatten().count(),
        max_abs(&model::residual(x, &m)),
        m.imbalance(x)
    ));
    let mut enterprise = vec![usize::MAX; at.n_provinces() * g];
    let mut count = vec![0; at.n_provinces() * g];
    for e in 0..at.ent_province.len() {
        enterprise[at.ent_province[e] * g + at.ent_good[e]] = e;
        count[at.ent_province[e] * g + at.ent_good[e]] += 1;
    }
    say(&format!(
        "D cells of several enterprises: {}",
        count.iter().filter(|&&c| c > 1).count()
    ));
    let row = |m: &Model, s: &model::Evaluation, i: usize, v: f64| -> String {
        if i < n {
            let c = m.active_cells[i];
            let e = enterprise[c];
            format!(
                "{v:+.3e} good {} prov {} country {} costed {} L/L0 {:.3e} D/base {:.3e} Q/base {:.3e} D/Q-1 {:+.2e} p {:.4e} dropped {}",
                c % g,
                c / g,
                country(c / g),
                m.by_cost[i].is_some(),
                s.employment[e] / m.inp.ent_l0[e],
                s.demand.data[c] / base.data[c],
                s.q.data[c] / base.data[c],
                s.demand.data[c] / s.q.data[c] - 1.0,
                s.price.data[c],
                i == m.index_row()
            )
        } else {
            let p = i - n;
            format!(
                "{v:+.3e} labour prov {p} country {} a {:+.3e} b {:+.3e} N {:.3e} w {:.4e} income {:.3e}",
                country(p),
                s.wage[p].ln() - m.ln_floor[p] - s.consumer_index[p].ln(),
                (m.employed_supply[p] - s.labour_demand[p]) / m.employed_supply[p],
                m.employed_supply[p],
                s.wage[p],
                s.income[p]
            )
        }
    };
    let top = |v: &[f64], k: usize| -> Vec<usize> {
        let mut i: Vec<usize> = (0..v.len()).collect();
        i.sort_by(|&a, &b| v[b].abs().total_cmp(&v[a].abs()));
        i.truncate(k);
        i
    };
    say("D fastest unknowns (d/dt)");
    for i in top(tangent, 15) {
        say(&format!("D   {}", row(&m, &s, i, -tangent[i])));
    }
    let mut low: Vec<usize> = (0..n).collect();
    let q = |i: usize| s.q.data[m.active_cells[i]] / base.data[m.active_cells[i]];
    low.sort_by(|&a, &b| q(a).total_cmp(&q(b)));
    say("D least output");
    for &i in low.iter().take(15) {
        say(&format!("D   {}", row(&m, &s, i, 0.0)));
    }
    let mut corner: Vec<usize> = (n..x.len()).collect();
    let gap = |i: usize| {
        let p = i - n;
        let a = s.wage[p].ln() - m.ln_floor[p] - s.consumer_index[p].ln();
        a.hypot((m.employed_supply[p] - s.labour_demand[p]) / m.employed_supply[p])
    };
    corner.sort_by(|&a, &b| gap(a).total_cmp(&gap(b)));
    say("D labour markets nearest the corner");
    for &i in corner.iter().take(10) {
        say(&format!("D   {}", row(&m, &s, i, gap(i))));
    }
    let mut poor: Vec<usize> = (0..at.n_provinces()).collect();
    let per = |p: usize| s.income[p] / m.employed_supply[p] / s.consumer_index[p];
    poor.sort_by(|&a, &b| per(a).total_cmp(&per(b)));
    say("D least income per worker");
    for &p in poor.iter().take(10) {
        say(&format!("D   {:.3e} {}", per(p), row(&m, &s, n + p, 0.0)));
    }
    // corrector steps past the root, row by row
    for h in [4e-5, 1e-3] {
        let next = blend(from, to, t + h);
        let mut mn = Model::new(&next)?;
        mn.by_cost.clone_from(&m.by_cost);
        let mut y: Vec<f64> = x.iter().zip(tangent).map(|(x, d)| x - h * d).collect();
        let mut f = model::residual(&y, &mn);
        for step in 0..5 {
            let e = model::evaluate(&y, &mn, &next.ent_a);
            say(&format!(
                "D h {h:.0e} step {step} max {:.3e} norm {:.3e} imbalance {:.3e}",
                max_abs(&f),
                norm(&f),
                mn.imbalance(&y)
            ));
            for i in top(&f, 4) {
                say(&format!("D     {}", row(&mn, &e, i, f[i])));
            }
            if max_abs(&f) < 1e-11 {
                break;
            }
            let blocks = Blocks::new(&mn, &y, &f);
            let jac = Jacobian::new(&mn, y.clone(), f.clone());
            let (dx, ok) = match solve_linear(&jac, &blocks, &f, max_abs(&f).min(FORCING)) {
                Ok(r) => r,
                Err(e) => {
                    say(&format!("D     linear solve: {e}"));
                    break;
                }
            };
            let left: Vec<f64> = jac.apply(&dx)?.iter().zip(&f).map(|(a, b)| a - b).collect();
            let i = top(&dx, 1)[0];
            say(&format!(
                "D     gmres {ok} left {:.2e} of {:.2e}, |dx| {:.3e} at {}",
                norm(&left),
                norm(&f),
                max_abs(&dx),
                row(&mn, &e, i, dx[i])
            ));
            for i in top(&left, 2) {
                say(&format!("D     left {}", row(&mn, &e, i, left[i])));
            }
            for scale in [1.0, 1e-2] {
                let z: Vec<f64> = y.iter().zip(&dx).map(|(y, d)| y - scale * d).collect();
                let fz = model::residual(&z, &mn);
                let miss: Vec<f64> = fz
                    .iter()
                    .zip(&f)
                    .map(|(a, b)| a - (1.0 - scale) * b)
                    .collect();
                let i = top(&miss, 1)[0];
                say(&format!(
                    "D     scale {scale} norm {:.3e} max {:.3e}; off linear {}",
                    norm(&fz),
                    max_abs(&fz),
                    row(&mn, &e, i, miss[i])
                ));
            }
            let cap = (STEP_CAP / max_abs(&dx)).min(1.0);
            (y, f) = solve::backtrack(&mn, &y, &dx, cap, norm(&f));
        }
    }
    // the block of the country whose unknown moves fastest, on both sides of the stop
    let c = {
        let i = top(tangent, 1)[0];
        country(if i < n { m.active_cells[i] / g } else { i - n })
    };
    let members: Vec<usize> = (0..x.len())
        .filter(|&i| country(if i < n { m.active_cells[i] / g } else { i - n }) == c)
        .collect();
    say(&format!("D country {c}: {} unknowns", members.len()));
    let spend: Vec<f64> = (0..at.n_provinces() * g).map(|i| s.spend.data[i]).collect();
    for p in (0..at.n_provinces()).filter(|&p| country(p) == c) {
        say(&format!(
            "D  {} L/N {:.3e} cpi {:.4e}",
            row(&m, &s, n + p, 0.0),
            s.labour_demand[p] / m.employed_supply[p],
            s.consumer_index[p]
        ));
        for k in 0..g {
            let i = p * g + k;
            if let Some(j) = m.active_cells.iter().position(|&a| a == i) {
                let e = enterprise[i];
                say(&format!(
                    "D    {} q {:.4e} spend {:.3e} base {:.3e} s_L {:.3} A {:.3e} L0 {:.3e} VA0 {:.3e} coef {:?}",
                    row(&m, &s, j, 0.0),
                    s.consumer_price.data[i],
                    spend[i],
                    base.data[i],
                    m.ent_s_l[e],
                    at.ent_a[e],
                    at.ent_l0[e],
                    at.ent_va0[e],
                    (0..g)
                        .map(|k| (m.ent_inputs[(e, k)] * 1e4).round() / 1e4)
                        .collect::<Vec<_>>()
                ));
            } else {
                say(&format!(
                    "D    good {k} idle, q {:.4e} spend {:.3e}",
                    s.consumer_price.data[i], spend[i]
                ));
            }
        }
    }
    for h in [-1e-3, 1e-6, 1e-3] {
        let next = blend(from, to, t + h);
        let mut mn = Model::new(&next)?;
        mn.by_cost.clone_from(&m.by_cost);
        let y: Vec<f64> = x.iter().zip(tangent).map(|(x, d)| x - h * d).collect();
        let f = model::residual(&y, &mn);
        let k = members.len();
        let mut a = vec![0.0; k * k];
        for (col, &j) in members.iter().enumerate() {
            let mut z = y.clone();
            z[j] += 1e-9;
            let fz = model::residual(&z, &mn);
            for (r, &i) in members.iter().enumerate() {
                a[r * k + col] = (fz[i] - f[i]) / 1e-9;
            }
        }
        let (sign, ln_det, small, right) = smallest(&a, k);
        say(&format!(
            "D   h {h:+.0e}: det sign {sign} ln {ln_det:.4}, smallest singular value about {small:.3e}"
        ));
        let e = model::evaluate(&y, &mn, &next.ent_a);
        for r in top(&right, 5) {
            say(&format!("D     {}", row(&mn, &e, members[r], right[r])));
        }
    }
    // rows against their own unknown
    for h in [1e-2, 3e-2, 0.1, 0.2] {
        if t + h > 1.0 {
            continue;
        }
        let next = blend(from, to, t + h);
        let mut mn = Model::new(&next)?;
        for (what, costed) in [("as before", true), ("as ln(D / Q)", false)] {
            if costed {
                mn.by_cost.clone_from(&m.by_cost);
            } else {
                mn.by_cost.fill(None);
            }
            let y: Vec<f64> = x.iter().zip(tangent).map(|(x, d)| x - h * d).collect();
            let mut trace = vec![];
            let r = corrector(&mn, &y, solve::TOL, 40, None, &mut |l| {
                trace.push(l.to_owned())
            });
            say(&format!(
                "D jump {h} {what}: {} | {}",
                match r {
                    Ok(Some((_, k))) => format!("root in {k} steps"),
                    Ok(None) => "none".into(),
                    Err(e) => e.to_string(),
                },
                trace.last().cloned().unwrap_or_default()
            ));
        }
    }
    Ok(())
}

/// Sign and ln |det| of the k x k `a`, about its smallest singular value and the right singular
/// vector, by inverse iteration on a^T a (temporary).
fn smallest(a: &[f64], k: usize) -> (i32, f64, f64, Vec<f64>) {
    let (mut lu, mut piv, mut sign, mut ln) = (a.to_vec(), (0..k).collect::<Vec<_>>(), 1, 0.0);
    for c in 0..k {
        let p = (c..k)
            .max_by(|&i, &j| lu[i * k + c].abs().total_cmp(&lu[j * k + c].abs()))
            .unwrap();
        if p != c {
            for j in 0..k {
                lu.swap(c * k + j, p * k + j);
            }
            piv.swap(c, p);
            sign = -sign;
        }
        let d = lu[c * k + c];
        if d < 0.0 {
            sign = -sign;
        }
        ln += d.abs().ln();
        for i in c + 1..k {
            let l = lu[i * k + c] / d;
            lu[i * k + c] = l;
            for j in c + 1..k {
                lu[i * k + j] -= l * lu[c * k + j];
            }
        }
    }
    let mut v = vec![1.0 / (k as f64).sqrt(); k];
    let mut size = 0.0;
    for _ in 0..30 {
        // a^T z = v: U^T L^T P z = v
        let mut z = v.clone();
        for i in 0..k {
            for j in 0..i {
                z[i] -= lu[j * k + i] * z[j];
            }
            z[i] /= lu[i * k + i];
        }
        for i in (0..k).rev() {
            for j in i + 1..k {
                z[i] -= lu[j * k + i] * z[j];
            }
        }
        // a w = z' with z' = P^T z, so L U w = z
        let mut w = z;
        for i in 0..k {
            for j in 0..i {
                w[i] -= lu[i * k + j] * w[j];
            }
        }
        for i in (0..k).rev() {
            for j in i + 1..k {
                w[i] -= lu[i * k + j] * w[j];
            }
            w[i] /= lu[i * k + i];
        }
        size = norm(&w);
        v = w.iter().map(|w| w / size).collect();
    }
    (sign, ln, size.powf(-0.5), v)
}

/// Pseudo-arclength continuation from the root `x` at `t` along `tangent` (dx/dt = -tangent),
/// which follows the branch round a turning point (temporary, #1702).
pub fn arclength(
    from: &Inputs,
    to: &Inputs,
    t: f64,
    x: &[f64],
    tangent: &[f64],
    points: usize,
    say: &mut dyn FnMut(&str),
) -> Result<Option<Vec<f64>>, String> {
    let n = x.len();
    let mut z: Vec<f64> = x.iter().copied().chain([t]).collect();
    let mut dir: Vec<f64> = tangent.iter().map(|d| -d).chain([1.0]).collect();
    let size = norm(&dir);
    dir.iter_mut().for_each(|d| *d /= size);
    let mut ds = 1e-4 * size;
    let slope = |m: &Model, z: &[f64], f: &[f64]| -> Result<Vec<f64>, String> {
        let ahead = blend(from, to, z[n] + TANGENT_DELTA);
        let mut ma = Model::new(&ahead)?;
        ma.by_cost.clone_from(&m.by_cost);
        Ok(model::residual(&z[..n], &ma)
            .iter()
            .zip(f)
            .map(|(a, b)| (a - b) / TANGENT_DELTA)
            .collect())
    };
    // [J F_t; dir] y = b
    let solve = |m: &Model, z: &[f64], f: &[f64], ft: &[f64], dir: &[f64], b: &[f64], rtol: f64| {
        let blocks = Blocks::new(m, &z[..n], f);
        let jac = Jacobian::new(m, z[..n].to_vec(), f.to_vec());
        let q = blocks.apply(ft);
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
        let pre = |r: &[f64]| -> Vec<f64> {
            let y = blocks.apply(&r[..n]);
            let last = (r[n] - dot(&dir[..n], &y)) / (dir[n] - dot(&dir[..n], &q));
            y.iter()
                .zip(&q)
                .map(|(y, q)| y - q * last)
                .chain([last])
                .collect()
        };
        let (u, ok) = solve::gmres(
            &mut |v| {
                let y = pre(v);
                let mut r = jac.apply(&y[..n])?;
                r.iter_mut().zip(ft).for_each(|(r, f)| *r += f * y[n]);
                r.push(dot(dir, &y));
                Ok(r)
            },
            b,
            rtol,
            crate::precondition::KRYLOV,
            1,
        )?;
        Ok::<_, String>((pre(&u), ok))
    };
    for point in 0..points {
        let at = blend(from, to, z[n]);
        let mut costed = Model::new(&at)?;
        costed.near_shutdown(&z[..n]);
        let by_cost = costed.by_cost.clone();
        let mut done = false;
        while !done {
            let mut y: Vec<f64> = z.iter().zip(&dir).map(|(z, d)| z + ds * d).collect();
            let ends = y[n] >= 1.0;
            let mut found = None;
            let mut last = 0.0;
            for step in 0..12 {
                let inp = blend(from, to, y[n]);
                let mut m = Model::new(&inp)?;
                m.by_cost.clone_from(&by_cost);
                let f = model::residual(&y[..n], &m);
                last = max_abs(&f);
                if !last.is_finite() {
                    break;
                }
                if last <= solve::TOL && m.imbalance(&y[..n]) <= 1e-8 {
                    found = Some(step);
                    break;
                }
                let ft = slope(&m, &y, &f)?;
                let along: f64 = y
                    .iter()
                    .zip(&z)
                    .zip(&dir)
                    .map(|((y, z), d)| (y - z) * d)
                    .sum();
                let mut b = f.clone();
                b.push(along - ds);
                let Ok((dz, _)) = solve(&m, &y, &f, &ft, &dir, &b, last.min(FORCING)) else {
                    break;
                };
                let cap = (STEP_CAP / max_abs(&dz)).min(1.0);
                y.iter_mut().zip(&dz).for_each(|(y, d)| *y -= cap * d);
            }
            match found {
                Some(steps) => {
                    let inp = blend(from, to, y[n]);
                    let mut m = Model::new(&inp)?;
                    m.by_cost.clone_from(&by_cost);
                    let f = model::residual(&y[..n], &m);
                    let ft = slope(&m, &y, &f)?;
                    let mut b = vec![0.0; n + 1];
                    b[n] = 1.0;
                    let (mut next, ok) = solve(&m, &y, &f, &ft, &dir, &b, 1e-6)?;
                    let size = norm(&next);
                    next.iter_mut().for_each(|d| *d /= size);
                    let turn: f64 = next.iter().zip(&dir).map(|(a, b)| a * b).sum();
                    let minus: Vec<f64> = next[..n].iter().map(|d| -d / next[n]).collect();
                    say(&format!(
                        "A {point} t {:.8} dt/ds {:+.3e} ds {ds:.2e} in {steps}, turn {turn:.4}, tangent {ok}; {}",
                        y[n],
                        next[n],
                        fastest(&m, &minus)
                    ));
                    dir = next;
                    z = y;
                    if steps <= 5 {
                        ds *= 1.7;
                    }
                    done = true;
                    if ends && (z[n] - 1.0).abs() < 0.2 {
                        say("A reached t 1");
                        return Ok(Some(z));
                    }
                }
                None => {
                    ds *= 0.4;
                    if ds < 1e-9 {
                        say(&format!("A stops at t {:.8}, residual {last:.2e}", z[n]));
                        return Ok(None);
                    }
                }
            }
        }
    }
    say(&format!("A at t {:.8} after {points} points", z[n]));
    Ok(Some(z))
}
