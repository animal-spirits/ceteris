//! Normalized CES value added and the closed-form profit-maximizing labour target, generic over
//! [`Real`] (ADR 0096): the `f64` instantiation is the release code bit for bit. The corner tests
//! are held at their primal outcomes; the Cobb-Douglas branch keeps the rho tangent of the CES
//! form ([`cd_limit`]).

use ceteris_core::real::Real;

/// Cobb-Douglas threshold on |rho|.
const RHO_CD: f64 = 1e-9;

fn one<T: Real>() -> T {
    T::cst(1.0)
}

/// The Cobb-Douglas value `out` with the rho tangent of the CES form at rho = 0, where
/// `k = d ln(out) / d rho` there: `out (1 + rho k - value)`, whose value is `out` bit for bit
/// (the bracket's value is exactly 1), so the switch does not drop the sigma tangent. A
/// non-finite `rho k` (a zero input) is left out.
fn cd_limit<T: Real>(out: T, rho: T, k: T) -> T {
    let t = rho * k;
    if !t.value().is_finite() {
        return out;
    }
    out * (one::<T>() + (t - T::cst(t.value())))
}

/// P08 mapping: rho = (sigma_FL - 1) / sigma_FL.
pub fn rho<T: Real>(sigma: T) -> T {
    (sigma - one()) / sigma
}

/// VA = A VA0 [(1 - s_L) + s_L (L/L0)^rho]^(1/rho); Cobb-Douglas A VA0 (L/L0)^s_L as rho -> 0.
pub fn value_added<T: Real>(a: T, va0: T, l0: T, s_l: T, rho: T, l: T) -> T {
    let x = l / l0;
    if rho.value().abs() < RHO_CD {
        let ln_x = x.ln();
        let k = s_l * (one::<T>() - s_l) * ln_x * ln_x * T::cst(0.5);
        return cd_limit(a * va0 * x.pow(s_l), rho, k);
    }
    if x.value() == 0.0 {
        // VA(0): (L/L0)^rho is infinite (rho < 0) or 0 (rho > 0), and its tangents 0 times an
        // infinite derivative; the values are the release build's
        return if rho.value() < 0.0 {
            T::cst(0.0)
        } else {
            a * va0 * (one::<T>() - s_l).pow(one::<T>() / rho)
        };
    }
    a * va0 * ((one::<T>() - s_l) + s_l * x.pow(rho)).pow(one::<T>() / rho)
}

/// dVA/dL of [`value_added`] at employment `l` > 0.
pub fn marginal_value_added<T: Real>(a: T, va0: T, l0: T, s_l: T, rho: T, l: T) -> T {
    let x = l / l0;
    if rho.value().abs() < RHO_CD {
        let ln_x = x.ln();
        let k = s_l * (one::<T>() - s_l) * ln_x * ln_x * T::cst(0.5) + (one::<T>() - s_l) * ln_x;
        return cd_limit(a * va0 * s_l * x.pow(s_l - one()) / l0, rho, k);
    }
    let bracket = (one::<T>() - s_l) + s_l * x.pow(rho);
    a * va0 * bracket.pow(one::<T>() / rho - one()) * s_l * x.pow(rho - one()) / l0
}

/// The growth of labour's marginal product at base employment under drift multipliers
/// `[alpha phi, phi]` of A and L0 (ADR 0103), over a labour share `s_l`:
/// alpha ((1 - s_L) phi^rho + s_L)^((1 - rho) / rho). For rho < 0 it stays below
/// alpha s_L^((1 - rho) / rho) however large phi, the most capital can add to it.
pub fn marginal_product_growth<T: Real>([a, phi]: [f64; 2], s_l: f64, rho: T) -> T {
    let c = T::cst;
    if phi == 1.0 {
        return c(a);
    }
    marginal_value_added(c(a), c(1.0), c(phi), c(s_l), rho, c(1.0)) / c(s_l)
}

/// The inverse of [`value_added`]: the least employment at which VA reaches `va`, infinite where
/// no employment does (rho < 0, `va` at or above the asymptote A VA0 (1 - s_L)^(1/rho)) and 0
/// where none is needed (rho > 0, `va` at or below VA(0) = A VA0 (1 - s_L)^(1/rho)).
pub fn labour_for_value_added<T: Real>(va: T, a: T, va0: T, l0: T, s_l: T, rho: T) -> T {
    let z = va / (a * va0);
    if rho.value().abs() < RHO_CD {
        let ln_z = z.ln();
        let k = -(ln_z * ln_z * (one::<T>() - s_l) / (T::cst(2.0) * s_l * s_l));
        return cd_limit(l0 * z.pow(one::<T>() / s_l), rho, k);
    }
    if z.value() == 0.0 {
        // no value added needs no labour; z^rho would be infinite or 0 with its tangents 0
        // times an infinite derivative
        return T::cst(0.0);
    }
    let bracket = (z.pow(rho) - (one::<T>() - s_l)) / s_l;
    if bracket.value() <= 0.0 {
        return T::cst(if rho.value() < 0.0 {
            f64::INFINITY
        } else {
            0.0
        });
    }
    l0 * bracket.pow(one::<T>() / rho)
}

/// Profit-maximizing employment of one enterprise at value-added price `p_va` and wage `w`
/// (closed form of p_VA dVA/dL = w), [`labour_target_uncapped`] capped at `l_supply`: one
/// enterprise cannot hire more than the province has.
#[allow(clippy::too_many_arguments)]
pub fn labour_target<T: Real>(
    p_va: T,
    w: T,
    a: T,
    va0: T,
    l0: T,
    s_l: T,
    rho: T,
    l_supply: T,
) -> T {
    labour_target_uncapped(p_va, w, a, va0, l0, s_l, rho).min(l_supply)
}

/// The closed form of [`labour_target`] without the cap. Corners: 0 if `p_va <= 0`; infinite
/// if `w <= 0`; when the bracket of the closed form is not positive, 0 for rho < 0 and infinite
/// for rho > 0 (no finite profit maximum).
pub fn labour_target_uncapped<T: Real>(p_va: T, w: T, a: T, va0: T, l0: T, s_l: T, rho: T) -> T {
    if p_va.value() <= 0.0 {
        return T::cst(0.0);
    }
    if w.value() <= 0.0 {
        return T::cst(f64::INFINITY);
    }
    let q = w * l0 / (p_va * a * va0 * s_l);
    if rho.value().abs() < RHO_CD {
        let (m, c) = (q.ln(), one::<T>() - s_l);
        let k = -((m + m * m * T::cst(0.5)) / c - m * m / (T::cst(2.0) * c * c));
        return cd_limit(l0 * q.pow(one::<T>() / (s_l - one())), rho, k);
    }
    let bracket = (q.pow(rho / (one::<T>() - rho)) - s_l) / (one::<T>() - s_l);
    if bracket.value() <= 0.0 {
        return T::cst(if rho.value() < 0.0 {
            0.0
        } else {
            f64::INFINITY
        });
    }
    l0 * bracket.pow(-one::<T>() / rho)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceteris_core::real::Dual;

    /// Labour's marginal product grows by TFP alone where the fixed factor stands still, rises
    /// with it less than in proportion, and stays bounded where labour has no substitute.
    #[test]
    fn capital_deepening_raises_the_marginal_product_to_a_bound() {
        let (s_l, r) = (0.5, rho(0.8));
        let m = |alpha: f64, phi: f64| marginal_product_growth([alpha * phi, phi], s_l, r);
        assert_eq!(m(1.0, 1.0), 1.0);
        assert_eq!(m(1.3, 1.0), 1.3);
        assert!(1.0 < m(1.0, 4.0) && m(1.0, 4.0) < 4.0);
        assert!(0.25 < m(1.0, 0.25) && m(1.0, 0.25) < 1.0);
        let bound = libm::pow(s_l, (1.0 - r) / r);
        assert!(m(1.0, 1e6) < bound && bound < 1.1 * m(1.0, 1e12));
        // Cobb-Douglas: phi^(1 - s_L)
        let cd = marginal_product_growth([4.0, 4.0], s_l, rho(1.0));
        assert!((cd - 2.0).abs() < 1e-12, "{cd}");
    }

    /// Checks every tangent of `f` at `x` against a central difference, relative 1e-6, and the
    /// value against the `f64` function bit for bit.
    fn check_gradient<const N: usize>(
        f: impl Fn([Dual<N>; N]) -> Dual<N>,
        g: impl Fn([f64; N]) -> f64,
        x: [f64; N],
    ) {
        let d = f(core::array::from_fn(|i| Dual::var(x[i], i)));
        assert_eq!(d.v.to_bits(), g(x).to_bits());
        for i in 0..N {
            // Richardson-extrapolated central difference at h = 1e-3: near rho = 0 the CES form
            // amplifies rounding by about 1 / rho (`pow(bracket, 1 / rho)`), which a plain step of
            // 1e-6 turns into an error near 1e-4.
            let h = 1e-3 * x[i].abs().max(1.0);
            let at = |v: f64| {
                let mut y = x;
                y[i] = v;
                g(y)
            };
            let c = |h: f64| (at(x[i] + h) - at(x[i] - h)) / (2.0 * h);
            let fd = (4.0 * c(0.5 * h) - c(h)) / 3.0;
            assert!(
                (d.d[i] - fd).abs() <= 1e-6 * d.d[i].abs().max(fd.abs()).max(1.0),
                "{x:?} input {i}: {} vs {fd}",
                d.d[i]
            );
        }
    }

    fn target<T: Real>(y: [T; 7]) -> T {
        labour_target_uncapped(y[0], y[1], y[2], y[3], y[4], y[5], rho(y[6]))
    }

    fn va<T: Real>(y: [T; 7]) -> T {
        value_added(y[2], y[3], y[4], y[5], rho(y[6]), y[0] * y[4])
    }

    fn mva<T: Real>(y: [T; 7]) -> T {
        marginal_value_added(y[2], y[3], y[4], y[5], rho(y[6]), y[0] * y[4])
    }

    fn inv<T: Real>(y: [T; 7]) -> T {
        labour_for_value_added(y[1] * y[3], y[2], y[3], y[4], y[5], rho(y[6]))
    }

    #[test]
    fn dual_gradients_of_production_match_central_differences() {
        // p_va, w, a, va0, l0, s_l, sigma (CES on both sides of 1, then Cobb-Douglas)
        for x in [
            [1.7, 0.9, 1.3, 100.0, 50.0, 0.6, 0.7],
            [1.1, 1.2, 0.9, 80.0, 40.0, 0.5, 1.4],
            [1.4, 1.0, 1.0, 60.0, 30.0, 0.55, 1.0],
        ] {
            check_gradient(target::<Dual<7>>, target::<f64>, x);
            check_gradient(va::<Dual<7>>, va::<f64>, x);
            check_gradient(mva::<Dual<7>>, mva::<f64>, x);
            check_gradient(inv::<Dual<7>>, inv::<f64>, x);
        }
    }

    const A: f64 = 1.3;
    const VA0: f64 = 100.0;
    const L0: f64 = 50.0;
    const S_L: f64 = 0.6;

    fn profit(p_va: f64, w: f64, rho: f64, l: f64) -> f64 {
        p_va * value_added(A, VA0, L0, S_L, rho, l) - w * l
    }

    fn golden_max(f: impl Fn(f64) -> f64, mut lo: f64, mut hi: f64) -> f64 {
        let g = (5f64.sqrt() - 1.0) / 2.0;
        let (mut x1, mut x2) = (hi - g * (hi - lo), lo + g * (hi - lo));
        let (mut f1, mut f2) = (f(x1), f(x2));
        for _ in 0..200 {
            if f1 < f2 {
                lo = x1;
                x1 = x2;
                f1 = f2;
                x2 = lo + g * (hi - lo);
                f2 = f(x2);
            } else {
                hi = x2;
                x2 = x1;
                f2 = f1;
                x1 = hi - g * (hi - lo);
                f1 = f(x1);
            }
        }
        0.5 * (lo + hi)
    }

    #[test]
    fn value_added_at_base_is_a_va0() {
        for sigma in [0.5, 0.8, 1.0, 1.2] {
            let r = rho(sigma);
            let va = value_added(A, VA0, L0, S_L, r, L0);
            assert!((va - A * VA0).abs() < 1e-10, "sigma {sigma}: {va}");
        }
    }

    #[test]
    fn labour_for_value_added_inverts_value_added() {
        for sigma in [0.5, 0.8, 1.0, 1.2] {
            let r = rho(sigma);
            for l in [0.0, 1e-3, 7.0, L0, 3.0 * L0, 1e4] {
                let va = value_added(A, VA0, L0, S_L, r, l);
                let back = labour_for_value_added(va, A, VA0, L0, S_L, r);
                assert!(
                    (back - l).abs() <= 1e-9 * l.max(1.0),
                    "sigma {sigma}: L {l}, VA {va}, back {back}"
                );
            }
        }
        // rho < 0: VA beyond its asymptote needs infinite labour
        let ceiling = A * VA0 * libm::pow(1.0 - S_L, 1.0 / rho(0.8));
        assert_eq!(
            labour_for_value_added(ceiling * 1.01, A, VA0, L0, S_L, rho(0.8)),
            f64::INFINITY
        );
        // rho > 0: VA up to VA(0) needs no labour
        let floor = value_added(A, VA0, L0, S_L, rho(1.2), 0.0);
        assert_eq!(
            labour_for_value_added(floor * 0.5, A, VA0, L0, S_L, rho(1.2)),
            0.0
        );
        assert_eq!(
            labour_for_value_added(f64::INFINITY, A, VA0, L0, S_L, 0.0),
            f64::INFINITY
        );
    }

    /// The marginal product is the numerical derivative, and the profit-maximizing target at
    /// the wage p_VA dVA/dL(L) is L.
    #[test]
    fn marginal_value_added_is_the_wage_that_targets_l() {
        for sigma in [0.5, 0.8, 1.0, 1.2] {
            let r = rho(sigma);
            for l in [3.0, L0, 4.0 * L0] {
                let h = 1e-5 * l;
                let numeric = (value_added(A, VA0, L0, S_L, r, l + h)
                    - value_added(A, VA0, L0, S_L, r, l - h))
                    / (2.0 * h);
                let mpl = marginal_value_added(A, VA0, L0, S_L, r, l);
                assert!(((mpl - numeric) / mpl).abs() < 1e-8, "sigma {sigma} L {l}");
                let back = labour_target_uncapped(1.7, 1.7 * mpl, A, VA0, L0, S_L, r);
                assert!(
                    ((back - l) / l).abs() < 1e-10,
                    "sigma {sigma} L {l}: {back}"
                );
            }
        }
    }

    /// At zero labour or zero value added the CES keeps the release values, and a seeded
    /// elasticity's tangent is 0 rather than 0 times an infinite derivative.
    #[test]
    fn zero_labour_has_finite_tangents_in_the_elasticity() {
        let (a, va0, l0, s_l) = (1.1, 2.0, 3.0, 0.6);
        for sigma in [0.5, 0.8, 1.2] {
            let r = rho(Dual::<1>::var(sigma, 0));
            let c = Dual::cst;
            let va = value_added(c(a), c(va0), c(l0), c(s_l), r, c(0.0));
            assert_eq!(
                va.v.to_bits(),
                value_added(a, va0, l0, s_l, rho(sigma), 0.0).to_bits()
            );
            let h = 1e-6;
            let at = |s: f64| value_added(a, va0, l0, s_l, rho(s), 0.0);
            let fd = (at(sigma + h) - at(sigma - h)) / (2.0 * h);
            assert!(
                (va.d[0] - fd).abs() <= 1e-6 * fd.abs().max(1.0),
                "{sigma}: {va:?} {fd}"
            );
            let l = labour_for_value_added(c(0.0), c(a), c(va0), c(l0), c(s_l), r);
            assert_eq!((l.v, l.d), (0.0, [0.0]));
            assert_eq!(
                labour_for_value_added(0.0, a, va0, l0, s_l, rho(sigma)),
                0.0
            );
        }
    }

    #[test]
    fn rho_matches_spec() {
        assert!((rho(0.8) - (-0.25)).abs() < 1e-15);
        assert_eq!(rho(1.0), 0.0);
    }

    #[test]
    fn labour_target_maximizes_profit() {
        let (p_va, w) = (1.7, 2.1);
        for sigma in [0.5, 0.8, 1.0, 1.2] {
            let r = rho(sigma);
            let l = labour_target(p_va, w, A, VA0, L0, S_L, r, 1e6);
            assert!(
                l > 0.0 && l < 1e6,
                "sigma {sigma}: interior target, got {l}"
            );
            let at = profit(p_va, w, r, l);
            for f in [1.0 - 1e-4, 1.0 + 1e-4] {
                assert!(at > profit(p_va, w, r, l * f), "sigma {sigma} factor {f}");
            }
            let numeric = golden_max(|x| profit(p_va, w, r, x), 1e-3, 1e5);
            assert!(
                ((numeric - l) / l).abs() < 1e-5,
                "sigma {sigma}: closed form {l}, golden section {numeric}"
            );
        }
    }

    #[test]
    fn labour_target_corners() {
        let args = |p_va, w, rho, supply| labour_target(p_va, w, A, VA0, L0, S_L, rho, supply);
        // Nonpositive value-added price.
        assert_eq!(args(0.0, 1.0, rho(0.8), 1e6), 0.0);
        assert_eq!(args(-1.0, 1.0, rho(1.2), 1e6), 0.0);
        // rho < 0, wage above the choke price: zero.
        assert_eq!(args(1.0, 1e6, rho(0.8), 1e6), 0.0);
        // rho > 0, wage near zero: the whole labour supply.
        assert_eq!(args(1.0, 1e-12, rho(1.2), 777.0), 777.0);
        // Interior target is capped at the supply.
        let free = args(1.7, 2.1, rho(0.8), 1e6);
        assert_eq!(args(1.7, 2.1, rho(0.8), free / 2.0), free / 2.0);
        // Cobb-Douglas closed form.
        let q = 2.1 * L0 / (1.7 * A * VA0 * S_L);
        let cd = L0 * libm::pow(q, 1.0 / (S_L - 1.0));
        assert!((args(1.7, 2.1, 0.0, 1e6) - cd).abs() < 1e-9);
        assert_eq!(args(0.0, 1.0, 0.0, 1e6), 0.0);
        // uncapped: the corners above the supply are infinite
        let free = |p_va, w, rho| labour_target_uncapped(p_va, w, A, VA0, L0, S_L, rho);
        assert_eq!(free(1.0, 1e-12, rho(1.2)), f64::INFINITY);
        assert_eq!(free(1.0, 0.0, rho(0.8)), f64::INFINITY);
        assert_eq!(free(-1.0, 0.0, rho(0.8)), 0.0);
        assert_eq!(free(1.7, 2.1, rho(0.8)), args(1.7, 2.1, rho(0.8), 1e6));
    }
}
