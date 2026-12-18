//! Proper scores of an ensemble forecast against one realised value (spec 15.4): CRPS, log score,
//! central interval, interval score, coverage and PIT, the energy and variogram scores of a joint
//! forecast of several variables, and the Monte Carlo error of a score (ADR 0107). Scores sum in
//! sorted order, so they do not depend on member order; batch means take members in seed order
//! by design.

use crate::predictive::{LN_SQRT_2PI, log_sum_exp};

fn sorted(members: &[f64]) -> Vec<f64> {
    let mut x = members.to_vec();
    x.sort_by(f64::total_cmp);
    x
}

/// Fair ensemble CRPS (Ferro 2014): `mean |x_i - y| - sum_ij |x_i - x_j| / (2 m (m - 1))`, an
/// unbiased estimate of the CRPS of the distribution the members are drawn from.
pub fn crps(members: &[f64], y: f64) -> f64 {
    let m = members.len();
    assert!(m >= 2, "CRPS needs at least two members");
    let x = sorted(members);
    let mut to_y = 0.0;
    let mut spread = 0.0;
    for (i, xi) in x.iter().enumerate() {
        to_y += (xi - y).abs();
        // Over sorted members, sum_ij |x_i - x_j| = 2 sum_i (2i - m + 1) x_(i), i from 0.
        spread += (2.0 * i as f64 - m as f64 + 1.0) * xi;
    }
    let m = m as f64;
    to_y / m - spread / (m * (m - 1.0))
}

/// Log score `-ln f(y)` of an ensemble (ADR 0792; lower is better, as the CRPS): a Gaussian
/// kernel density of the members with the rule-of-thumb bandwidth
/// `h = 1.06 min(s, IQR / 1.34) m^(-1/5)` (Scott 1992; R's `bw.nrd`), `s` the members' standard
/// deviation over `m - 1` and `IQR` from [`quantile`]; `s` alone where the quartiles coincide.
/// The members are first rescaled about their mean by `a = sqrt(m / (m - 1) (1 - h^2 / s^2))`
/// (Jones 1991), so the density's mean and variance are the members' mean and `s^2`, not
/// `s^2 + h^2`. Evaluated by log-sum-exp over sorted members, so a far miss scores finite and the
/// score does not depend on member order. Members spread so little or so much that their
/// variance leaves `[1e-270, 1e270]` are first divided by the power of two at their largest
/// magnitude, exactly for every member above `2^-1021` of it, and the score is shifted back by
/// its log, so a tiny or huge scale neither underflows nor overflows. Panics with fewer than two members or none apart.
pub fn log_score(members: &[f64], y: f64) -> f64 {
    let m = members.len();
    assert!(m >= 2, "the log score needs at least two members");
    let x = sorted(members);
    if let Some(score) = kde_log_score(&x, y, true) {
        return score;
    }
    let top = x.iter().fold(0.0_f64, |acc, v| acc.max(v.abs()));
    let (_, e) = libm::frexp(top);
    let scaled: Vec<f64> = x.iter().map(|v| libm::ldexp(*v, -e)).collect();
    let score = kde_log_score(&scaled, libm::ldexp(y, -e), false)
        .expect("the members do not spread, so they have no density and no log score");
    score + f64::from(e) * std::f64::consts::LN_2
}

/// The kernel log score of [`log_score`] over sorted members `x`; `None` when their variance is
/// zero or, with `plain_range`, outside `[1e-270, 1e270]`, where squares lose digits or overflow.
fn kde_log_score(x: &[f64], y: f64, plain_range: bool) -> Option<f64> {
    let mf = x.len() as f64;
    let mean = x.iter().sum::<f64>() / mf;
    let ss: f64 = x.iter().map(|v| (v - mean) * (v - mean)).sum();
    let s2 = ss / (mf - 1.0);
    let usable = if plain_range {
        (1e-270..=1e270).contains(&s2)
    } else {
        s2 > 0.0 && s2.is_finite()
    };
    if !usable {
        return None;
    }
    let s = s2.sqrt();
    let iqr = (quantile(x, 0.75) - quantile(x, 0.25)) / 1.34;
    let spread = if iqr > 0.0 { s.min(iqr) } else { s };
    let h = 1.06 * spread * libm::pow(mf, -0.2);
    // 1.06 m^(-1/5) <= 0.93 for m >= 2, so h < s and the shrink factor is real
    let a = (mf / (mf - 1.0) * (1.0 - h * h / s2)).sqrt();
    let terms: Vec<f64> = x
        .iter()
        .map(|xi| {
            let u = (y - (mean + a * (xi - mean))) / h;
            -0.5 * u * u
        })
        .collect();
    let log_f = log_sum_exp(&terms) - libm::log(mf) - libm::log(h) - LN_SQRT_2PI;
    Some(-log_f)
}

/// Members of a joint forecast, each a vector of the same `d` variables, sorted
/// lexicographically so that sums over them do not depend on member order.
fn sorted_joint(members: &[Vec<f64>], d: usize) -> Vec<&[f64]> {
    assert!(
        members.iter().all(|x| x.len() == d),
        "every member forecasts the {d} variables of the outcome"
    );
    let mut x: Vec<&[f64]> = members.iter().map(Vec::as_slice).collect();
    x.sort_by(|a, b| {
        a.iter()
            .zip(*b)
            .map(|(u, v)| u.total_cmp(v))
            .find(|o| o.is_ne())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    x
}

fn distance(a: &[f64], b: &[f64]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(u, v)| (u - v) * (u - v))
        .sum::<f64>()
        .sqrt()
}

/// Fair ensemble energy score of a joint forecast of `d` variables (Gneiting and Raftery 2007,
/// exponent 1): `mean ||x_i - y|| - sum_ij ||x_i - x_j|| / (2 m (m - 1))`, Euclidean
/// norm, an unbiased estimate of the score of the distribution the members are drawn from, as
/// [`crps`] is; with one variable it is the CRPS. Lower is better. The variables are on one
/// scale: the norm weighs a unit of each alike.
pub fn energy_score(members: &[Vec<f64>], y: &[f64]) -> f64 {
    let m = members.len();
    assert!(m >= 2, "the energy score needs at least two members");
    let x = sorted_joint(members, y.len());
    let mut to_y = 0.0;
    let mut spread = 0.0;
    for (i, xi) in x.iter().enumerate() {
        to_y += distance(xi, y);
        for xj in &x[i + 1..] {
            spread += distance(xi, xj);
        }
    }
    let m = m as f64;
    // the sum over ordered pairs is twice the sum over i < j
    to_y / m - spread / (m * (m - 1.0))
}

/// Order of the variogram score: 0.5, the default of the scoringrules packages (Jordan, Kruger
/// and Lerch 2019), which also keeps one large difference from swamping the sum.
pub const VARIOGRAM_ORDER: f64 = 0.5;

/// Fair ensemble variogram score of order `p` of a joint forecast of `d` variables (Scheuerer and
/// Hamill 2015): over every ordered pair, `w_ij = weight(i, j)` times
/// `a^2 - 2 a mean_k u_k + sum_{k != l} u_k u_l / (m (m - 1))`, `a = |y_i - y_j|^p`,
/// `u_k = |x_ki - x_kj|^p`. It is the U-statistic estimate of
/// `sum_ij w_ij (|y_i - y_j|^p - E|X_i - X_j|^p)^2` for the distribution the members are drawn
/// from, as [`energy_score`] and [`crps`] are, so its expectation does not depend on the member
/// count; the plug-in `mean_k u_k` inside the square adds `w_ij Var(U) / m` per pair. It equals
/// the fair variogram score in the documentation of the Python scoringrules package. Like other
/// fair scores it can be negative for a small ensemble. It scores the forecast's dependence between variables,
/// which the energy score barely sees (Pic et al. 2025), and it is proper but blind to a bias
/// shared by every variable, so it is read beside the energy score, never alone. Lower is better.
pub fn variogram_score(
    members: &[Vec<f64>],
    y: &[f64],
    p: f64,
    weight: impl Fn(usize, usize) -> f64,
) -> f64 {
    assert!(
        members.len() >= 2,
        "the variogram score needs at least two members"
    );
    assert!(p > 0.0, "variogram order {p}");
    let d = y.len();
    let x = sorted_joint(members, d);
    let m = x.len() as f64;
    let mut score = 0.0;
    for i in 0..d {
        for j in 0..d {
            if i == j {
                continue;
            }
            let (mut s1, mut s2) = (0.0, 0.0);
            for xk in &x {
                let u = libm::pow((xk[i] - xk[j]).abs(), p);
                s1 += u;
                s2 += u * u;
            }
            let a = libm::pow((y[i] - y[j]).abs(), p);
            // sum_{k != l} u_k u_l = s1^2 - s2
            let term = a * a - 2.0 * a * s1 / m + (s1 * s1 - s2) / (m * (m - 1.0));
            score += weight(i, j) * term;
        }
    }
    score
}

/// Empirical quantile at `p` in [0, 1], linear between order statistics (Hyndman and Fan type 7).
pub fn quantile(members: &[f64], p: f64) -> f64 {
    let x = sorted(members);
    let h = (x.len() - 1) as f64 * p;
    let lo = h.floor() as usize;
    match x.get(lo + 1) {
        Some(next) => x[lo] + (h - lo as f64) * (next - x[lo]),
        None => x[lo],
    }
}

/// The central `level` band of the members, e.g. 0.9 for the 5th to 95th percentile.
pub fn central_interval(members: &[f64], level: f64) -> (f64, f64) {
    let tail = (1.0 - level) / 2.0;
    (quantile(members, tail), quantile(members, 1.0 - tail))
}

/// Interval score of a central `level` band (Gneiting and Raftery 2007, eq. 43): the width plus
/// `2 / alpha` times the miss distance, `alpha = 1 - level`.
pub fn interval_score(lower: f64, upper: f64, y: f64, level: f64) -> f64 {
    let penalty = 2.0 / (1.0 - level);
    (upper - lower) + penalty * (lower - y).max(0.0) + penalty * (y - upper).max(0.0)
}

/// Share of realised values inside their band, bounds included.
pub fn coverage(bands: &[(f64, f64)], observed: &[f64]) -> f64 {
    assert_eq!(bands.len(), observed.len());
    let inside = bands
        .iter()
        .zip(observed)
        .filter(|((l, u), y)| l <= *y && *y <= u)
        .count();
    inside as f64 / observed.len() as f64
}

/// Mid-rank probability integral transform: `(#{x < y} + #{x = y} / 2) / m`. Uniform over many
/// forecasts when the ensemble is calibrated.
pub fn pit(members: &[f64], y: f64) -> f64 {
    let below = members.iter().filter(|x| **x < y).count() as f64;
    let tied = members.iter().filter(|x| **x == y).count() as f64;
    (below + tied / 2.0) / members.len() as f64
}

/// Monte Carlo standard error of a probability `p` estimated from `k` members (ADR 0107):
/// `sqrt(p (1 - p) / k)`.
pub fn mc_se_probability(p: f64, k: usize) -> f64 {
    assert!(
        k > 0 && (0.0..=1.0).contains(&p),
        "probability {p} from {k} members"
    );
    (p * (1.0 - p) / k as f64).sqrt()
}

/// Batches for the batch-means standard error (ADR 0107).
pub const BATCHES: usize = 8;

/// Monte Carlo standard error of a statistic of the members, such as a quantile or a slope, by
/// batch means (ADR 0107): the statistic on each of 8 batches of K/8 members, taken in member
/// (seed) order, then `sd(batch values) / sqrt(8)`. K must be a multiple of 8.
pub fn mc_se_batch_means(members: &[f64], stat: impl Fn(&[f64]) -> f64) -> f64 {
    let k = members.len();
    assert!(
        k >= BATCHES && k.is_multiple_of(BATCHES),
        "batch means need a multiple of {BATCHES} members, got {k}"
    );
    let values: Vec<f64> = members.chunks(k / BATCHES).map(stat).collect();
    let n = BATCHES as f64;
    let mean = values.iter().sum::<f64>() / n;
    let var = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0);
    (var / n).sqrt()
}
