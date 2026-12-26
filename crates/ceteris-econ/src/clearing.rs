//! Prices that clear every market within the month (S01, DESIGN 8.2, RFC 0465; `econ.price_formation` = 1). Before the month's
//! hiring, a search finds the prices at which what is ordered in every market is what its enterprise would choose to make at the
//! going wage. The month then runs at those prices, with its stocks and its rationing.

use rayon::prelude::*;

use crate::production::{labour_for_value_added, marginal_value_added, rho};
use crate::systems::{demand, source};
use crate::world::{EconWorld, WAGE, to_minor};
use ceteris_core::ledger::{Entry, PostScratch};
use ceteris_numerics::{Anderson, cholesky};

/// The widest gap, in log orders over goods, that counts as clear.
pub const TOLERANCE: f64 = 1e-3;
/// Trial months at most.
pub const MAX_TRIALS: u32 = 60;
/// Past trials the acceleration mixes.
const MEMORY: usize = 10;

/// How the last search ended.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Search {
    /// Trial months run.
    pub trials: u32,
    /// The widest gap left in a market whose price could still move.
    pub gap: f64,
    /// Markets held at the bound of a month's price move.
    pub bound: u32,
}

/// The markets that clear: those with an enterprise that can make the good.
fn markets(w: &EconWorld) -> Vec<usize> {
    let ent = &w.inputs.enterprises;
    let ng = w.inputs.n_goods();
    let mut cells: Vec<usize> = (0..w.inputs.n_enterprises())
        .map(|e| ent.province[e] as usize * ng + usize::from(ent.good[e]))
        .filter(|&c| w.markets.active[c])
        .collect();
    let all = cells.len();
    cells.sort_unstable();
    cells.dedup();
    assert_eq!(all, cells.len(), "a market has one enterprise");
    cells
}

/// What the month would be at the log prices and log outputs `x`, first those of the enterprises' markets, then the outputs: the
/// gaps ln(asked / posted) and ln(ordered / made). `asked` is the price at which an enterprise would make its output, its marginal
/// cost at the going wage with all inputs at hand. Orders are what households, governments and investors want at the prices and the
/// inputs of the outputs. A stock that runs out or is being filled moves no price.
fn gaps(w: &EconWorld, cells: &[usize], x: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let n = cells.len();
    let mut t = w.clone();
    let mut made = vec![0.0; t.markets.price.len()];
    for (j, &c) in cells.iter().enumerate() {
        t.markets.price[c] = libm::exp(x[j]);
        made[c] = libm::exp(x[n + j]);
    }
    pay_wages(&mut t, &made);
    demand(&mut t);
    order_inputs(&mut t, &made);
    source(&mut t);
    let (inp, lay, sc) = (&*t.inputs, &*t.layout, &t.scratch);
    let (ng, nt) = (inp.n_goods(), inp.goods.traded);
    let buyer = crate::systems::buyer_index(&t);
    let index = buyer.as_deref().unwrap_or(&t.price_index);
    let ent = &inp.enterprises;
    let r = rho(t.params.sigma_fl);
    let (mut asked, mut rise) = (vec![f64::NAN; made.len()], vec![0.0; made.len()]);
    for e in 0..inp.n_enterprises() {
        let (i, g) = (ent.province[e] as usize, usize::from(ent.good[e]));
        let c = i * ng + g;
        let (a, l0) = crate::systems::tech(inp, &sc.drift, &sc.cap, e);
        let (s_l, va0) = (inp.ent_s_l(e), ent.va0[e]);
        let labour = |y: f64| {
            let l = labour_for_value_added(lay.a_va[e] * y, a, va0, l0, s_l, r).max(1e-6 * l0);
            lay.a_va[e] * t.wage[i] / marginal_value_added(a, va0, l0, s_l, r, l)
        };
        let inputs: f64 = (0..ng)
            .filter(|&k| lay.coef[e][k] > 0.0)
            .map(|k| lay.coef[e][k] * index[i * ng + k])
            .sum();
        asked[c] = inputs + labour(made[c]);
        let more = inputs + labour(made[c] * (1.0 + STEP));
        rise[c] = (libm::log(more / asked[c]) / STEP).clamp(0.0, 1e3);
        if rise[c].is_nan() {
            rise[c] = 1e3;
        }
    }
    let gap = |to: f64, from: f64| {
        let gap = libm::log(to / from);
        if gap.is_nan() {
            0.0
        } else {
            gap.clamp(-WIDEST, WIDEST)
        }
    };
    let prices = cells.iter().map(|&c| gap(asked[c], t.markets.price[c]));
    let outputs = cells.iter().map(|&c| {
        let (i, g) = (c / ng, c % ng);
        let orders = if g < nt {
            t.markets.demand_int[c] + t.markets.demand_hh[c]
        } else {
            let people: f64 = lay.pops(i).map(|k| sc.pop_demand[k * ng + g]).sum();
            let firms: f64 = lay.enterprises(i).map(|e| sc.ent_order[e * ng + g]).sum();
            let state = sc.gov_spend.get(c).map_or(0.0, |&v| v / t.markets.price[c]);
            people + firms + state
        };
        gap(orders, made[c])
    });
    let gaps = prices.chain(outputs).collect();
    (gaps, cells.iter().map(|&c| rise[c]).collect())
}

/// The relative step of the slope of a marginal cost.
const STEP: f64 = 1e-4;

/// The widest gap a trial reports: past it a step says no more.
const WIDEST: f64 = 1.0;

/// How far above its last or normal output, in logs, a market may be sought.
const FURTHEST: f64 = core::f64::consts::LN_10;

/// The month's wages for the output `made`, paid to the people of each province as [`crate::systems::produce`] splits them, since
/// households spend them within the month.
fn pay_wages(t: &mut EconWorld, made: &[f64]) {
    let (inp, lay) = (t.inputs.clone(), t.layout.clone());
    let (ng, ent) = (inp.n_goods(), &inp.enterprises);
    let r = rho(t.params.sigma_fl);
    let mut entries = Vec::new();
    for i in 0..inp.n_provinces() {
        let shares = |of: &[f64]| -> (Vec<f64>, f64) {
            let effective: Vec<f64> = (lay.pops(i))
                .map(|k| t.params.edu_eff[usize::from(inp.pops.edu[k])] * of[k])
                .collect();
            let all = effective.iter().sum();
            (effective, all)
        };
        let (mut effective, mut all) = shares(&t.employed);
        // a trial can hire where nobody works yet
        if all <= 0.0 {
            (effective, all) = shares(&t.people.labour_force);
        }
        if all <= 0.0 {
            continue;
        }
        for e in lay.enterprises(i) {
            let (a, l0) = crate::systems::tech(&inp, &t.scratch.drift, &t.scratch.cap, e);
            let y = made[i * ng + usize::from(ent.good[e])];
            let l = labour_for_value_added(lay.a_va[e] * y, a, ent.va0[e], l0, inp.ent_s_l(e), r);
            let bill = t.wage[i] * l.min(t.people.supply[i]);
            for (k, x) in lay.pops(i).zip(&effective) {
                let amount = to_minor(bill * x / all);
                if amount > 0 {
                    entries.push(Entry {
                        flow: WAGE,
                        from: lay.accounts.enterprise[e],
                        to: lay.accounts.pop[k],
                        amount,
                    });
                }
            }
        }
    }
    t.ledger.post(&entries, &mut PostScratch::default());
}

/// Each enterprise orders the inputs of the output `made` of its market, and its capital's goods.
fn order_inputs(t: &mut EconWorld, made: &[f64]) {
    let (inp, lay) = (&*t.inputs, &*t.layout);
    let (ng, nt, ent) = (inp.n_goods(), inp.goods.traded, &inp.enterprises);
    let (index, capital) = (&t.price_index, t.capital.as_ref());
    let sc = &mut t.scratch;
    sc.ent_order
        .par_chunks_mut(ng)
        .zip(sc.ent_spend.par_chunks_mut(ng))
        .enumerate()
        .for_each(|(e, (orders, spend))| {
            let i = ent.province[e] as usize;
            let y = made[i * ng + usize::from(ent.good[e])];
            let mut need = vec![0.0; ng];
            if let Some(c) = capital {
                c.need(e, &mut need);
            }
            for k in 0..ng {
                orders[k] = lay.coef[e][k] * y + need[k];
                let p = index[i * ng + k];
                spend[k] = if k < nt && orders[k] > 0.0 && p.is_finite() {
                    orders[k] * p
                } else {
                    0.0
                };
            }
        });
}

/// Sets the prices of the month. Each moves by no more than the price rule's clip around expected inflation; a market that
/// would need more stays at the bound.
pub fn clear_prices(w: &mut EconWorld) -> Search {
    // the refresh of the buyers' prices that the month's start began read last month's; it is taken and done again below
    w.refresh_price_index();
    let cells = markets(w);
    let (n, ng) = (cells.len(), w.inputs.n_goods());
    let c_max = w.trade.c_max;
    let mut x: Vec<f64> = (cells.iter())
        .map(|&c| libm::log(w.markets.price[c]) + w.expected_inflation_at(c / ng))
        .collect();
    let mut last = x.clone();
    // the search starts at last month's output, and at the normal one where nothing was made
    let ent = &w.inputs.enterprises;
    let mut normal = vec![0.0; n];
    for e in 0..w.inputs.n_enterprises() {
        let c = ent.province[e] as usize * ng + usize::from(ent.good[e]);
        if let Ok(j) = cells.binary_search(&c) {
            normal[j] = ent.va0[e] / w.layout.a_va[e];
        }
    }
    let made = cells.iter().zip(&normal).map(|(&c, &y)| {
        let last = w.markets.supply[c];
        libm::log(if last > 0.0 { last } else { y })
    });
    x.extend(made.clone());
    last.extend(made);
    // an output beyond ten times the larger of last month's and the normal one is no answer
    let most: Vec<f64> = (last[n..].iter().zip(&normal))
        .map(|(l, y)| l.max(libm::log(*y)) + FURTHEST)
        .collect();
    let bounded = |v: f64, i: usize| {
        if i < n {
            v.clamp(last[i] - c_max, last[i] + c_max)
        } else {
            v.min(most[i - n])
        }
    };
    let fall: Vec<f64> = (cells.iter().map(|c| c % ng))
        .map(|g| {
            if g < w.inputs.goods.traded {
                1.0 + w.trade.theta[g]
            } else {
                0.5
            }
        })
        .collect();
    // the trial with the smallest gaps taken together: one market that cannot clear leaves the widest gap as it is
    let mut best: Option<(f64, Search, Vec<f64>)> = None;
    let mut mix = Anderson::new(MEMORY);
    let mut trials = 0;
    while trials < MAX_TRIALS {
        trials += 1;
        let (r, rise) = gaps(w, &cells, &x);
        // each market by itself: its orders fall by `fall` and its marginal cost rises by `rise` per unit of price and output
        let mut f = x.clone();
        for j in 0..n {
            let step = (r[j] + rise[j] * r[n + j]) / (1.0 + rise[j] * fall[j]);
            f[j] = bounded(x[j] + step, j);
            f[n + j] = bounded(x[n + j] + r[n + j] - fall[j] * (f[j] - x[j]), n + j);
        }
        let g: Vec<f64> = f.iter().zip(&x).map(|(f, x)| f - x).collect();
        let held = |i: usize| g[i] == 0.0 && r[i] != 0.0;
        let (gap, all) = (0..2 * n)
            .filter(|&i| !held(i))
            .fold((0.0f64, 0.0), |(m, s), i| {
                (m.max(r[i].abs()), s + r[i] * r[i])
            });
        let clear = gap <= TOLERANCE;
        if clear || best.as_ref().is_none_or(|b| all < b.0) {
            let bound = (0..n).filter(|&i| held(i)).count() as u32;
            best = Some((all, Search { trials, gap, bound }, x.clone()));
        }
        if clear {
            break;
        }
        let next = (mix.step(x.clone(), g, &f, least_squares))
            .unwrap_or(None)
            .filter(|next| next.iter().all(|v| v.is_finite()))
            .unwrap_or(f);
        x = next
            .into_iter()
            .enumerate()
            .map(|(i, v)| bounded(v, i))
            .collect();
    }
    let (_, search, x) = best.expect("a trial ran");
    for (&c, &p) in cells.iter().zip(&x) {
        w.markets.price[c] = libm::exp(p);
    }
    // the month's hiring and orders read the prices just found
    w.refresh_price_index();
    Search { trials, ..search }
}

/// The least-squares combination of `columns` nearest `b`, by the normal equations with a small ridge, each product a sum in index
/// order.
fn least_squares(columns: &[Vec<f64>], b: &[f64]) -> Result<Vec<f64>, ()> {
    let n = columns.len();
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let mut a = vec![0.0; n * n];
    let rows: Vec<Vec<f64>> = (0..n)
        .into_par_iter()
        .map(|i| (0..=i).map(|j| dot(&columns[i], &columns[j])).collect())
        .collect();
    let top = rows
        .iter()
        .enumerate()
        .fold(0.0f64, |m, (i, r)| m.max(r[i]));
    for (i, row) in rows.iter().enumerate() {
        for (j, v) in row.iter().enumerate() {
            a[i * n + j] = *v;
        }
        a[i * n + i] += 1e-12 * top;
    }
    cholesky(&mut a, n).ok_or(())?;
    let mut y: Vec<f64> = columns.iter().map(|c| dot(c, b)).collect();
    for i in 0..n {
        for j in 0..i {
            y[i] -= a[i * n + j] * y[j];
        }
        y[i] /= a[i * n + i];
    }
    for i in (0..n).rev() {
        for j in i + 1..n {
            y[i] -= a[j * n + i] * y[j];
        }
        y[i] /= a[i * n + i];
    }
    Ok(y)
}
