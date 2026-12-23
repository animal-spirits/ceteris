//! The moving reference of ADR 0243: the frictionless equilibrium at each date of the trend
//! path. Country i's effective labour is A_i L_i ((1 + g_i)(1 + n_i))^t and its population grows
//! with its labour force (RFC 0376); prices and wages are detrended, so the price trend pi* does
//! not enter. Each solve starts from the previous root.

use crate::io::Inputs;
use crate::model::{Model, RHO_CD};
use crate::solve::{self, Equilibrium, SolveError, TOL};

/// `inp` at month `t` of the path: labour supply, each pop's effective labour and population
/// grow at (1 + n_i)^t, enterprise productivity and the value of non-employment at (1 +
/// g_i)^t. Zero trends return `inp` unchanged.
pub fn at_month(inp: &Inputs, t: u32) -> Inputs {
    let mut out = inp.clone();
    if inp.trends.is_zero() {
        return out;
    }
    let t = f64::from(t);
    for (p, l) in out.labour_supply.iter_mut().enumerate() {
        *l *= (1.0 + inp.trends.n[inp.province_country[p]]).powf(t);
    }
    // a pop's share of its province's wages is e_k LF_k / L^s, so both grow together
    for k in 0..out.pop_effective.len() {
        let f = (1.0 + inp.trends.n[inp.province_country[inp.pop_province[k]]]).powf(t);
        out.pop_effective[k] *= f;
        out.pop_population[k] *= f;
    }
    // the value of non-employment grows with productivity, as the wage does on a balanced path
    for (p, v) in out.nonemployment.iter_mut().enumerate() {
        *v *= (1.0 + inp.trends.g[inp.province_country[p]]).powf(t);
    }
    for (e, a) in out.ent_a.iter_mut().enumerate() {
        let c = inp.province_country[inp.ent_province[e]];
        *a *= (1.0 + inp.trends.g[c]).powf(t);
    }
    out
}

/// `inp` at the drifted fundamentals of a run (ADRs 0594, 0595): `drift[c]` is country c's
/// multipliers [A, L0] of the agent model's initial drift at the tick read (ADR 0103). Each
/// enterprise's productivity and fixed factor take its country's pair, and the value of
/// non-employment the growth of labour's marginal product under them, as the run grows its floor
/// (ADR 0925).
pub fn at_drift(inp: &Inputs, drift: &[[f64; 2]]) -> Inputs {
    let mut out = inp.clone();
    for e in 0..out.ent_a.len() {
        let [a, l0] = drift[inp.province_country[inp.ent_province[e]]];
        out.ent_a[e] *= a;
        out.ent_l0[e] *= l0;
    }
    for (p, v) in out.nonemployment.iter_mut().enumerate() {
        let c = inp.province_country[p];
        *v *= marginal_product_growth(drift[c], inp.s_l[c], inp.sigma_fl);
    }
    out
}

/// The growth of labour's marginal product at base employment under the multipliers [alpha phi,
/// phi] of A and L0: alpha ((1 - s_L) phi^rho + s_L)^((1 - rho) / rho), alpha phi^(1 - s_L) at
/// sigma_FL = 1. Mirrors `ceteris_econ::production::marginal_product_growth`.
pub fn marginal_product_growth([a, phi]: [f64; 2], s_l: f64, sigma_fl: f64) -> f64 {
    let rho = (sigma_fl - 1.0) / sigma_fl;
    if phi == 1.0 {
        a
    } else if rho.abs() < RHO_CD {
        a / phi * phi.powf(1.0 - s_l)
    } else {
        a / phi * ((1.0 - s_l) * phi.powf(rho) + s_l).powf((1.0 - rho) / rho)
    }
}

/// The equilibria at `months`, ascending, each solved from the previous root.
pub fn solve(inp: &Inputs, months: &[u32]) -> Result<Vec<Equilibrium>, SolveError> {
    let mut out: Vec<Equilibrium> = Vec::with_capacity(months.len());
    for &t in months {
        let at = at_month(inp, t);
        let m = Model::new(&at).map_err(SolveError::NotSteady)?;
        let x0 = out.last().map(|e| e.x.as_slice());
        out.push(solve::equilibrium(&m, x0, TOL, None)?);
    }
    Ok(out)
}
