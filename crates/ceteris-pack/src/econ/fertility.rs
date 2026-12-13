//! Fertility by education of the 2000 population tables (RFC 0483, ADR 0719): a country's WPP
//! 2000 TFR split by ratios to secondary (Bongaarts 2003) narrowed at low fertility, and its mean
//! age at childbearing shifted by education, both recentred on WPP's national values over women
//! aged 15 to 49.

use std::collections::BTreeMap;
use std::sync::Arc;

use arrow_array::{ArrayRef, BooleanArray, Float64Array, UInt8Array, UInt32Array};

use super::cohorts::Country;
use crate::read::people::COHORT_EDU;
use crate::read::wpp::{Births, BySexBand, Indicators};

pub const TABLE: &str = "econ_fertility.arrow";
/// Mean age at childbearing above secondary's, education 0 to 3, years (estimates).
pub const MU_OFFSET: [f64; COHORT_EDU] = [-2.0, -1.0, 0.0, 1.5];
/// Bands of ages 15 to 49.
const FECUND: std::ops::Range<usize> = 3..10;

/// TFR relative to secondary, education 0 to 3, at national TFR `t`: (1 + 0.85 w, 1 + 0.5 w,
/// 1, 1), w = min(1, max(0.12, (t - 1.5) / 1.5)); tertiary takes secondary's (estimate).
pub fn ratios(t: f64) -> [f64; COHORT_EDU] {
    let w = ((t - 1.5) / 1.5).clamp(0.12, 1.0);
    [1.0 + 0.85 * w, 1.0 + 0.5 * w, 1.0, 1.0]
}

/// TFR and mean age by education 0 to 3.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fertility {
    pub tfr: [f64; COHORT_EDU],
    pub mu: [f64; COHORT_EDU],
}

/// Women aged 15 to 49 by education.
pub fn women(cohorts: &Country) -> [u64; COHORT_EDU] {
    let mut out = [0; COHORT_EDU];
    for levels in &cohorts.counts[1][FECUND] {
        for (o, &n) in out.iter_mut().zip(levels) {
            *o += n;
        }
    }
    out
}

/// The row at national TFR and mean age `wpp` for `women` aged 15 to 49 by education: the mean
/// TFR over women is the national TFR and the mean age over their births the national mean age.
pub fn row(wpp: Births, women: [u64; COHORT_EDU]) -> Result<Fertility, String> {
    let (t, mac) = (wpp.tfr, wpp.mac);
    if !(t.is_finite() && t > 0.0 && mac.is_finite() && mac > 0.0) {
        return Err(format!("WPP 2000 TFR {t}, mean age {mac}"));
    }
    let total: u64 = women.iter().sum();
    if total == 0 {
        return Err("no women aged 15 to 49".into());
    }
    let w = women.map(|n| n as f64 / total as f64);
    let r = ratios(t);
    let k = t / (0..COHORT_EDU).map(|e| w[e] * r[e]).sum::<f64>();
    let tfr = r.map(|x| k * x);
    let m = mac
        - (0..COHORT_EDU)
            .map(|e| w[e] * tfr[e] * MU_OFFSET[e])
            .sum::<f64>()
            / t;
    Ok(Fertility {
        tfr,
        mu: MU_OFFSET.map(|d| m + d),
    })
}

/// A country's row from its WPP 2000 TFR and mean age and its cohorts' women aged 15 to 49.
pub fn country(wpp: Births, cohorts: &Country) -> Result<Fertility, String> {
    row(wpp, women(cohorts))
}

/// WPP's 2000 TFR and mean age of a pack country's source economies `parts`: the only part
/// with a row as it is, else the TFR averaged by each part's WPP women aged 15 to 49 and the
/// mean age by their births (women times TFR). RFC 0483 does not say how a merged country's
/// parts combine; this follows its weights and is an estimate.
pub fn country_births(
    parts: &[String],
    indicators: &Indicators,
    population: &BTreeMap<String, BySexBand>,
) -> Result<Births, String> {
    let found: Vec<(&String, &Births)> = parts
        .iter()
        .filter_map(|p| Some((p, indicators.countries.get(p)?)))
        .collect();
    match found[..] {
        [] => return Err(format!("no WPP 2000 TFR and mean age for {parts:?}")),
        [(_, b)] => return Ok(*b),
        _ => {}
    }
    let (mut women, mut births, mut age) = (0.0, 0.0, 0.0);
    for (p, b) in found {
        let n: f64 = population
            .get(p)
            .ok_or_else(|| format!("no WPP 2000 population for {p}"))?[1][FECUND]
            .iter()
            .sum();
        women += n;
        births += n * b.tfr;
        age += n * b.tfr * b.mac;
    }
    if women <= 0.0 || births <= 0.0 {
        return Err(format!("{parts:?}: no women aged 15 to 49"));
    }
    Ok(Births {
        tfr: births / women,
        mac: age / births,
    })
}

/// One row per country of `codes`: its own built row, else that of the country whose WPP rows
/// it uses (`rows_of`), else `world`, the World's row. The order follows ADR 0735's for
/// mortality; no ADR settles it for fertility, so it is an estimate.
pub fn rows(
    codes: &[String],
    rows_of: impl Fn(&str) -> String,
    built: &BTreeMap<String, Fertility>,
    world: Fertility,
) -> Vec<Fertility> {
    codes
        .iter()
        .map(|code| {
            built
                .get(code)
                .or_else(|| built.get(&rows_of(code)))
                .copied()
                .unwrap_or(world)
        })
        .collect()
}

/// `econ_fertility.arrow`: one row per country (in `econ_countries` order) and education; the
/// flags mark the estimates of ADR 0719 (tertiary's ratio, every mean-age offset).
pub fn columns(rows: &[Fertility]) -> Result<Vec<(String, ArrayRef)>, String> {
    let cells = || (0..rows.len()).flat_map(|c| (0..COHORT_EDU).map(move |e| (c, e)));
    let country = |c: usize| u32::try_from(c).map_err(|_| "too many countries for uint32");
    Ok(vec![
        (
            "country".into(),
            Arc::new(
                cells()
                    .map(|(c, _)| country(c))
                    .collect::<Result<UInt32Array, _>>()?,
            ),
        ),
        (
            "edu".into(),
            Arc::new(UInt8Array::from_iter_values(cells().map(|(_, e)| e as u8))),
        ),
        (
            "tfr".into(),
            Arc::new(
                cells()
                    .map(|(c, e)| rows[c].tfr[e])
                    .collect::<Float64Array>(),
            ),
        ),
        (
            "mu".into(),
            Arc::new(
                cells()
                    .map(|(c, e)| rows[c].mu[e])
                    .collect::<Float64Array>(),
            ),
        ),
        (
            "tfr_estimated".into(),
            Arc::new(
                cells()
                    .map(|(_, e)| Some(e == COHORT_EDU - 1))
                    .collect::<BooleanArray>(),
            ),
        ),
        (
            "mu_estimated".into(),
            Arc::new(cells().map(|_| Some(true)).collect::<BooleanArray>()),
        ),
    ])
}

/// One line: the range of secondary's TFR and mean age, and the countries on another's row.
pub fn report(codes: &[String], rows: &[Fertility], built: &BTreeMap<String, Fertility>) -> String {
    let range = |f: &dyn Fn(&Fertility) -> f64| {
        rows.iter()
            .map(f)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| {
                (lo.min(x), hi.max(x))
            })
    };
    let (tfr, mu) = (range(&|r| r.tfr[2]), range(&|r| r.mu[2]));
    let other: Vec<&str> = codes
        .iter()
        .filter(|c| !built.contains_key(*c))
        .map(String::as_str)
        .collect();
    format!(
        "fertility (WPP 2000 by education): {} countries, secondary TFR {:.2} to {:.2}, mean age \
         {:.1} to {:.1}; {} without women aged 15 to 49 on another row: {}",
        rows.len(),
        tfr.0,
        tfr.1,
        mu.0,
        mu.1,
        other.len(),
        other.join(", ")
    )
}
