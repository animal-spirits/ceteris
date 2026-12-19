//! Stage 2's scaling: the Sinkhorn engine and its numeric helpers.

use super::*;

/// The scaling's stop tolerance after a pass that changed by `change`.
pub(super) fn inner_tol(change: f64) -> f64 {
    (INNER_PER_OUTER * change).clamp(SINKHORN_TOL, INNER_TOL_MAX)
}

pub(super) fn bincount(
    index: &[usize],
    weights: impl IntoIterator<Item = f64>,
    n: usize,
) -> Vec<f64> {
    let mut out = vec![0.0; n];
    for (&i, w) in index.iter().zip(weights) {
        out[i] += w;
    }
    out
}

/// numpy's `maximum`: NaN wins.
pub(super) fn np_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

pub(super) fn np_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}

/// Python's builtin `max`: the first argument unless a later one is larger, so a NaN after the
/// first is passed over.
pub(super) fn py_max(values: impl IntoIterator<Item = f64>) -> f64 {
    let mut it = values.into_iter();
    let first = it.next().expect("py_max of nothing");
    it.fold(first, |m, v| if v > m { v } else { m })
}

pub(super) fn divide_where(num: f64, den: f64, on: bool, otherwise: f64) -> f64 {
    if on { num / den } else { otherwise }
}

/// An Anderson history: iterates and their residuals.
type History = (Vec<Vec<f64>>, Vec<Vec<f64>>);

/// Successive differences of the history of Anderson mixing, as columns.
pub(super) fn diffs(history: &[Vec<f64>]) -> Vec<Vec<f64>> {
    history
        .windows(2)
        .map(|w| w[1].iter().zip(&w[0]).map(|(b, a)| b - a).collect())
        .collect()
}

/// `f - (dx + dg) @ gamma`.
pub(super) fn mix(f: &[f64], dx: &[Vec<f64>], dg: &[Vec<f64>], gamma: &[f64]) -> Vec<f64> {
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
