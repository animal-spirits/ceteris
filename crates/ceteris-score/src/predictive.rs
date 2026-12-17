//! Gaussian predictive distributions and their mixtures, scored in closed form (spec 15.4; ADRs
//! 0793 to 0795): the CRPS, the log score `-ln f(y)` (lower is better, as the CRPS), the PIT and
//! the central band. The benchmarks of [`crate::benchmark`] are Gaussians, and their equal-weight
//! combination is a [`Mixture`], so their scores carry no Monte Carlo error. Sums run in
//! component order.

/// `1 / sqrt(2 pi)`.
const INV_SQRT_2PI: f64 = 0.398_942_280_401_432_7;
/// `ln sqrt(2 pi)`.
pub(crate) const LN_SQRT_2PI: f64 = 0.918_938_533_204_672_7;
/// `1 / sqrt(pi)`.
const INV_SQRT_PI: f64 = 0.564_189_583_547_756_3;
/// Cap on the bisection steps of a quantile. About 1,100 halvings separate any two finite f64
/// values, and the loop stops sooner, when the midpoint meets an end of the bracket.
const BISECTION_STEPS: usize = 2000;

/// Standard normal density.
fn phi(z: f64) -> f64 {
    INV_SQRT_2PI * libm::exp(-0.5 * z * z)
}

/// Standard normal distribution function, through `erfc` so the lower tail keeps its digits.
fn big_phi(z: f64) -> f64 {
    0.5 * libm::erfc(-z / std::f64::consts::SQRT_2)
}

/// Below this tail probability `1 - tail` keeps fewer than eight significant digits of the tail,
/// and at `2^-54` and below it rounds to one, so a central band takes its upper end from the
/// survival side.
const SURVIVAL_TAIL: f64 = 1e-8;

/// `E|X|` for `X ~ N(mu, s^2)`: `2 s phi(mu / s) + mu (2 Phi(mu / s) - 1)`.
fn abs_moment(mu: f64, s: f64) -> f64 {
    let z = mu / s;
    2.0 * s * phi(z) + mu * (2.0 * big_phi(z) - 1.0)
}

/// `sqrt(a^2 + b^2)`: the plain root where the sum of squares is finite and well above the
/// subnormal range, so ordinary values are bit-identical to it, and `hypot` where a square
/// overflows or underflows.
fn root_sum_squares(a: f64, b: f64) -> f64 {
    let var = a * a + b * b;
    if var.is_finite() && var >= 1e-290 {
        var.sqrt()
    } else {
        libm::hypot(a, b)
    }
}

/// The point halfway between `lo` and `hi`, halving each end first where their difference
/// overflows.
fn midpoint(lo: f64, hi: f64) -> f64 {
    let width = hi - lo;
    if width.is_finite() {
        lo + width / 2.0
    } else {
        lo / 2.0 + hi / 2.0
    }
}

/// The `p` quantile of an increasing `cdf` between `lo` and `hi`, by bisection to the last bit:
/// deterministic, and as exact as the distribution function.
fn bisect(cdf: impl Fn(f64) -> f64, p: f64, mut lo: f64, mut hi: f64) -> f64 {
    assert!(p > 0.0 && p < 1.0, "quantile level {p} is outside (0, 1)");
    for _ in 0..BISECTION_STEPS {
        let mid = midpoint(lo, hi);
        if mid <= lo || mid >= hi {
            break;
        }
        if cdf(mid) < p {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    midpoint(lo, hi)
}

/// Log of `sum_i exp(t_i)`, in index order, with the largest term factored out so a far tail
/// stays finite.
pub(crate) fn log_sum_exp(t: &[f64]) -> f64 {
    let top = t.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if top == f64::NEG_INFINITY {
        // every term is exp(-inf) = 0, and shifting by -inf would give NaN
        return top;
    }
    let sum: f64 = t.iter().map(|ti| libm::exp(ti - top)).sum();
    top + libm::log(sum)
}

/// A Gaussian predictive distribution of one variable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Normal {
    /// Mean.
    pub mean: f64,
    /// Standard deviation, finite and positive.
    pub sd: f64,
}

impl Normal {
    /// `N(mean, sd^2)`; panics unless the mean is finite and the standard deviation finite and
    /// positive, since a point mass has no density and its CRPS is [`crate::benchmark::point_crps`].
    pub fn new(mean: f64, sd: f64) -> Self {
        assert!(
            mean.is_finite() && sd.is_finite() && sd > 0.0,
            "a Gaussian needs a finite mean and a finite positive sd, got N({mean}, {sd}^2)"
        );
        Self { mean, sd }
    }

    /// Closed-form CRPS (Gneiting et al. 2005):
    /// `sd (z (2 Phi(z) - 1) + 2 phi(z) - 1 / sqrt(pi))`, `z = (y - mean) / sd`. Where `z`
    /// overflows (a subnormal `sd`), the displacement term is taken in observation units,
    /// `(y - mean) (2 Phi(z) - 1) + sd (2 phi(z) - 1 / sqrt(pi))`.
    pub fn crps(&self, y: f64) -> f64 {
        let d = y - self.mean;
        let z = d / self.sd;
        if z.is_finite() {
            self.sd * (z * (2.0 * big_phi(z) - 1.0) + 2.0 * phi(z) - INV_SQRT_PI)
        } else {
            d * (2.0 * big_phi(z) - 1.0) + self.sd * (2.0 * phi(z) - INV_SQRT_PI)
        }
    }

    /// Log score `-ln f(y) = ln sd + ln sqrt(2 pi) + z^2 / 2`.
    pub fn log_score(&self, y: f64) -> f64 {
        let z = (y - self.mean) / self.sd;
        libm::log(self.sd) + LN_SQRT_2PI + 0.5 * z * z
    }

    /// Distribution function at `y`; at the realised value it is the PIT.
    pub fn cdf(&self, y: f64) -> f64 {
        big_phi((y - self.mean) / self.sd)
    }

    /// The `p` quantile, `p` in (0, 1).
    pub fn quantile(&self, p: f64) -> f64 {
        self.mean + self.sd * bisect(big_phi, p, -40.0, 40.0)
    }

    /// The point above which the probability is `q`, `q` in (0, 1): the quantile at `1 - q`
    /// without rounding `1 - q`, by the symmetry of the Gaussian.
    fn upper_quantile(&self, q: f64) -> f64 {
        self.mean - self.sd * bisect(big_phi, q, -40.0, 40.0)
    }

    /// The central `level` band, e.g. 0.9 for the 5th to 95th percentile. Below a tail of 1e-8
    /// the upper end comes from the survival side, so a level just under one keeps interior
    /// ends.
    pub fn central_interval(&self, level: f64) -> (f64, f64) {
        let tail = (1.0 - level) / 2.0;
        let upper = if tail < SURVIVAL_TAIL {
            self.upper_quantile(tail)
        } else {
            self.quantile(1.0 - tail)
        };
        (self.quantile(tail), upper)
    }
}

/// A finite mixture of Gaussians with positive weights summing to one: the linear pool of
/// Gaussian predictive distributions (ADR 0795).
#[derive(Clone, Debug, PartialEq)]
pub struct Mixture {
    weights: Vec<f64>,
    components: Vec<Normal>,
}

impl Mixture {
    /// The mixture of `components` with `weights`, rescaled to sum to one; panics on an empty
    /// list, a length mismatch, or a weight that is not finite and positive. Where the total
    /// overflows, the weights are first divided by the largest.
    pub fn new(weights: &[f64], components: &[Normal]) -> Self {
        assert!(
            !components.is_empty() && weights.len() == components.len(),
            "a mixture needs one weight per component and at least one component"
        );
        assert!(
            weights.iter().all(|w| w.is_finite() && *w > 0.0),
            "mixture weights must be finite and positive, got {weights:?}"
        );
        let total: f64 = weights.iter().sum();
        let weights = if total.is_finite() {
            weights.iter().map(|w| w / total).collect()
        } else {
            let top = weights.iter().copied().fold(0.0, f64::max);
            let scaled: Vec<f64> = weights.iter().map(|w| w / top).collect();
            let total: f64 = scaled.iter().sum();
            scaled.iter().map(|w| w / total).collect()
        };
        Self {
            weights,
            components: components.to_vec(),
        }
    }

    /// The equal-weight mixture of `components`.
    pub fn equal(components: &[Normal]) -> Self {
        Self::new(&vec![1.0; components.len()], components)
    }

    /// The weights, in component order, summing to one.
    pub fn weights(&self) -> &[f64] {
        &self.weights
    }

    /// The components, in the order given.
    pub fn components(&self) -> &[Normal] {
        &self.components
    }

    /// Closed-form CRPS of a Gaussian mixture (Grimit et al. 2006):
    /// `sum_i w_i A(y - mu_i, s_i^2) - 1/2 sum_ij w_i w_j A(mu_i - mu_j, s_i^2 + s_j^2)`, with
    /// `A(mu, var) = E|N(mu, var)|`, taken from standard deviations, the pair's
    /// `sqrt(s_i^2 + s_j^2)` by `hypot` where a square leaves the normal range.
    pub fn crps(&self, y: f64) -> f64 {
        let mut to_y = 0.0;
        let mut spread = 0.0;
        for (wi, ci) in self.weights.iter().zip(&self.components) {
            to_y += wi * abs_moment(y - ci.mean, ci.sd);
            for (wj, cj) in self.weights.iter().zip(&self.components) {
                spread += wi * wj * abs_moment(ci.mean - cj.mean, root_sum_squares(ci.sd, cj.sd));
            }
        }
        to_y - 0.5 * spread
    }

    /// Log score `-ln sum_i w_i f_i(y)`, by log-sum-exp so a far miss scores finite.
    pub fn log_score(&self, y: f64) -> f64 {
        let terms: Vec<f64> = self
            .weights
            .iter()
            .zip(&self.components)
            .map(|(w, c)| libm::log(*w) - c.log_score(y))
            .collect();
        -log_sum_exp(&terms)
    }

    /// Distribution function at `y`; at the realised value it is the PIT.
    pub fn cdf(&self, y: f64) -> f64 {
        self.weights
            .iter()
            .zip(&self.components)
            .map(|(w, c)| w * c.cdf(y))
            .sum()
    }

    /// The bracket of every quantile: 40 standard deviations past the outermost components,
    /// held within the finite range.
    fn bracket(&self) -> (f64, f64) {
        let lo = self
            .components
            .iter()
            .map(|c| c.mean - 40.0 * c.sd)
            .fold(f64::INFINITY, f64::min);
        let hi = self
            .components
            .iter()
            .map(|c| c.mean + 40.0 * c.sd)
            .fold(f64::NEG_INFINITY, f64::max);
        (lo.max(f64::MIN), hi.min(f64::MAX))
    }

    /// The `p` quantile, `p` in (0, 1), by bisection on [`Mixture::cdf`].
    pub fn quantile(&self, p: f64) -> f64 {
        let (lo, hi) = self.bracket();
        bisect(|x| self.cdf(x), p, lo, hi)
    }

    /// The point above which the probability is `q`, `q` in (0, 1), by bisection on the
    /// survival function `sum_i w_i Phi((mu_i - x) / s_i)` of `-x`, without rounding `1 - q`.
    fn upper_quantile(&self, q: f64) -> f64 {
        let (lo, hi) = self.bracket();
        let survival_of_neg = |t: f64| -> f64 {
            self.weights
                .iter()
                .zip(&self.components)
                .map(|(w, c)| w * big_phi((c.mean + t) / c.sd))
                .sum()
        };
        -bisect(survival_of_neg, q, -hi, -lo)
    }

    /// The central `level` band, e.g. 0.9 for the 5th to 95th percentile. Below a tail of 1e-8
    /// the upper end comes from the survival side, so a level just under one keeps interior
    /// ends.
    pub fn central_interval(&self, level: f64) -> (f64, f64) {
        let tail = (1.0 - level) / 2.0;
        let upper = if tail < SURVIVAL_TAIL {
            self.upper_quantile(tail)
        } else {
            self.quantile(1.0 - tail)
        };
        (self.quantile(tail), upper)
    }
}
