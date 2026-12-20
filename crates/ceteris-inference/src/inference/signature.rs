//! Level-1 and level-2 path-signature terms of a multichannel series with time added as a
//! channel (Chevyrev and Kormilitzin 2016), on the series standardised by a prior-predictive
//! mean and sd. Summaries added to the hand-picked moments, not used instead of them.

use ceteris_core::reduce::fixed_sum;

/// Signature of `series` (one vector of `T + 1` points per channel), each channel standardised by
/// `mean` and `sd`. Returns the `c + 1` level-1 terms, then the `(c + 1)^2` level-2 terms row by
/// row; the time channel `t / T` is last.
pub fn signature(series: &[Vec<f64>], mean: &[f64], sd: &[f64]) -> Result<Vec<f64>, String> {
    let points = series.first().map_or(0, Vec::len);
    if points < 2
        || series.iter().any(|x| x.len() != points)
        || mean.len() != series.len()
        || sd.len() != series.len()
        || sd.iter().any(|s| s.is_nan() || *s <= 0.0)
    {
        return Err("need channels of 2 or more equal-length points and a positive sd each".into());
    }
    let steps = (points - 1) as f64;
    let mut z: Vec<Vec<f64>> = series
        .iter()
        .zip(mean.iter().zip(sd))
        .map(|(x, (m, s))| x.iter().map(|v| (v - m) / s).collect())
        .collect();
    z.push((0..points).map(|t| t as f64 / steps).collect());
    let level1: Vec<f64> = z.iter().map(|x| x[points - 1] - x[0]).collect();
    let level2 = z.iter().flat_map(|xi| {
        z.iter().map(move |xj| {
            let terms: Vec<f64> = (0..points - 1)
                .map(|t| (xi[t] - xi[0]) * (xj[t + 1] - xj[t]))
                .collect();
            fixed_sum(&terms)
        })
    });
    Ok(level1.iter().copied().chain(level2).collect())
}
