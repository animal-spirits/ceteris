//! Toy zoo Z11, cobweb (Ezekiel 1938; `reports/toy-models-and-literature-baseline-2026-11-11.md`
//! section 2.2; #474): one origin market run through `Markets::clear` and `Markets::reprice` as
//! built, household orders D = exp(-E x), output Q = exp(eps x) from the price posted the tick
//! before (employment speed 1, the cobweb lag), the merchant stock untargeted (kappa2 0).
//!
//! The rule's step kappa1 (D - Q) / Q is linear near the steady state with the one root
//! 1 - kappa1 J, J = E + eps, the J2 loop gain of ADR 0263 at eta 1: the market converges iff
//! kappa1 J < 2 and oscillates in sign iff kappa1 J > 1. At kappa1 = 1 / E, the step that clears
//! last tick's output in one move, the root is -eps / E: Ezekiel's cobweb theorem, convergence iff
//! the supply slope is below the demand slope.
//!
//! Pass numbers, fixed before the first run: every per-tick ratio x_{t+1} / x_t over the first 20
//! ticks within 1e-6 of the root; a converging case below 1e-9 of the start after 200 ticks; a
//! diverging case above 1e3 times the start after 200 ticks (60 ticks at Ezekiel's 1.25, still in
//! the linear range from a start of 1e-9).
//!
//! First run (recorded): both numbers sat below the resolution of a price near 1, about 2e-16 in
//! x, which the pass numbers overlooked. The ratio missed at tick 13 by 2.4e-6, where x is 5.5e-11;
//! the converging cases ended at 2.2e-16 and 6.7e-16 against 1e-18. The checks are now
//! |x_{t+1} - root x_t| below 1e-6 |x_t| plus 4 ulp of 1, and a converging |x_200| below 4 ulp of
//! 1 (the start shrunk by more than 2e6, the price at its steady state to its resolution). The
//! 1e-6 and the diverging bound are unchanged.

use ceteris_trade::goods::p2::N as N_GOODS;
use ceteris_trade::{Goods, Markets, Rationing, TradeParams};

/// A traded good.
const G: usize = 3;
const X0: f64 = 1e-9;
const COVER: f64 = 2.0;
/// Demand elasticity of every case.
const E: f64 = 2.0;

/// The log price deviation x_t of each tick from x_0 = `X0`, `ticks` + 1 values.
fn path(eps: f64, k1: f64, ticks: usize) -> Vec<f64> {
    let mut coverage = vec![0.0; N_GOODS];
    coverage[G] = COVER;
    let p = TradeParams {
        kappa1: k1,
        kappa2: 0.0,
        coverage,
        ..TradeParams::default()
    };
    let mut m = Markets::new(1, &Goods::p2());
    m.active = (0..N_GOODS).map(|g| g == G).collect();
    m.price[G] = libm::exp(X0);
    m.inventory[G] = COVER;
    let mut fill = vec![[1.0; 2]; N_GOODS];
    let mut xs = vec![X0];
    for _ in 0..ticks {
        let x = libm::log(m.price[G]);
        m.supply[G] = libm::exp(eps * x);
        m.demand_int[G] = 0.0;
        m.demand_hh[G] = libm::exp(-E * x);
        m.clear(Rationing::Proportional, &mut fill);
        m.reprice(&p, &[k1; N_GOODS], &[0.0; N_GOODS], 0.0);
        xs.push(libm::log(m.price[G]));
    }
    xs
}

/// Grades one case against its root 1 - kappa1 J and returns the root.
fn graded(eps: f64, k1: f64, converges: bool) -> f64 {
    let root = 1.0 - k1 * (E + eps);
    let xs = path(eps, k1, 200);
    for (t, w) in xs.windows(2).take(20).enumerate() {
        let miss = (w[1] - root * w[0]).abs();
        assert!(
            miss < 1e-6 * w[0].abs() + 4.0 * f64::EPSILON,
            "eps {eps} kappa1 {k1}: tick {t} ratio {} against root {root}",
            w[1] / w[0]
        );
    }
    let last = xs[200].abs();
    if converges {
        assert!(
            last < 4.0 * f64::EPSILON,
            "eps {eps} kappa1 {k1}: |x_200| {last:e}"
        );
    } else {
        assert!(last > 1e3 * X0, "eps {eps} kappa1 {k1}: |x_200| {last:e}");
    }
    root
}

/// Ezekiel: at the one-move clearing gain 1 / E the cobweb converges with supply slope 0.8 of
/// demand's and explodes at 1.25, alternating in sign each tick.
#[test]
fn cobweb_converges_iff_supply_slope_below_demand_slope() {
    assert!((graded(1.6, 1.0 / E, true) + 0.8).abs() < 1e-12);
    assert!((graded(2.5, 1.0 / E, false) + 1.25).abs() < 1e-12);
}

/// The general one-market loop: converging just inside kappa1 J = 2, diverging just outside, and
/// monotone (no cobweb) below kappa1 J = 1.
#[test]
fn one_market_loop_is_stable_iff_kappa_j_below_2() {
    let (eps, j) = (1.6, E + 1.6);
    assert!(graded(eps, 0.95 * 2.0 / j, true) < -0.89);
    assert!(graded(eps, 1.05 * 2.0 / j, false) < -1.09);
    let monotone = path(eps, 0.5 / j, 20);
    assert!(monotone.iter().all(|&x| x > 0.0));
    assert!(graded(eps, 0.5 / j, true) > 0.0);
}
