//! T0 checks of the static 2000 equilibrium against held-out cross-sections (RFC 0314 D3;
//! research protocol section 3): per-country ratios for shares, rank correlation and log RMSE for
//! levels with a wide spread.

use std::collections::BTreeMap;

use ceteris_pack::econ::goods::TRADED;
use ceteris_pack::read::icio::{HomeUse, N_GOODS};

use crate::metrics::quantile;

/// `io[k][g]`: units of good k per unit of good g, as `CountryIo::io`.
pub type Coefficients = [[f64; N_GOODS]; N_GOODS];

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

/// The input-output check (research protocol section 3.3): the per-country foreign share of the
/// use of traded goods as a share, and the input coefficients pooled over the paired economies as
/// a level.
#[derive(Clone, Debug, PartialEq)]
pub struct IoCheck {
    pub foreign: RatioCheck,
    /// Coefficients compared, and their rank correlation.
    pub coefficients: usize,
    pub spearman: f64,
}

impl IoCheck {
    pub fn pass(&self) -> bool {
        self.foreign.pass() && self.spearman >= SPEARMAN_MIN
    }
}

/// Foreign-origin use of the traded goods over their total use; NaN without use.
pub fn foreign_share(u: &HomeUse) -> f64 {
    let home: f64 = u.home[..TRADED].iter().sum();
    let total: f64 = u.total[..TRADED].iter().sum();
    if total > 0.0 {
        1.0 - home / total
    } else {
        f64::NAN
    }
}

/// Model against data over the economies both name: countries whose shares are not both
/// positive, and coefficients not both finite, are left out.
pub fn io_check(
    model_use: &BTreeMap<String, HomeUse>,
    data_use: &BTreeMap<String, HomeUse>,
    model_io: &BTreeMap<String, Coefficients>,
    data_io: &BTreeMap<String, Coefficients>,
) -> IoCheck {
    let (mut m, mut d) = (Vec::new(), Vec::new());
    for (code, data) in data_use {
        let Some(model) = model_use.get(code) else {
            continue;
        };
        let (ms, ds) = (foreign_share(model), foreign_share(data));
        if ms > 0.0 && ds > 0.0 {
            m.push(ms);
            d.push(ds);
        }
    }
    let foreign = ratio_check(&m, &d);
    let (mut m, mut d) = (Vec::new(), Vec::new());
    for (code, data) in data_io {
        let Some(model) = model_io.get(code) else {
            continue;
        };
        for (mr, dr) in model.iter().zip(data) {
            for (&ma, &da) in mr.iter().zip(dr) {
                if ma.is_finite() && da.is_finite() {
                    m.push(ma);
                    d.push(da);
                }
            }
        }
    }
    IoCheck {
        foreign,
        coefficients: m.len(),
        spearman: spearman(&m, &d),
    }
}
