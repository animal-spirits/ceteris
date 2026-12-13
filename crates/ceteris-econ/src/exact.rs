//! Exact rescaling of an integer amount by a ratio of two `f64`s: `amount * num / den` as a real
//! number, rounded half to even, with no intermediate `f64` rounding (ADR 0674's conversion of
//! balances, exact at every magnitude).

/// Little-endian base-2^64 limbs: wide enough for `|amount| * mantissa` (below 2^181) shifted by
/// up to 256 bits plus a 54-bit factor.
type Limbs = [u64; 6];

/// `amount * num / den` rounded half to even; `None` when `num` or `den` is not finite and
/// positive, or the result does not fit an `i128`.
pub(crate) fn scale(amount: i128, num: f64, den: f64) -> Option<i128> {
    if !(num.is_finite() && num > 0.0 && den.is_finite() && den > 0.0) {
        return None;
    }
    if num == den || amount == 0 {
        return Some(amount);
    }
    let (mn, en) = parts(num);
    let (md, ed) = parts(den);
    let mut a = from_u128(amount.unsigned_abs());
    mul_small(&mut a, mn);
    let r0 = div_small(&mut a, md);
    let k = en - ed;
    let (q, up) = if k >= 0 {
        let k = k as u32;
        if k > 181 || bits(&a) + k > 128 {
            return None;
        }
        let mut t = from_u128(u128::from(r0));
        shl(&mut t, k);
        let r1 = div_small(&mut t, md);
        shl(&mut a, k);
        add(&mut a, &t);
        (a, half(r1, md))
    } else {
        let s = k.unsigned_abs();
        if s >= 256 {
            return Some(0);
        }
        let mut low = a;
        mask(&mut low, s);
        shr(&mut a, s);
        // 2 (low md + r0) against md 2^s: the fraction against one half.
        mul_small(&mut low, md);
        add(&mut low, &from_u128(u128::from(r0)));
        mul_small(&mut low, 2);
        let mut unit = from_u128(u128::from(md));
        shl(&mut unit, s);
        (a, low.iter().rev().cmp(unit.iter().rev()))
    };
    let mut q = to_u128(&q)?;
    let odd = q & 1 == 1;
    if up == std::cmp::Ordering::Greater || (up == std::cmp::Ordering::Equal && odd) {
        q = q.checked_add(1)?;
    }
    let q = i128::try_from(q).ok()?;
    Some(if amount < 0 { -q } else { q })
}

/// `x = m 2^e` with `m < 2^53`, for finite positive `x`.
fn parts(x: f64) -> (u64, i32) {
    let b = x.to_bits();
    let field = ((b >> 52) & 0x7ff) as i32;
    let frac = b & ((1 << 52) - 1);
    if field == 0 {
        (frac, -1074)
    } else {
        (frac | (1 << 52), field - 1075)
    }
}

/// Twice the remainder `r` of a division by `d` against `d`.
fn half(r: u64, d: u64) -> std::cmp::Ordering {
    (u128::from(r) * 2).cmp(&u128::from(d))
}

fn from_u128(x: u128) -> Limbs {
    let mut l = [0; 6];
    l[0] = x as u64;
    l[1] = (x >> 64) as u64;
    l
}

fn to_u128(l: &Limbs) -> Option<u128> {
    if l[2..].iter().any(|&x| x != 0) {
        return None;
    }
    Some(u128::from(l[0]) | u128::from(l[1]) << 64)
}

fn bits(l: &Limbs) -> u32 {
    l.iter()
        .rposition(|&x| x != 0)
        .map_or(0, |i| 64 * i as u32 + 64 - l[i].leading_zeros())
}

fn mul_small(l: &mut Limbs, m: u64) {
    let mut carry = 0u128;
    for x in l.iter_mut() {
        let p = u128::from(*x) * u128::from(m) + carry;
        *x = p as u64;
        carry = p >> 64;
    }
    debug_assert_eq!(carry, 0, "exact scale: limbs overflow");
}

/// Divides in place by `d` (nonzero) and returns the remainder.
fn div_small(l: &mut Limbs, d: u64) -> u64 {
    let mut rem = 0u128;
    for x in l.iter_mut().rev() {
        let cur = rem << 64 | u128::from(*x);
        *x = (cur / u128::from(d)) as u64;
        rem = cur % u128::from(d);
    }
    rem as u64
}

fn add(l: &mut Limbs, r: &Limbs) {
    let mut carry = 0u128;
    for (x, y) in l.iter_mut().zip(r) {
        let s = u128::from(*x) + u128::from(*y) + carry;
        *x = s as u64;
        carry = s >> 64;
    }
    debug_assert_eq!(carry, 0, "exact scale: limbs overflow");
}

fn shl(l: &mut Limbs, s: u32) {
    let (w, b) = ((s / 64) as usize, s % 64);
    for i in (0..6).rev() {
        let hi = if i >= w { l[i - w] << b } else { 0 };
        let lo = if b > 0 && i > w {
            l[i - w - 1] >> (64 - b)
        } else {
            0
        };
        l[i] = hi | lo;
    }
}

fn shr(l: &mut Limbs, s: u32) {
    let (w, b) = ((s / 64) as usize, s % 64);
    for i in 0..6 {
        let lo = if i + w < 6 { l[i + w] >> b } else { 0 };
        let hi = if b > 0 && i + w + 1 < 6 {
            l[i + w + 1] << (64 - b)
        } else {
            0
        };
        l[i] = lo | hi;
    }
}

/// Keeps the low `s` bits.
fn mask(l: &mut Limbs, s: u32) {
    for (i, x) in l.iter_mut().enumerate() {
        let lo = 64 * i as u32;
        if lo >= s {
            *x = 0;
        } else if s - lo < 64 {
            *x &= (1 << (s - lo)) - 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::scale;

    #[test]
    fn powers_of_two_are_exact_beyond_f64() {
        let big = 9_007_199_254_740_993_i128;
        assert_eq!(scale(big, 2.0, 1.0), Some(2 * big));
        assert_eq!(scale(-big, 4.0, 2.0), Some(-2 * big));
        assert_eq!(scale(2 * big, 1.0, 2.0), Some(big));
        assert_eq!(scale(i128::MAX / 2, 2.0, 1.0), Some(i128::MAX / 2 * 2));
        assert_eq!(scale(i128::MAX, 2.0, 1.0), None);
    }

    #[test]
    fn halves_round_to_even() {
        let at = |a: i128| scale(a, 1.0, 2.0).unwrap();
        assert_eq!(
            [at(5), at(7), at(-5), at(-7), at(1), at(3)],
            [2, 4, -2, -4, 0, 2]
        );
        assert_eq!(scale(1, 1.0, 4.0), Some(0));
        assert_eq!(scale(3, 1.0, 4.0), Some(1));
    }

    #[test]
    fn small_integer_ratios_match_integer_arithmetic() {
        let exact = |p: i128, d: i128| {
            let (q, r) = (p.div_euclid(d), p.rem_euclid(d));
            q + i128::from(2 * r > d || (2 * r == d && q % 2 != 0))
        };
        for a in [
            -1_000_003_i128,
            -17,
            -1,
            1,
            2,
            9,
            1_000_003,
            123_456_789_012_345_678,
        ] {
            for (n, d) in [(3, 7), (7, 3), (10, 4), (1, 3), (5, 5), (13, 1024)] {
                assert_eq!(
                    scale(a, n as f64, d as f64),
                    Some(exact(a * n, d)),
                    "{a} * {n} / {d}"
                );
            }
        }
    }

    #[test]
    fn matches_f64_where_f64_is_exact_enough() {
        for a in [1_i128, 5, 99, 123_456, -7_777_777] {
            for (n, d) in [(0.7, 0.2), (1.3, 0.9), (2.0, 3.0), (1e-3, 1.0)] {
                let f = (a as f64 * (n / d)).round_ties_even() as i128;
                let got = scale(a, n, d).unwrap();
                assert!((got - f).abs() <= 1, "{a} {n} {d}: {got} {f}");
            }
        }
    }

    #[test]
    fn refuses_rates_that_are_not_finite_and_positive() {
        for (n, d) in [
            (0.0, 1.0),
            (1.0, 0.0),
            (-1.0, 1.0),
            (f64::NAN, 1.0),
            (f64::INFINITY, 1.0),
        ] {
            assert_eq!(scale(5, n, d), None);
        }
        assert_eq!(scale(5, f64::MIN_POSITIVE, 1.0), Some(0));
        assert_eq!(scale(5, 1.0, f64::MIN_POSITIVE), None);
    }
}
