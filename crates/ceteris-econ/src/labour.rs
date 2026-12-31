//! Employment adjustment, wage rule and the Walrasian clearing wage.

use ceteris_core::real::Real;

use crate::params::EconParams;

/// Doublings or halvings of the bracketing search, and iterations of the root finder.
const MAX_BRACKET: usize = 200;
const MAX_ITER: usize = 200;
/// Relative tolerance on the wage.
const TOL: f64 = 1e-13;

/// P39, P40 with the natural-rate wedge of ADR 0089: dlnw = pi^e + clip(kappa_w (x + u*),
/// -c_max, c_max), c_max the wage clip P191 (RFC 0371; ADR 0106: expected inflation passes
/// through the clip), scaled by (1 - delta_w) when negative: downward rigidity applies to
/// nominal cuts (ADR 0019). `excess` is x_i = (sum L* - L^s) / L^s, `u_star` the natural rate
/// u*_i, `expected_inflation` pi^e. Returns the new wage.
pub fn wage_step(
    w: f64,
    excess: f64,
    u_star: f64,
    expected_inflation: f64,
    p: &EconParams,
    c_max: f64,
) -> f64 {
    wage_step_at(
        w,
        excess,
        u_star,
        expected_inflation,
        p.kappa_w,
        p.delta_w,
        c_max,
        None,
        0.0,
    )
}

/// [`wage_step`] over [`Real`] (ADR 0096), with `kappa_w` and `delta_w` as inputs so they can
/// carry tangents. Pay and prices are measured less `trend` a month, so only what falls below it is a nominal cut (RFC 0703). The clip is the soft clamp at temperature `smooth` when set (ADR 0533); a
/// binding hard clip and the sign test are held at their primal outcomes.
#[allow(clippy::too_many_arguments)]
pub fn wage_step_at<T: Real>(
    w: T,
    excess: T,
    u_star: T,
    expected_inflation: T,
    kappa_w: T,
    delta_w: T,
    c_max: f64,
    smooth: Option<f64>,
    trend: f64,
) -> T {
    let mut dlnw = expected_inflation + (kappa_w * (excess + u_star)).clip(c_max, smooth);
    if dlnw.value() + trend < 0.0 {
        dlnw = (dlnw + T::cst(trend)) * (T::cst(1.0) - delta_w) - T::cst(trend);
    }
    w * dlnw.exp()
}

/// Wage at which `demand(w) = l_supply`, `demand` being decreasing in w.
///
/// Brackets the root in ln w by doubling or halving from `w_guess`, then runs a Newton
/// iteration with a central-difference derivative, falling back to bisection whenever the
/// step leaves the bracket or is not finite. Stops at relative tolerance 1e-13 on w.
///
/// With no root the search runs out after 200 doublings or halvings and returns the limit
/// reached: the lowest wage if demand is below supply everywhere (for example all value-added
/// prices nonpositive, so the caller sees zero employment), the highest if above everywhere.
pub fn clearing_wage(w_guess: f64, l_supply: f64, demand: impl Fn(f64) -> f64) -> f64 {
    solve(w_guess, l_supply, demand).0
}

/// [`clearing_wage`] over [`Real`] (ADR 0096). The value is the `f64` root, bit for bit; the
/// tangents follow the implicit function theorem there, `dw = -w dF / (dF/d ln w)` with
/// `F = demand(w) - l_supply`, the slope by the solver's central difference. With no root the
/// search's limit is held (zero tangents).
pub fn clearing_wage_at<T: Real>(w_guess: f64, l_supply: T, demand: impl Fn(T) -> T) -> T {
    let (w, root) = solve(w_guess, l_supply.value(), |w| demand(T::cst(w)).value());
    if !root || !T::TANGENTS {
        return T::cst(w);
    }
    let x = libm::log(w);
    let at = |x: f64| demand(T::cst(libm::exp(x))).value();
    let slope =
        (at(x + CLEARING_SLOPE_STEP) - at(x - CLEARING_SLOPE_STEP)) / (2.0 * CLEARING_SLOPE_STEP);
    let f = demand(T::cst(w)) - l_supply;
    // `f - f.value()` has value exactly zero, so the value stays the f64 root
    T::cst(w) + (f - T::cst(f.value())) * T::cst(-w / slope)
}

/// Step in ln w of the clearing-wage solver's central-difference slope (Newton and tangents).
const CLEARING_SLOPE_STEP: f64 = 1e-7;

/// The clearing wage and whether it is a root (not a search limit).
fn solve(w_guess: f64, l_supply: f64, demand: impl Fn(f64) -> f64) -> (f64, bool) {
    let f = |x: f64| demand(libm::exp(x)) - l_supply;
    let mut x = libm::log(w_guess);
    let fx = f(x);
    if fx == 0.0 {
        return (w_guess, true);
    }
    let ln2 = core::f64::consts::LN_2;
    // Invariant: f(lo) > 0 >= f(hi).
    let (mut lo, mut hi);
    if fx > 0.0 {
        lo = x;
        hi = x;
        let mut found = false;
        for _ in 0..MAX_BRACKET {
            lo = hi;
            hi += ln2;
            if f(hi) <= 0.0 {
                found = true;
                break;
            }
        }
        if !found {
            return (libm::exp(hi), false);
        }
    } else {
        hi = x;
        lo = x;
        let mut found = false;
        for _ in 0..MAX_BRACKET {
            hi = lo;
            lo -= ln2;
            if f(lo) > 0.0 {
                found = true;
                break;
            }
        }
        if !found {
            return (libm::exp(lo), false);
        }
    }
    x = 0.5 * (lo + hi);
    let mut fx = f(x);
    for _ in 0..MAX_ITER {
        if fx == 0.0 {
            break;
        }
        if fx > 0.0 {
            lo = x;
        } else {
            hi = x;
        }
        let h = CLEARING_SLOPE_STEP;
        let slope = (f(x + h) - f(x - h)) / (2.0 * h);
        let mut next = x - fx / slope;
        if !next.is_finite() || next <= lo || next >= hi {
            next = 0.5 * (lo + hi);
        }
        let done = libm::fabs(libm::expm1(next - x)) < TOL || (hi - lo) < TOL;
        x = next;
        fx = f(x);
        if done {
            break;
        }
    }
    (libm::exp(x), true)
}

/// L_t = prev + eta (target - prev) per enterprise; if the total exceeds `l_supply`, all are
/// scaled down pro rata. The total is summed in fixed order.
pub fn allocate<T: Real>(targets: &[T], prev: &[T], eta: T, l_supply: T, out: &mut [T]) {
    for ((o, &t), &p) in out.iter_mut().zip(targets).zip(prev) {
        *o = p + eta * (t - p);
    }
    let total = T::fixed_sum(out);
    if total.value() > l_supply.value() {
        let scale = l_supply / total;
        for o in out.iter_mut() {
            *o = *o * scale;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::production::{labour_target, rho};

    #[test]
    fn wage_step_rigidity_halves_cuts() {
        let p = EconParams::default();
        let up = wage_step(2.0, 0.5, 0.0, 0.0, &p, 0.1);
        assert!((up - 2.0 * libm::exp(0.05)).abs() < 1e-15);
        let down = wage_step(2.0, -0.5, 0.0, 0.0, &p, 0.1);
        assert!((down - 2.0 * libm::exp(-0.025)).abs() < 1e-15);
        // Clip applies before rigidity.
        let big_down = wage_step(2.0, -10.0, 0.0, 0.0, &p, 0.1);
        assert!((big_down - 2.0 * libm::exp(-0.05)).abs() < 1e-15);
        let big_up = wage_step(2.0, 10.0, 0.0, 0.0, &p, 0.1);
        assert!((big_up - 2.0 * libm::exp(0.1)).abs() < 1e-15);
        // Frictionless: no rigidity.
        let f = EconParams::frictionless();
        let down = wage_step(2.0, -0.5, 0.0, 0.0, &f, 0.1);
        assert!((down - 2.0 * libm::exp(-0.05)).abs() < 1e-15);
        assert_eq!(wage_step(2.0, 0.0, 0.0, 0.0, &p, 0.1), 2.0);
    }

    #[test]
    fn wage_rigidity_applies_to_nominal_cuts() {
        let p = EconParams::default();
        // a real cut that is a nominal rise: no rigidity, 0.02 - 0.1 * 0.1
        let w = wage_step(2.0, -0.1, 0.0, 0.02, &p, 0.1);
        assert!((w - 2.0 * libm::exp(0.01)).abs() < 1e-15);
        // a nominal cut: halved, (0.02 - 0.1 * 0.5) / 2
        let w = wage_step(2.0, -0.5, 0.0, 0.02, &p, 0.1);
        assert!((w - 2.0 * libm::exp(-0.015)).abs() < 1e-15);
        // expected deflation turns full employment into a nominal cut
        let w = wage_step(2.0, 0.0, 0.0, -0.01, &p, 0.1);
        assert!((w - 2.0 * libm::exp(-0.005)).abs() < 1e-15);
        // against a trend of 0.02, a fall of 0.01 is a rise of 0.01, and one of 0.05 a cut by 0.03, halved
        let of = |x: f64| wage_step_at(2.0, x, 0.0, 0.0, p.kappa_w, p.delta_w, 0.1, None, 0.02);
        assert!((of(-0.1) - 2.0 * libm::exp(-0.01)).abs() < 1e-15);
        assert!((of(-0.5) - 2.0 * libm::exp(-0.035)).abs() < 1e-15);
        // with no excess the wage moves by pi^e; the clip applies to the excess term only
        let w = wage_step(2.0, 0.0, 0.0, 0.03, &p, 0.1);
        assert!((w - 2.0 * libm::exp(0.03)).abs() < 1e-15);
        assert!((wage_step(2.0, 0.5, 0.0, 0.08, &p, 0.1) - 2.0 * libm::exp(0.13)).abs() < 1e-15);
    }

    /// ADR 0106: expected inflation beyond c_max passes through; the clip bounds the excess
    /// term, and the rigidity damps the whole step when it is a nominal cut.
    #[test]
    fn wage_clip_lets_expected_inflation_through() {
        let p = EconParams::default();
        assert_eq!(wage_step(2.0, 0.0, 0.0, 0.2, &p, 0.1), 2.0 * libm::exp(0.2));
        let w = wage_step(2.0, 10.0, 0.0, 0.2, &p, 0.1);
        assert!((w - 2.0 * libm::exp(0.3)).abs() < 1e-15);
        // expected deflation and a glut: (-0.2 - 0.1) halved
        let w = wage_step(2.0, -10.0, 0.0, -0.2, &p, 0.1);
        assert!((w - 2.0 * libm::exp(-0.15)).abs() < 1e-15);
    }

    /// ADR 0106: at pi^e = 0 the step is the old one, w exp(clip(kappa_w (x + u*))), damped when
    /// negative, bit for bit.
    #[test]
    fn zero_expected_inflation_is_the_old_wage_rule() {
        let p = EconParams::default();
        for x in [-10.0, -0.3, -0.0773, -0.01, 0.0, 0.004, 0.2, 10.0] {
            let mut old = (p.kappa_w * (x + 0.0773)).clamp(-0.1, 0.1);
            if old < 0.0 {
                old *= 1.0 - p.delta_w;
            }
            let old = 2.0 * libm::exp(old);
            assert_eq!(
                wage_step(2.0, x, 0.0773, 0.0, &p, 0.1).to_bits(),
                old.to_bits()
            );
        }
    }

    /// ADR 0089: excess demand is read against the natural rate, so at x = -u* the step is
    /// exactly pi^e (a nominal cut, pi^e < 0, still meets the rigidity), and at x = 0 the wage
    /// rises by kappa_w u*.
    #[test]
    fn natural_rate_wedge_steps_by_expected_inflation_at_the_natural_rate() {
        let p = EconParams::default();
        for u in [0.0, 0.06, 0.0773, 0.348] {
            for pi in [0.0, 0.004, 0.03] {
                assert_eq!(wage_step(2.0, -u, u, pi, &p, 0.1), 2.0 * libm::exp(pi));
            }
            let cut = wage_step(2.0, -u, u, -0.01, &p, 0.1);
            assert_eq!(cut, 2.0 * libm::exp(-0.01 * (1.0 - p.delta_w)));
            let full = wage_step(2.0, 0.0, u, 0.0, &p, 0.1);
            assert!((full - 2.0 * libm::exp(p.kappa_w * u)).abs() < 1e-15);
        }
    }

    use ceteris_core::real::Dual;

    /// Central difference of `f` at `x`, step relative to `x`.
    fn central(f: impl Fn(f64) -> f64, x: f64) -> f64 {
        let h = 1e-6 * x.abs().max(1.0);
        (f(x + h) - f(x - h)) / (2.0 * h)
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-6 * a.abs().max(b.abs()).max(1.0)
    }

    /// Inputs w, excess, u*, pi^e, kappa_w, delta_w, with c_max = 0.1: a rise, a damped cut, and
    /// a clip binding on each side.
    const WAGE_POINTS: [[f64; 6]; 4] = [
        [2.0, 0.3, 0.06, 0.01, 0.1, 0.5],
        [2.0, -0.4, 0.06, 0.01, 0.1, 0.5],
        [2.0, 5.0, 0.06, 0.01, 0.1, 0.5],
        [2.0, -5.0, 0.06, -0.02, 0.1, 0.5],
    ];

    fn step_at<T: Real>(x: [T; 6]) -> T {
        wage_step_at(x[0], x[1], x[2], x[3], x[4], x[5], 0.1, None, 0.0)
    }

    #[test]
    fn dual_gradients_of_the_wage_step_match_central_differences() {
        for x in WAGE_POINTS {
            let d = step_at(core::array::from_fn(|i| Dual::<6>::var(x[i], i)));
            assert_eq!(d.v.to_bits(), step_at(x).to_bits());
            for i in 0..6 {
                let fd = central(
                    |v| {
                        let mut y = x;
                        y[i] = v;
                        step_at(y)
                    },
                    x[i],
                );
                assert!(
                    close(d.d[i], fd),
                    "point {x:?} input {i}: {} vs {fd}",
                    d.d[i]
                );
            }
        }
        // a binding clip leaves no tangent on the excess
        assert_eq!(
            step_at(core::array::from_fn(|i| Dual::<6>::var(
                WAGE_POINTS[2][i],
                i
            )))
            .d[1],
            0.0
        );
    }

    /// Demand a w^-s against supply l: the root is (a / l)^(1 / s), so its tangents are known.
    fn power_demand<T: Real>(a: T, s: T) -> impl Fn(T) -> T {
        move |w| a * w.pow(-s)
    }

    #[test]
    fn clearing_wage_tangents_follow_the_implicit_function_theorem() {
        for (a, s, l) in [(90.0, 0.8, 50.0), (3.0, 1.7, 40.0), (200.0, 0.4, 10.0)] {
            let (da, ds, dl) = (Dual::<3>::var(a, 0), Dual::var(s, 1), Dual::var(l, 2));
            let w = clearing_wage_at(1.0, dl, power_demand(da, ds));
            let release = clearing_wage(1.0, l, power_demand(a, s));
            assert_eq!(w.v.to_bits(), release.to_bits());
            let x = [a, s, l];
            let root = |y: [f64; 3]| clearing_wage(1.0, y[2], power_demand(y[0], y[1]));
            let exact = [
                release / (s * a),
                -release * libm::log(a / l) / (s * s),
                -release / (s * l),
            ];
            for i in 0..3 {
                let fd = central(
                    |v| {
                        let mut y = x;
                        y[i] = v;
                        root(y)
                    },
                    x[i],
                );
                assert!(
                    close(w.d[i], exact[i]),
                    "{x:?} input {i}: {} vs {}",
                    w.d[i],
                    exact[i]
                );
                assert!(close(w.d[i], fd), "{x:?} input {i}: {} vs {fd}", w.d[i]);
            }
        }
    }

    #[test]
    fn clearing_wage_without_root_has_no_tangent() {
        let w = clearing_wage_at(1.0, Dual::<1>::var(50.0, 0), |_| Dual::cst(0.0));
        assert_eq!(w.d[0], 0.0);
        assert!(w.v > 0.0 && w.v < 1e-30);
    }

    const ENTERPRISES: [(f64, f64, f64, f64, f64); 4] = [
        // p_va, a, va0, l0, s_l
        (1.7, 1.3, 100.0, 50.0, 0.6),
        (0.9, 1.0, 80.0, 40.0, 0.5),
        (2.4, 0.8, 30.0, 12.0, 0.7),
        (-0.3, 1.0, 60.0, 30.0, 0.5),
    ];

    fn demand(sigma: f64, l_supply: f64) -> impl Fn(f64) -> f64 {
        move |w| {
            ENTERPRISES
                .iter()
                .map(|&(p, a, va0, l0, s)| labour_target(p, w, a, va0, l0, s, rho(sigma), l_supply))
                .sum()
        }
    }

    #[test]
    fn clearing_wage_clears() {
        for sigma in [0.5, 0.8, 1.0, 1.2] {
            let l_supply = 90.0;
            let d = demand(sigma, l_supply);
            for guess in [1e-3, 1.0, 2.0, 1e3] {
                let w = clearing_wage(guess, l_supply, &d);
                assert!(w > 0.0 && w.is_finite());
                assert!(
                    (d(w) - l_supply).abs() < 1e-12 * l_supply.max(1.0),
                    "sigma {sigma} guess {guess}: demand {} supply {l_supply}",
                    d(w)
                );
            }
        }
    }

    #[test]
    fn clearing_wage_without_root_returns_lower_limit() {
        let w = clearing_wage(1.0, 50.0, |_| 0.0);
        assert!(w > 0.0 && w < 1e-30, "got {w}");
    }

    #[test]
    fn allocate_blends_toward_targets() {
        let mut out = [0.0; 3];
        allocate(&[10.0, 20.0, 0.0], &[0.0, 10.0, 10.0], 0.3, 100.0, &mut out);
        assert!((out[0] - 3.0).abs() < 1e-15);
        assert!((out[1] - 13.0).abs() < 1e-15);
        assert!((out[2] - 7.0).abs() < 1e-15);
    }

    #[test]
    fn allocate_scales_pro_rata_when_short() {
        let mut out = [0.0; 3];
        allocate(&[60.0, 30.0, 10.0], &[0.0; 3], 1.0, 50.0, &mut out);
        assert!((out.iter().sum::<f64>() - 50.0).abs() < 1e-12);
        assert!((out[0] / out[1] - 2.0).abs() < 1e-12);
        assert!((out[1] / out[2] - 3.0).abs() < 1e-12);
    }
}
