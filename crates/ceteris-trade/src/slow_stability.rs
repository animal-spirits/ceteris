//! The stability region of [`crate::stability`] where buyers follow the posted price slowly (S12, RFC 0716).

use crate::stability::STEP;

/// The kappa2 limit of [`kappa2_limit`] where the orders follow the posted price at the monthly rate `rho` (P53, S12) instead of at
/// once (ADR 1297): the first kappa2 at which [`stable_slow`] fails.
pub fn kappa2_limit_slow(
    e: f64,
    rho: f64,
    eta: f64,
    eps: f64,
    cover: f64,
    k1: f64,
    upto: f64,
) -> Option<f64> {
    let inside = |k2: f64| stable_slow(e, rho, eta, eps, cover, k1, k2);
    let steps = (1u32..).map(|i| f64::from(i) * STEP);
    let first = steps
        .take_while(|k2| k2 - STEP <= upto)
        .find(|&k2| !inside(k2))?;
    let (mut lo, mut hi) = (first - STEP, first);
    for _ in 0..64 {
        let mid = 0.5 * (lo + hi);
        if inside(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(lo)
}

/// [`stable`] for buyers who follow the posted price `x` slowly: the orders are `-E z`, with `z` moving to `x` at `rho` a month, a
/// fourth state. With `a = 1 - eta` and `b = 1 - rho` the characteristic polynomial is
///
/// ```text
/// (l - 1)^2 (l - a)(l - b) + (l - 1) kappa2 E rho l (l - a)
///   + ((l - 1) kappa1 + l kappa2 / s) (E rho l (l - a) + eta eps l (l - b))
/// ```
///
/// and its roots are inside the unit circle where each step of the Schur-Cohn reduction has a larger last coefficient than first.
/// At `rho` = 1 it is `l` times that of [`stable`].
pub fn stable_slow(e: f64, rho: f64, eta: f64, eps: f64, cover: f64, k1: f64, k2: f64) -> bool {
    let (a, b) = (1.0 - eta, 1.0 - rho);
    // (l - 1)^2 and (l - a)(l - b), from the constant term up
    let (d, f) = ([1.0, -2.0, 1.0], [a * b, -(a + b), 1.0]);
    let mut p = [0.0; 5];
    for (i, x) in d.iter().enumerate() {
        for (j, y) in f.iter().enumerate() {
            p[i + j] += x * y;
        }
    }
    // the answers of buyers and makers over l, times (l - b) and (l - a)
    let buyers = [-a * e * rho, e * rho];
    let both = [buyers[0] - b * eta * eps, buyers[1] + eta * eps];
    let gain = [-k1, k1 + k2 / cover];
    for i in 0..2 {
        for j in 0..2 {
            p[1 + i + j] += gain[i] * both[j] + k2 * [-1.0, 1.0][i] * buyers[j];
        }
    }
    let mut n = 4;
    while n > 0 {
        if p[0].abs() >= p[n].abs() {
            return false;
        }
        let q = p;
        for i in 1..=n {
            p[i - 1] = q[n] * q[i] - q[0] * q[n - i];
        }
        n -= 1;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stability::kappa2_limit;

    /// At a rate of 1 slow buyers are those who react at once.
    #[test]
    fn slow_buyers_at_rate_one_react_at_once() {
        for e in [0.6, 3.9, 8.7, 17.9] {
            for (eta, eps) in [(0.05, 0.8), (0.3, 2.61), (1.0, 1.4)] {
                for k1 in [0.02, 0.05, 0.1] {
                    let at_once = kappa2_limit(e, eta, eps, 2.0, k1, 1.0);
                    let slow = kappa2_limit_slow(e, 1.0, eta, eps, 2.0, k1, 1.0);
                    match (at_once, slow) {
                        (Some(x), Some(y)) => assert!((x - y).abs() < 1e-9, "{x} {y}"),
                        _ => assert_eq!(at_once, slow),
                    }
                }
            }
        }
    }

    /// The region of slow buyers is where a market of the linearized rule comes to rest, and it is far smaller than that of buyers
    /// who react at once.
    #[test]
    fn slow_buyers_leave_less_room_for_the_stock_term() {
        let (e, rho, eta, eps, cover, k1) = (3.9, 0.0224, 0.216, 0.8, 2.0, 0.126);
        let swings = |k2: f64| {
            let (mut x, mut q, mut sigma, mut z) = (0.01, 0.0, 0.0, 0.0);
            let mut size = [0.0f64; 2];
            for month in 0..6000 {
                q = (1.0 - eta) * q + eta * eps * x;
                z += rho * (x - z);
                let gap = -e * z - q;
                sigma -= gap / cover;
                x += k1 * gap - k2 * (sigma + e * z);
                let half = usize::from(month >= 3000);
                size[half] = size[half].max(x.abs());
            }
            size[1] > size[0]
        };
        let limit = kappa2_limit_slow(e, rho, eta, eps, cover, k1, 1.0).unwrap();
        assert!(!swings(0.98 * limit) && swings(1.02 * limit), "{limit}");
        let at_once = kappa2_limit(e, eta, eps, cover, k1, 1.0).unwrap();
        assert!(limit < 0.2 * at_once, "{limit} {at_once}");
    }
}
