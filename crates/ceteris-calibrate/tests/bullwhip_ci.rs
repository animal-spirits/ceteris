#![allow(clippy::disallowed_methods)] // tests are not hashed
//! Z14, the beer game, on a calibrated pack, report-only (#1169, part of #474): whether
//! household demand noise grows as it passes up the pack's input links under today's
//! stock-target order rule (econ SPEC, Production). The toy chain of #1169 shows none; this
//! takes the same measure where many goods use themselves and each other.
//!
//! From the calibrated steady state, every tick each country's within-category household weight
//! of every good is set to its base times 1 + 0.05 u, u uniform on [-1, 1] from one fixed
//! splitmix64 stream, and each category renormalised to 1 (as `econ.alpha.<c>.<g>` does for one
//! good, ADR 0422). Measured on ticks 120 to 1,200 (`BULLWHIP_TICKS` sets the end), each series
//! over its own mean, summed over the world:
//!
//! - D_g, the demand facing producers of good g: households' notional demand for g plus every
//!   enterprise's orders of g, in units of g.
//! - O_gh, the orders of input h placed by the enterprises that make g, in units of h.
//!
//! The bullwhip ratio of a link g to h is var(O_gh) / var(D_g): the variance of the orders a
//! stage passes up over the variance of the demand it faces (Lee, Padmanabhan and Whang 1997).
//! Upstreamness U_h is Antras, Chor, Fally and Hillberry's (2012), from the window's mean flows:
//! U_h = 1 + sum_g (mean O_gh / mean D_h) U_g.
//!
//! Pass numbers, fixed before the first run (Z14: the bullwhip ratio above 1, rising up the
//! chain under stock-target ordering): the median link ratio above 1, and Spearman's rank
//! correlation between a link's ratio and its input's upstreamness above 0. Report-only: the
//! verdicts are printed, not asserted, until a rule change (C4) is graded on them.
//!
//! Local inputs are drawn in the same tick by the province's chain (econ SPEC, Production), not
//! ordered, so a link to a local input carries no order rule; the same two numbers over the
//! links to traded inputs are printed beside the verdicts as a diagnostic (added after the
//! first run, which counted all links; the verdicts are unchanged).
//!
//! Needs `CETERIS_PACK` set to a calibrated pack; skips without it. Run with `--release`.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use ceteris_core::sim::Sim;
use ceteris_econ::systems::{SEED, schedule};
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_trade::goods::p2::TRADED;

const BURN_IN: u32 = 120;
/// Half-width of the multiplicative shake on each household weight.
const SHAKE: f64 = 0.05;

/// splitmix64 (Steele, Lea and Flood 2014), mapped to [-1, 1].
fn uniform(state: &mut u64) -> f64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
}

fn mean(xs: &[f64]) -> f64 {
    xs.iter().sum::<f64>() / xs.len() as f64
}

/// Variance of `xs` divided by its mean.
fn relative_variance(xs: &[f64]) -> f64 {
    let m = mean(xs);
    xs.iter().map(|x| (x / m - 1.0).powi(2)).sum::<f64>() / xs.len() as f64
}

/// Ranks from 1, ties sharing their mean rank.
fn ranks(xs: &[f64]) -> Vec<f64> {
    let mut order: Vec<usize> = (0..xs.len()).collect();
    order.sort_by(|&a, &b| xs[a].total_cmp(&xs[b]));
    let mut r = vec![0.0; xs.len()];
    let mut i = 0;
    while i < order.len() {
        let mut j = i;
        while j + 1 < order.len() && xs[order[j + 1]] == xs[order[i]] {
            j += 1;
        }
        for &k in &order[i..=j] {
            r[k] = (i + j) as f64 / 2.0 + 1.0;
        }
        i = j + 1;
    }
    r
}

fn spearman(a: &[f64], b: &[f64]) -> f64 {
    let (ra, rb) = (ranks(a), ranks(b));
    let (ma, mb) = (mean(&ra), mean(&rb));
    let cov: f64 = ra.iter().zip(&rb).map(|(x, y)| (x - ma) * (y - mb)).sum();
    let va: f64 = ra.iter().map(|x| (x - ma).powi(2)).sum();
    let vb: f64 = rb.iter().map(|y| (y - mb).powi(2)).sum();
    cov / (va * vb).sqrt()
}

#[test]
fn bullwhip_on_the_packs_input_links() {
    let Some(dir) = std::env::var_os("CETERIS_PACK").map(PathBuf::from) else {
        eprintln!("skipping: CETERIS_PACK unset");
        return;
    };
    let ticks: u32 = std::env::var("BULLWHIP_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1_200);
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let inputs = EconInputs::from_pack(&graph, &dir).unwrap();
    assert!(inputs.steady.is_some(), "no calibrated steady state");
    let trade = inputs.trade_params();
    let params = EconParams {
        drift: false,
        ..EconParams::default()
    };
    let mut sim = Sim::new(
        EconWorld::new(Arc::new(inputs), params, trade),
        schedule(),
        SEED,
    );
    let (ng, np, ne) = {
        let i = sim.world().inputs();
        (i.n_goods(), i.n_pops(), i.n_enterprises())
    };
    let made: Vec<usize> = sim.world().inputs().enterprises.good[..ne]
        .iter()
        .map(|&g| g as usize)
        .collect();
    let base = sim.world().layout().pigl.clone();
    let mut state = 0x5eed_0014_u64;
    let mut d = vec![vec![]; ng];
    let mut o = vec![vec![]; ng * ng];
    let t = Instant::now();
    for tick in 0..ticks {
        let mut w = base.clone();
        for pw in &mut w {
            for g in 0..pw.within.len() {
                pw.within[g] *= 1.0 + SHAKE * uniform(&mut state);
            }
            let mut sum = [0.0; ceteris_econ::demand::N_CATEGORIES];
            for (g, &c) in pw.category.iter().enumerate() {
                sum[c as usize] += pw.within[g];
            }
            for (g, &c) in pw.category.iter().enumerate() {
                if sum[c as usize] > 0.0 {
                    pw.within[g] /= sum[c as usize];
                }
            }
        }
        sim.world_mut().set_household_weights(w);
        sim.step().unwrap_or_else(|v| panic!("{v}"));
        if tick < BURN_IN {
            continue;
        }
        let sc = &sim.world().scratch;
        let mut dt = vec![0.0; ng];
        let mut ot = vec![0.0; ng * ng];
        for row in sc.pop_demand[..np * ng].chunks(ng) {
            for (a, b) in dt.iter_mut().zip(row) {
                *a += b;
            }
        }
        for (e, &g) in made.iter().enumerate() {
            for h in 0..ng {
                let q = sc.ent_order[e * ng + h];
                dt[h] += q;
                ot[g * ng + h] += q;
            }
        }
        for (s, q) in d.iter_mut().zip(dt) {
            s.push(q);
        }
        for (s, q) in o.iter_mut().zip(ot) {
            s.push(q);
        }
    }
    eprintln!(
        "{ng} goods, {np} pops, {ne} enterprises, {ticks} ticks ({:.0} s)",
        t.elapsed().as_secs_f64()
    );
    let md: Vec<f64> = d.iter().map(|s| mean(s)).collect();
    let mo: Vec<f64> = o.iter().map(|s| mean(s)).collect();
    let mut u = vec![1.0; ng];
    for _ in 0..100_000 {
        let next: Vec<f64> = (0..ng)
            .map(|h| {
                1.0 + (0..ng)
                    .filter(|_| md[h] > 0.0)
                    .map(|g| mo[g * ng + h] / md[h] * u[g])
                    .sum::<f64>()
            })
            .collect();
        let step = next
            .iter()
            .zip(&u)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max);
        u = next;
        if step < 1e-12 {
            break;
        }
    }
    let vd: Vec<f64> = d.iter().map(|s| relative_variance(s)).collect();
    eprintln!("  good  var(D)     U");
    for g in 0..ng {
        eprintln!("  {g:<5} {:<10.3e} {:.3}", vd[g], u[g]);
    }
    let (mut ratio, mut up, mut traded) = (vec![], vec![], vec![]);
    eprintln!("  link    ratio      mean order");
    for g in 0..ng {
        for h in 0..ng {
            let s = &o[g * ng + h];
            if mo[g * ng + h] > 0.0 && vd[g] > 0.0 {
                let r = relative_variance(s) / vd[g];
                eprintln!("  {g:>2}->{h:<3} {r:<10.4} {:.3e}", mo[g * ng + h]);
                ratio.push(r);
                up.push(u[h]);
                traded.push(h < TRADED);
            }
        }
    }
    let median = |r: &[f64]| {
        let mut s = r.to_vec();
        s.sort_by(f64::total_cmp);
        let n = s.len();
        (s[(n - 1) / 2] + s[n / 2]) / 2.0
    };
    let n = ratio.len();
    let (median_all, rho) = (median(&ratio), spearman(&ratio, &up));
    let pick = |xs: &[f64]| -> Vec<f64> {
        xs.iter()
            .zip(&traded)
            .filter(|p| *p.1)
            .map(|p| *p.0)
            .collect()
    };
    let (tr, tu) = (pick(&ratio), pick(&up));
    let above = ratio.iter().filter(|&&r| r > 1.0).count();
    eprintln!("{n} links, {above} with ratio above 1");
    eprintln!(
        "median link ratio {median_all:.4} above 1: {}",
        median_all > 1.0
    );
    eprintln!("Spearman(ratio, input's U) {rho:.4} above 0: {}", rho > 0.0);
    eprintln!(
        "diagnostic, {} links to traded inputs: median ratio {:.4}, Spearman {:.4}",
        tr.len(),
        median(&tr),
        spearman(&tr, &tu)
    );
}
