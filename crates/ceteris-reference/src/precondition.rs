//! The province-block preconditioner of the reference solver's GMRES: goods, inputs and labour of
//! one province meet in its own markets, so its block of the Jacobian holds the stiff part of the
//! system and trade couples the blocks.

use rayon::prelude::*;

use crate::model::{self, Model};
use crate::solve::{Jacobian, gmres};

/// Krylov vectors of one preconditioned GMRES cycle.
pub const KRYLOV: usize = 200;
/// Forward-difference step of the province blocks.
pub const BLOCK_DELTA: f64 = 1e-7;
/// Provinces perturbed together when the blocks are differenced: those equal mod COLOURS.
pub const COLOURS: usize = 16;

/// Block-Jacobi preconditioner: each province's block of the Jacobian (its active cells, then
/// its wage, then its labour unknowns), by forward differences that perturb one slot of every
/// [`COLOURS`]-th province at once, LU-factored with partial pivoting.
#[derive(Clone)]
pub(crate) struct Blocks {
    members: Vec<Vec<usize>>,
    lu: Vec<Vec<f64>>,
    pivot: Vec<Vec<usize>>,
}

impl Blocks {
    pub(crate) fn new(m: &Model, x: &[f64], f0: &[f64]) -> Self {
        let g = m.inp.n_goods();
        let n_provinces = m.inp.n_provinces();
        let n_cells = m.active_cells.len();
        // the slot of each labour unknown: after the wage, in order in its province
        let mut taken = vec![0; n_provinces];
        let own: Vec<(usize, usize)> = m
            .by_labour
            .iter()
            .map(|&(e, _)| {
                let p = m.inp.ent_province[e];
                taken[p] += 1;
                (p, g + taken[p])
            })
            .collect();
        let slots = g + 1 + taken.iter().max().copied().unwrap_or(0);
        let slot = |i: usize| -> (usize, usize) {
            if i < n_cells {
                let c = m.active_cells[i];
                (c / g, c % g)
            } else if i < m.n_prices() {
                (i - n_cells, g)
            } else {
                own[i - m.n_prices()]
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
        // one residual per colour and slot, on the rayon pool; the blocks are filled in order
        let columns: Vec<(usize, usize)> = (0..COLOURS)
            .flat_map(|colour| (0..slots).map(move |s| (colour, s)))
            .collect();
        let moved: Vec<Option<Vec<f64>>> = columns
            .par_iter()
            .map(|&(colour, s)| {
                let mut y = x.to_vec();
                let mut moved = false;
                for (i, yi) in y.iter_mut().enumerate() {
                    let (p, sl) = slot(i);
                    if p % COLOURS == colour && sl == s {
                        *yi += BLOCK_DELTA;
                        moved = true;
                    }
                }
                moved.then(|| model::residual(&y, m))
            })
            .collect();
        for (&(colour, s), f1) in columns.iter().zip(&moved) {
            let Some(f1) = f1 else { continue };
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

    pub(crate) fn apply(&self, v: &[f64]) -> Vec<f64> {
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

/// `jac^-1 b` by GMRES right-preconditioned with `blocks`, and whether it reached `rtol` within
/// [`KRYLOV`] products.
pub(crate) fn solve_linear(
    jac: &Jacobian,
    blocks: &Blocks,
    b: &[f64],
    rtol: f64,
) -> Result<(Vec<f64>, bool), String> {
    let (u, reached) = gmres(&mut |v| jac.apply(&blocks.apply(v)), b, rtol, KRYLOV, 1)?;
    Ok((blocks.apply(&u), reached))
}
