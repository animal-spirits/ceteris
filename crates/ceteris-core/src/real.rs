//! Numbers the smooth kernels are generic over (ADR 0096, P9 Branch A): `f64` for release runs
//! and [`Dual`] for forward-mode derivatives in calibration builds. The `f64` methods are the
//! same `libm` calls the kernels made before, so the `f64` instantiation is bit for bit the
//! non-generic code.

use core::iter::Sum;
use core::ops::{Add, AddAssign, Div, Mul, Neg, Sub};

pub trait Real:
    Copy
    + core::fmt::Debug
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + Neg<Output = Self>
    + AddAssign
    + Sum
{
    /// A constant: no tangent.
    fn cst(x: f64) -> Self;
    fn value(self) -> f64;
    fn exp(self) -> Self;
    fn ln(self) -> Self;
    fn sqrt(self) -> Self;
    fn pow(self, e: Self) -> Self;
    /// `f64::max` on the values; the derivative is the chosen side's, held at its primal outcome.
    fn max(self, other: Self) -> Self;
    /// `f64::min` on the values, the chosen side's derivative, as for `max`.
    fn min(self, other: Self) -> Self;

    /// `f64::clamp` on the value; a binding bound is a constant (zero tangents), held at its
    /// primal outcome like `max`. NaN passes through.
    fn clamp(self, lo: f64, hi: f64) -> Self {
        let v = self.value();
        if v < lo {
            Self::cst(lo)
        } else if v > hi {
            Self::cst(hi)
        } else {
            self
        }
    }

    fn is_finite(self) -> bool {
        self.value().is_finite()
    }
}

impl Real for f64 {
    fn cst(x: f64) -> Self {
        x
    }
    fn value(self) -> f64 {
        self
    }
    fn exp(self) -> Self {
        libm::exp(self)
    }
    fn ln(self) -> Self {
        libm::log(self)
    }
    fn sqrt(self) -> Self {
        libm::sqrt(self)
    }
    fn pow(self, e: Self) -> Self {
        libm::pow(self, e)
    }
    fn max(self, other: Self) -> Self {
        f64::max(self, other)
    }
    fn min(self, other: Self) -> Self {
        f64::min(self, other)
    }
    fn clamp(self, lo: f64, hi: f64) -> Self {
        f64::clamp(self, lo, hi)
    }
}

/// A value and its derivatives with respect to `N` seeded inputs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dual<const N: usize> {
    pub v: f64,
    pub d: [f64; N],
}

impl<const N: usize> Dual<N> {
    /// The `i`th of the `N` inputs at value `v`.
    pub fn var(v: f64, i: usize) -> Self {
        let mut d = [0.0; N];
        d[i] = 1.0;
        Self { v, d }
    }

    /// `f(v)` with derivative `df` by the chain rule.
    fn chain(self, v: f64, df: f64) -> Self {
        Self {
            v,
            d: self.d.map(|x| df * x),
        }
    }
}

impl<const N: usize> Add for Dual<N> {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        let mut d = self.d;
        for (x, y) in d.iter_mut().zip(o.d) {
            *x += y;
        }
        Self { v: self.v + o.v, d }
    }
}

impl<const N: usize> AddAssign for Dual<N> {
    fn add_assign(&mut self, o: Self) {
        *self = *self + o;
    }
}

impl<const N: usize> Sub for Dual<N> {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        let mut d = self.d;
        for (x, y) in d.iter_mut().zip(o.d) {
            *x -= y;
        }
        Self { v: self.v - o.v, d }
    }
}

impl<const N: usize> Mul for Dual<N> {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        let mut d = [0.0; N];
        for ((x, a), b) in d.iter_mut().zip(self.d).zip(o.d) {
            *x = a * o.v + self.v * b;
        }
        Self { v: self.v * o.v, d }
    }
}

impl<const N: usize> Div for Dual<N> {
    type Output = Self;
    fn div(self, o: Self) -> Self {
        let v = self.v / o.v;
        let mut d = [0.0; N];
        for ((x, a), b) in d.iter_mut().zip(self.d).zip(o.d) {
            *x = (a - v * b) / o.v;
        }
        Self { v, d }
    }
}

impl<const N: usize> Neg for Dual<N> {
    type Output = Self;
    fn neg(self) -> Self {
        Self {
            v: -self.v,
            d: self.d.map(|x| -x),
        }
    }
}

impl<const N: usize> Sum for Dual<N> {
    fn sum<I: Iterator<Item = Self>>(it: I) -> Self {
        it.fold(Self::cst(0.0), |a, b| a + b)
    }
}

impl<const N: usize> Real for Dual<N> {
    fn cst(v: f64) -> Self {
        Self { v, d: [0.0; N] }
    }
    fn value(self) -> f64 {
        self.v
    }
    fn exp(self) -> Self {
        let v = libm::exp(self.v);
        self.chain(v, v)
    }
    fn ln(self) -> Self {
        self.chain(libm::log(self.v), 1.0 / self.v)
    }
    fn sqrt(self) -> Self {
        let v = libm::sqrt(self.v);
        self.chain(v, 0.5 / v)
    }
    fn pow(self, e: Self) -> Self {
        let v = libm::pow(self.v, e.v);
        let mut out = self.chain(v, e.v * libm::pow(self.v, e.v - 1.0));
        // the exponent's own tangents, skipped where it has none so that a zero base stays finite
        if e.d.iter().any(|&x| x != 0.0) {
            let k = v * libm::log(self.v);
            for (x, y) in out.d.iter_mut().zip(e.d) {
                *x += k * y;
            }
        }
        out
    }
    fn max(self, other: Self) -> Self {
        if other.v > self.v { other } else { self }
    }
    fn min(self, other: Self) -> Self {
        if other.v < self.v { other } else { self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Central difference of `f` at `x`.
    fn central(f: impl Fn(f64) -> f64, x: f64) -> f64 {
        let h = 1e-6 * x.abs().max(1.0);
        (f(x + h) - f(x - h)) / (2.0 * h)
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-7 * a.abs().max(b.abs()).max(1.0)
    }

    fn h<T: Real>(x: T, y: T) -> T {
        (x * y).exp() / (x - y.ln()).pow(y) + x.sqrt() * -y
    }

    #[test]
    fn dual_derivatives_match_central_differences() {
        let (x, y) = (0.7, 1.3);
        let r = h(Dual::<2>::var(x, 0), Dual::var(y, 1));
        assert_eq!(r.v.to_bits(), h(x, y).to_bits());
        assert!(close(r.d[0], central(|x| h(x, y), x)), "{r:?}");
        assert!(close(r.d[1], central(|y| h(x, y), y)), "{r:?}");
    }

    #[test]
    fn a_binding_clamp_has_no_tangent() {
        let x = |v| Dual::<1>::var(v, 0).clamp(-1.0, 1.0);
        assert_eq!((x(0.5).v, x(0.5).d[0]), (0.5, 1.0));
        assert_eq!((x(3.0).v, x(3.0).d[0]), (1.0, 0.0));
        assert_eq!((x(-3.0).v, x(-3.0).d[0]), (-1.0, 0.0));
    }

    #[test]
    fn a_constant_exponent_keeps_a_zero_base_finite() {
        let r = Dual::<1>::var(0.0, 0).pow(Dual::cst(2.0));
        assert_eq!((r.v, r.d[0]), (0.0, 0.0));
    }
}
