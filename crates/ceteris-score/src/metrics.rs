//! Proper scores of an ensemble forecast against one realised value (spec 15.4): CRPS, central
//! interval, interval score, coverage and PIT, and the Monte Carlo error of a score (ADR 0107).
//! Scores sum in sorted order, so they do not depend on member order; batch means take members
//! in seed order by design.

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
