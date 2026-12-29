//! Numbers the smooth kernels are generic over (ADR 0096, P9 Branch A): `f64` for release runs
//! and [`Dual`] for forward-mode derivatives in calibration builds. The `f64` methods are the
//! same `libm` calls the kernels made before, so the `f64` instantiation is bit for bit the
//! non-generic code.

use core::iter::Sum;
use core::ops::{Add, AddAssign, Div, Mul, Neg, Sub};
use std::borrow::Cow;

use crate::ledger::AccountId;

pub trait Real:
    Copy
    + PartialEq
    + Default
    + core::fmt::Debug
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + Mul<f64, Output = Self>
    + Div<f64, Output = Self>
    + Neg<Output = Self>
    + AddAssign
    + Sum
{
    /// Whether the type carries tangents: false for `f64`, whose generic code can skip the
    /// work that only tangents need.
    const TANGENTS: bool;

    /// A constant: no tangent.
    fn cst(x: f64) -> Self;
    /// Input `slot` of a gradient run at value `x` (tangent 1 in that slot). Panics if the type
    /// has no such slot; `f64` has none to fill and returns `x`.
    fn seed(x: f64, slot: usize) -> Self;
    fn value(self) -> f64;
    fn exp(self) -> Self;
    fn ln(self) -> Self;
    fn sqrt(self) -> Self;
    fn pow(self, e: Self) -> Self;
    /// `self 2^n` by `libm::scalbn`, exact unless it leaves the normal range.
    fn scalbn(self, n: i32) -> Self;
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

    /// smin(self, other) = -tau ln(e^(-self / tau) + e^(-other / tau)) (ADR 0530), evaluated
    /// from the smaller side so the exponent is never positive; below the minimum by at most
    /// tau ln 2.
    fn soft_min(self, other: Self, tau: f64) -> Self {
        let (lo, hi) = if self.value() <= other.value() {
            (self, other)
        } else {
            (other, self)
        };
        lo - (Self::cst(1.0) + ((lo - hi) / tau).exp()).ln() * tau
    }

    /// The clip to `[-c, c]` of a step: `clamp(-c, c)` in release builds; in calibration
    /// builds with `smooth = Some(tau)` the soft clamp smax(-c, smin(c, x)) at temperature
    /// `tau`, smax(a, b) = -smin(-a, -b) (ADR 0533).
    fn clip(self, c: f64, smooth: Option<f64>) -> Self {
        let c = Self::cst(c);
        match smooth {
            None => self.clamp(-c.value(), c.value()),
            Some(tau) => -c.soft_min(-self.soft_min(c, tau), tau),
        }
    }

    fn is_finite(self) -> bool {
        self.value().is_finite()
    }

    /// [`crate::reduce::fixed_sum`] of the values, bit for bit; the tangents add in order.
    fn fixed_sum(xs: &[Self]) -> Self;

    /// `v` as constants: borrowed for `f64`, so release code copies nothing.
    fn csts(v: &[f64]) -> Cow<'_, [Self]> {
        Cow::Owned(v.iter().map(|&x| Self::cst(x)).collect())
    }

    /// The values of `xs`: borrowed for `f64`, so release code copies nothing.
    fn values(xs: &[Self]) -> Cow<'_, [f64]> {
        Cow::Owned(xs.iter().map(|x| x.value()).collect())
    }

    /// Value `v` with the tangents of `self`: a quantity whose value the release code computes
    /// another way (a ledger difference, a rounded-down share) keeps those bits and the tangents
    /// of its formula.
    fn with_value(self, v: f64) -> Self;

    /// The tangents of `self` with value 0.
    fn tangent(self) -> Self {
        self.with_value(0.0)
    }
}

impl Real for f64 {
    const TANGENTS: bool = false;

    fn cst(x: f64) -> Self {
        x
    }
    fn seed(x: f64, _: usize) -> Self {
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
    fn scalbn(self, n: i32) -> Self {
        libm::scalbn(self, n)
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
    fn fixed_sum(xs: &[Self]) -> Self {
        crate::reduce::fixed_sum(xs)
    }
    fn csts(v: &[f64]) -> Cow<'_, [Self]> {
        Cow::Borrowed(v)
    }
    fn values(xs: &[Self]) -> Cow<'_, [f64]> {
        Cow::Borrowed(xs)
    }
    fn with_value(self, v: f64) -> Self {
        v
    }
}

/// A value and its derivatives with respect to `N` seeded inputs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dual<const N: usize> {
    pub v: f64,
    pub d: [f64; N],
}

impl<const N: usize> Default for Dual<N> {
    fn default() -> Self {
        Self::cst(0.0)
    }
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

/// By a constant: the tangents scale with it, and an infinite value gives no NaN tangent.
impl<const N: usize> Mul<f64> for Dual<N> {
    type Output = Self;
    fn mul(self, c: f64) -> Self {
        Self {
            v: self.v * c,
            d: self.d.map(|x| x * c),
        }
    }
}

impl<const N: usize> Div<f64> for Dual<N> {
    type Output = Self;
    fn div(self, c: f64) -> Self {
        Self {
            v: self.v / c,
            d: self.d.map(|x| x / c),
        }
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
    const TANGENTS: bool = true;

    fn cst(v: f64) -> Self {
        Self { v, d: [0.0; N] }
    }
    fn seed(v: f64, slot: usize) -> Self {
        assert!(slot < N, "tangent slot {slot} of a Dual<{N}>");
        Self::var(v, slot)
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
    fn scalbn(self, n: i32) -> Self {
        Self {
            v: libm::scalbn(self.v, n),
            d: self.d.map(|x| libm::scalbn(x, n)),
        }
    }
    fn max(self, other: Self) -> Self {
        if other.v > self.v { other } else { self }
    }
    fn min(self, other: Self) -> Self {
        if other.v < self.v { other } else { self }
    }
    fn fixed_sum(xs: &[Self]) -> Self {
        let values: Vec<f64> = xs.iter().map(|x| x.v).collect();
        let mut d = [0.0; N];
        for x in xs {
            for (t, &u) in d.iter_mut().zip(&x.d) {
                *t += u;
            }
        }
        Self {
            v: crate::reduce::fixed_sum(&values),
            d,
        }
    }
    fn with_value(self, v: f64) -> Self {
        Self { v, d: self.d }
    }
}

/// The parameters a gradient run differentiates by (ADR 0474), by their edit-path names:
/// parameter `names[j]` has tangent slot `j`. Empty in release runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seeds {
    names: Vec<String>,
}

impl Seeds {
    /// Panics on a repeated name.
    pub fn new(names: Vec<String>) -> Self {
        for (i, n) in names.iter().enumerate() {
            assert!(!names[..i].contains(n), "parameter {n} seeded twice");
        }
        Self { names }
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// Parameter `name` at value `v`: seeded in its slot if listed, else a constant.
    pub fn param<T: Real>(&self, name: &str, v: f64) -> T {
        match self.names.iter().position(|n| n == name) {
            Some(j) => T::seed(v, j),
            None => T::cst(v),
        }
    }
}

/// Tangents of money balances in a gradient run (ADR 0473): the ledger keeps each balance in
/// minor units with no tangent (ADR 0096); this keeps its tangents, in numeraire units, posted
/// with each flow. Every entry has value exactly 0, so a balance read through it keeps the
/// ledger's value bit for bit. The rounding of a flow to minor units is held (derivative 1).
#[derive(Clone, Debug)]
pub struct BalanceTangents<T> {
    d: Vec<T>,
}

impl<T: Real> BalanceTangents<T> {
    pub fn new(n_accounts: usize) -> Self {
        Self {
            d: vec![T::cst(0.0); n_accounts],
        }
    }

    /// Posts the tangents of a flow of `amount` (numeraire) from `from` to `to`.
    pub fn transfer(&mut self, from: AccountId, to: AccountId, amount: T) {
        let t = amount - T::cst(amount.value());
        let f = &mut self.d[from.0 as usize];
        *f = *f - t;
        self.d[to.0 as usize] += t;
    }

    /// The balance of `a` whose ledger value is `value` (numeraire), with its tangents.
    pub fn balance(&self, a: AccountId, value: f64) -> T {
        T::cst(value) + self.d[a.0 as usize]
    }

    /// [`BalanceTangents::balance`] through an optional shadow: the constant `value` without
    /// one.
    pub fn held(shadow: Option<&Self>, a: AccountId, value: f64) -> T {
        shadow.map_or(T::cst(value), |t| t.balance(a, value))
    }
}

/// Tangents of goods holdings in a gradient run (ADR 0479, beside the money shadow of ADR
/// 0473): the ledger keeps each holding as a value with no tangent; this keeps its tangents per
/// account and good, posted with each shipment, creation and destruction, every entry of value
/// exactly 0, so a holding read through it keeps the ledger's value bit for bit.
#[derive(Clone, Debug)]
pub struct GoodsTangents<T> {
    n_goods: usize,
    d: Vec<T>,
}

impl<T: Real> GoodsTangents<T> {
    /// Zero tangents for every account and good.
    pub fn new(n_accounts: usize, n_goods: usize) -> Self {
        Self {
            n_goods,
            d: vec![T::cst(0.0); n_accounts * n_goods],
        }
    }

    fn at(&mut self, a: AccountId, good: usize) -> &mut T {
        &mut self.d[a.0 as usize * self.n_goods + good]
    }

    /// Posts the tangents of `qty` of `good` shipped from `from` to `to`.
    pub fn ship(&mut self, from: AccountId, to: AccountId, good: usize, qty: T) {
        self.destroy(from, good, qty);
        self.create(to, good, qty);
    }

    /// Posts the tangents of `qty` of `good` created at `a`.
    pub fn create(&mut self, a: AccountId, good: usize, qty: T) {
        *self.at(a, good) += qty - T::cst(qty.value());
    }

    /// Posts the tangents of `qty` of `good` destroyed at `a`.
    pub fn destroy(&mut self, a: AccountId, good: usize, qty: T) {
        let h = self.at(a, good);
        *h = *h - (qty - T::cst(qty.value()));
    }

    /// The holding of `good` at `a` whose ledger value is `value`, with its tangents.
    pub fn goods(&self, a: AccountId, good: usize, value: f64) -> T {
        T::cst(value) + self.d[a.0 as usize * self.n_goods + good]
    }

    /// [`GoodsTangents::goods`] through an optional shadow: the constant `value` without one.
    pub fn held(shadow: Option<&Self>, a: AccountId, good: usize, value: f64) -> T {
        shadow.map_or(T::cst(value), |t| t.goods(a, good, value))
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
    fn soft_clip_is_the_soft_clamp_with_its_derivative_and_the_hard_clip_is_clamp() {
        let (c, tau) = (0.1, 1e-3);
        for x in [-0.5, -0.1, -0.02, 0.0, 0.03, 0.0995, 0.1, 0.4] {
            let s = Dual::<1>::var(x, 0).clip(c, Some(tau));
            assert_eq!(s.v.to_bits(), x.clip(c, Some(tau)).to_bits());
            assert!(
                close(s.d[0], central(|x| x.clip(c, Some(tau)), x)),
                "{x}: {s:?}"
            );
            assert!(
                s.v.abs() <= c
                    && (s.v - x.clamp(-c, c)).abs() <= tau * core::f64::consts::LN_2 + 1e-15
            );
            assert_eq!(x.clip(c, None).to_bits(), x.clamp(-c, c).to_bits());
        }
        // the identity well inside the clip, to within tau e^(-(c - |x|) / tau)
        assert!((0.03f64.clip(c, Some(tau)) - 0.03).abs() < 1e-30);
        assert!((0.1f64.soft_min(0.3, 0.01) - 0.1).abs() <= 1.01e-2 * libm::exp(-20.0));
    }

    #[test]
    fn seeds_fill_their_slots_and_leave_the_rest_constant() {
        let s = Seeds::new(vec!["econ.kappa_w".into(), "trade.kappa2".into()]);
        let k: Dual<2> = s.param("trade.kappa2", 0.02);
        assert_eq!((k.v, k.d), (0.02, [0.0, 1.0]));
        let c: Dual<2> = s.param("econ.eta", 0.3);
        assert_eq!(c.d, [0.0, 0.0]);
        assert_eq!(s.param::<f64>("econ.kappa_w", 0.1), 0.1);
    }

    #[test]
    #[should_panic(expected = "seeded twice")]
    fn a_parameter_is_seeded_once() {
        Seeds::new(vec!["econ.eta".into(), "econ.eta".into()]);
    }

    #[test]
    fn balance_tangents_follow_flows_and_keep_ledger_values() {
        let (a, b) = (AccountId(0), AccountId(1));
        let mut t = BalanceTangents::<Dual<1>>::new(2);
        let wage = Dual::<1>::var(3.0, 0) * Dual::cst(2.5);
        t.transfer(a, b, wage);
        t.transfer(b, a, Dual::cst(1.0));
        assert_eq!(t.balance(b, 7.25).v.to_bits(), 7.25f64.to_bits());
        assert_eq!(
            (t.balance(a, -2.0).d[0], t.balance(b, 7.25).d[0]),
            (-2.5, 2.5)
        );
        let mut r = BalanceTangents::<f64>::new(2);
        r.transfer(a, b, 7.5);
        assert_eq!(r.balance(b, 7.25).to_bits(), 7.25f64.to_bits());
    }

    #[test]
    fn goods_tangents_follow_shipments_and_keep_ledger_values() {
        let (a, b) = (AccountId(0), AccountId(1));
        let mut t = GoodsTangents::<Dual<2>>::new(2, 3);
        let q = Dual::<2>::var(4.0, 0) * Dual::var(0.5, 1);
        t.create(a, 2, q);
        t.ship(a, b, 2, Dual::<2>::var(1.5, 0));
        t.destroy(b, 2, Dual::cst(0.25));
        let (ha, hb) = (t.goods(a, 2, 0.5), t.goods(b, 2, 1.25));
        assert_eq!(
            (ha.v.to_bits(), hb.v.to_bits()),
            (0.5f64.to_bits(), 1.25f64.to_bits())
        );
        assert_eq!((ha.d, hb.d), ([-0.5, 4.0], [1.0, 0.0]));
        assert_eq!(t.goods(a, 1, 3.0).d, [0.0, 0.0]);
        let mut r = GoodsTangents::<f64>::new(2, 3);
        r.ship(a, b, 0, 2.0);
        assert_eq!(r.goods(b, 0, 2.0).to_bits(), 2.0f64.to_bits());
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

    #[test]
    fn a_dual_fixed_sum_keeps_the_f64_bits_and_adds_the_tangents() {
        let xs: Vec<Dual<2>> = (0u32..5000)
            .map(|i| {
                Dual::var(
                    0.1 * f64::from(i % 97) + 1e-9 * f64::from(i),
                    i as usize % 2,
                )
            })
            .collect();
        let values: Vec<f64> = xs.iter().map(|x| x.v).collect();
        let s = Dual::fixed_sum(&xs);
        assert_eq!(s.v.to_bits(), crate::reduce::fixed_sum(&values).to_bits());
        assert_eq!(s.d, [2500.0, 2500.0]);
        assert_eq!(
            <f64 as Real>::fixed_sum(&values),
            crate::reduce::fixed_sum(&values)
        );
    }
}
