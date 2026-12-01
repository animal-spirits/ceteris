//! The stability region of the stock-flow price rule for one market (`specs/trade/SPEC.md`,
//! Stability region): the Jury conditions on its 3 x 3 transition matrix.

/// Grid step of the first-failing scan, the stability table's.
pub const STEP: f64 = 0.0005;

/// The market's state (x, q, sigma) of the linearized rule decays at demand elasticity `e`,
/// employment speed `eta`, supply elasticity `eps`, coverage `cover` and gains `k1`, `k2`: the
/// Jury conditions J1 to J4 of the trade SPEC. The kappa2 = 0 edge (J1 zero) counts as inside.
pub fn stable(e: f64, eta: f64, eps: f64, cover: f64, k1: f64, k2: f64) -> bool {
    let a2 = e * (k1 + k2) + e * k2 / cover + eps * eta * (k1 + k2 / cover) + eta - 3.0;
    let a1 =
        (eta - 2.0) * e * (k1 + k2) + (eta - 1.0) * e * k2 / cover - eps * eta * k1 - 2.0 * eta
            + 3.0;
    let a0 = (1.0 - eta) * (e * (k1 + k2) - 1.0);
    let p1 = 1.0 + a2 + a1 + a0;
    (p1 > 0.0 || p1.abs() < 1e-12)
        && -1.0 + a2 - a1 + a0 < 0.0
        && a0.abs() < 1.0
        && 1.0 - a0 * a0 > (a1 - a0 * a2).abs()
}

/// The kappa2 limit of one market at price gain `k1`: the first kappa2 on the [`STEP`] grid
/// outside the region, refined by bisection to the boundary in the step before it (64 halvings,
/// so the limit is continuous in its arguments where the boundary is). `None` when the region
/// reaches past `upto`, which the scan does not look beyond.
pub fn kappa2_limit(e: f64, eta: f64, eps: f64, cover: f64, k1: f64, upto: f64) -> Option<f64> {
    let inside = |k2: f64| stable(e, eta, eps, cover, k1, k2);
    let mut i = 1u32;
    loop {
        let hi = f64::from(i) * STEP;
        if !inside(hi) {
            let (mut lo, mut hi) = (hi - STEP, hi);
            for _ in 0..64 {
                let mid = 0.5 * (lo + hi);
                if inside(mid) {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            return Some(lo);
        }
        if hi > upto {
            return None;
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Oil at the default kappa1 0.05 in the default mode (s_g 1): at total demand E 0.6 and
    /// the fixture's largest eps 2.61 the limit is in the grid step where the region table's
    /// first failure 0.040 falls; just below it the market is inside, just above outside.
    #[test]
    fn kappa2_limit_is_the_region_boundary() {
        let (e, eta, eps, cover, k1) = (0.6, 0.3, 2.61, 1.0, 0.05);
        let l = kappa2_limit(e, eta, eps, cover, k1, 1.0).unwrap();
        assert!(stable(e, eta, eps, cover, k1, l));
        assert!(!stable(e, eta, eps, cover, k1, l + 1e-12));
        assert!((1..100).all(|i| stable(e, eta, eps, cover, k1, l * f64::from(i) / 100.0)));
        assert!(l > 0.035 && l < 0.0405, "{l}");
        // past `upto` the scan stops
        assert_eq!(kappa2_limit(e, eta, eps, cover, k1, 0.01), None);
    }

    /// The limit moves continuously with kappa1 (no grid steps), so a gradient in kappa1 sees
    /// the cap's slope, not jumps.
    #[test]
    fn kappa2_limit_is_continuous_in_kappa1() {
        let at = |k1: f64| kappa2_limit(0.6, 0.3, 2.61, 1.0, k1, 1.0).unwrap();
        let (h, k1) = (1e-7, 0.05);
        let slope = |h: f64| (at(k1 + h) - at(k1 - h)) / (2.0 * h);
        let (a, b) = (slope(h), slope(10.0 * h));
        assert!(
            a.is_finite() && (a - b).abs() < 1e-3 * b.abs().max(1.0),
            "{a} {b}"
        );
    }
}
