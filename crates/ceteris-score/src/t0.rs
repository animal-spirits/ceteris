//! T0 checks of the static 2000 equilibrium against held-out cross-sections (RFC 0314 D3;
//! research protocol section 3): per-country ratios for shares, rank correlation and log RMSE for
//! levels with a wide spread.

use crate::metrics::quantile;

/// A share passes in [1 / RATIO_BAND, RATIO_BAND].
pub const RATIO_BAND: f64 = 1.5;
/// Share of countries inside the band for the check to pass.
pub const RATIO_MIN_SHARE: f64 = 0.7;
/// Spearman correlation for a level check to pass.
pub const SPEARMAN_MIN: f64 = 0.7;

#[derive(Clone, Debug, PartialEq)]
pub struct RatioCheck {
    pub n: usize,
    pub within: usize,
    pub median: f64,
    pub p10: f64,
    pub p90: f64,
}

impl RatioCheck {
    pub fn share_within(&self) -> f64 {
        self.within as f64 / self.n as f64
    }

    pub fn pass(&self) -> bool {
        self.share_within() >= RATIO_MIN_SHARE
    }
}

/// Model over data, country by country; both positive.
pub fn ratio_check(model: &[f64], data: &[f64]) -> RatioCheck {
    assert_eq!(model.len(), data.len());
    let ratios: Vec<f64> = model.iter().zip(data).map(|(m, d)| m / d).collect();
    let within = ratios
        .iter()
        .filter(|r| (1.0 / RATIO_BAND..=RATIO_BAND).contains(*r))
        .count();
    RatioCheck {
        n: ratios.len(),
        within,
        median: quantile(&ratios, 0.5),
        p10: quantile(&ratios, 0.1),
        p90: quantile(&ratios, 0.9),
    }
}

/// Ranks from 1, ties given their mean rank.
fn ranks(values: &[f64]) -> Vec<f64> {
    let mut order: Vec<usize> = (0..values.len()).collect();
    order.sort_by(|&a, &b| values[a].total_cmp(&values[b]).then(a.cmp(&b)));
    let mut ranks = vec![0.0; values.len()];
    let mut start = 0;
    while start < order.len() {
        let mut end = start + 1;
        while end < order.len() && values[order[end]] == values[order[start]] {
            end += 1;
        }
        let mean = (start + end + 1) as f64 / 2.0;
        for &i in &order[start..end] {
            ranks[i] = mean;
        }
        start = end;
    }
    ranks
}

fn pearson(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() as f64;
    let ma = a.iter().sum::<f64>() / n;
    let mb = b.iter().sum::<f64>() / n;
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        ab += (x - ma) * (y - mb);
        aa += (x - ma) * (x - ma);
        bb += (y - mb) * (y - mb);
    }
    ab / (aa * bb).sqrt()
}

/// Spearman rank correlation: Pearson on mid-ranks.
pub fn spearman(model: &[f64], data: &[f64]) -> f64 {
    assert_eq!(model.len(), data.len());
    pearson(&ranks(model), &ranks(data))
}

/// Root mean square of `ln model - ln data`; both positive.
pub fn log_rmse(model: &[f64], data: &[f64]) -> f64 {
    assert_eq!(model.len(), data.len());
    let sq: f64 = model
        .iter()
        .zip(data)
        .map(|(m, d)| {
            let e = libm::log(*m) - libm::log(*d);
            e * e
        })
        .sum();
    (sq / model.len() as f64).sqrt()
}
