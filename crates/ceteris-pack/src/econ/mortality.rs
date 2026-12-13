//! The mortality tables of the 2000 population (RFC 0483, ADRs 0718, 0723): the standard, WPP
//! 2024's World abridged life table for 2000 by sex at x = 0, 5, ..., 100, and per country the
//! Brass relational model logit(1 - l_x) = alpha + beta logit(1 - l_x^std),
//! logit(p) = ln(p / (1 - p)), with a level per education and life expectancy at 100 by sex.

use std::collections::BTreeMap;
use std::sync::Arc;

use arrow_array::{ArrayRef, Float64Array, UInt8Array, UInt32Array};

use super::cohorts::Country;
use crate::read::wpp::{BySexBand, EDGES, LifeTables, Table};

pub const TABLE: &str = "econ_mortality_standard.arrow";
pub const COUNTRY_TABLE: &str = "econ_mortality.arrow";
/// Edges of the fit, ages 5 to 85.
const FIT: std::ops::RangeInclusive<usize> = 1..=17;
/// The edge of age 15, where the education differentials start.
pub const AGE_15: usize = 3;
/// Years of life expectancy at 15 above education 0, for education 0 to 3 (KC et al. 2010;
/// Lutz et al. 2007).
pub const E15_GAP: [f64; 4] = [0.0, 1.0, 3.0, 5.0];

/// The World's tables, by sex.
pub fn standard(tables: &LifeTables) -> Result<&[Table; 2], String> {
    let world = tables
        .world
        .as_ref()
        .ok_or("WPP life tables: no World table")?;
    for (s, t) in world.iter().enumerate() {
        let ok = t.l[0] == 1.0
            && t.l.windows(2).all(|p| p[1] <= p[0])
            && t.l.iter().all(|&l| l > 0.0)
            && t.e.iter().all(|&e| e.is_finite() && e > 0.0);
        if !ok {
            return Err(format!("WPP World life table, sex {s}: {t:?}"));
        }
    }
    Ok(world)
}

/// `econ_mortality_standard.arrow`: sex (0 male, 1 female), age x, l at x and e at x.
pub fn columns(standard: &[Table; 2]) -> Vec<(String, ArrayRef)> {
    let rows = || (0..2).flat_map(|s| (0..EDGES).map(move |i| (s, i)));
    vec![
        (
            "sex".into(),
            Arc::new(UInt8Array::from_iter_values(rows().map(|(s, _)| s as u8))),
        ),
        (
            "age".into(),
            Arc::new(UInt8Array::from_iter_values(
                rows().map(|(_, i)| 5 * i as u8),
            )),
        ),
        (
            "l".into(),
            Arc::new(
                rows()
                    .map(|(s, i)| standard[s].l[i])
                    .collect::<Float64Array>(),
            ),
        ),
        (
            "e".into(),
            Arc::new(
                rows()
                    .map(|(s, i)| standard[s].e[i])
                    .collect::<Float64Array>(),
            ),
        ),
    ]
}

/// One line: e0 and e15 of the standard by sex.
pub fn report(standard: &[Table; 2]) -> String {
    format!(
        "mortality standard (WPP World 2000): e0 {:.2} / {:.2}, e15 {:.2} / {:.2} (male / female)",
        standard[0].e[0], standard[1].e[0], standard[0].e[3], standard[1].e[3]
    )
}

/// A country's level and slope, with the root mean square of the logit residuals.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    pub alpha: f64,
    pub beta: f64,
    pub residual: f64,
}

/// A country's row of `econ_mortality`.
#[derive(Debug, Clone, PartialEq)]
pub struct CountryMortality {
    pub fit: Fit,
    /// alpha by education 0 to 3.
    pub alpha_edu: [f64; 4],
    /// Life expectancy at 100, male and female.
    pub e100: [f64; 2],
}

fn y(l: f64) -> f64 {
    libm::log((1.0 - l) / l)
}

/// Ordinary least squares of logit(1 - l_x) on logit(1 - l_x^std) at ages 5 to 85, both sexes
/// pooled, each `tables[s]` against `standard[s]`.
pub fn fit(tables: &[Table; 2], standard: &[Table; 2]) -> Fit {
    let points: Vec<(f64, f64)> = (0..2)
        .flat_map(|s| FIT.map(move |i| (y(standard[s].l[i]), y(tables[s].l[i]))))
        .collect();
    let n = points.len() as f64;
    let mx = points.iter().map(|p| p.0).sum::<f64>() / n;
    let my = points.iter().map(|p| p.1).sum::<f64>() / n;
    let sxy: f64 = points.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    let sxx: f64 = points.iter().map(|p| (p.0 - mx) * (p.0 - mx)).sum();
    let beta = sxy / sxx;
    let alpha = my - beta * mx;
    let sse: f64 = points
        .iter()
        .map(|p| {
            let r = p.1 - alpha - beta * p.0;
            r * r
        })
        .sum();
    Fit {
        alpha,
        beta,
        residual: libm::sqrt(sse / n),
    }
}

/// Survivors of the Brass table at `alpha`, `beta` over `standard`; l_0 stays 1.
pub fn survivors(alpha: f64, beta: f64, standard: &Table) -> [f64; EDGES] {
    let mut l = [1.0; EDGES];
    for (v, &s) in l.iter_mut().zip(&standard.l).skip(1) {
        *v = 1.0 / (1.0 + libm::exp(alpha + beta * y(s)));
    }
    l
}

/// Life expectancy at 15: person-years by the trapezoid over each five-year interval to 100,
/// then `l_100 e100`, over `l_15`.
pub fn e15(l: &[f64; EDGES], e100: f64) -> f64 {
    let years: f64 = (AGE_15..EDGES - 1)
        .map(|i| 2.5 * (l[i] + l[i + 1]))
        .sum::<f64>()
        + l[EDGES - 1] * e100;
    years / l[AGE_15]
}

/// e15 of the Brass table at `alpha`, `beta`, averaged over sexes by `sex_weights` (summing to
/// 1); the open band takes `e100` by sex.
fn mean_e15(alpha: f64, beta: f64, standard: &[Table; 2], e100: [f64; 2], w: [f64; 2]) -> f64 {
    (0..2)
        .map(|s| w[s] * e15(&survivors(alpha, beta, &standard[s]), e100[s]))
        .sum()
}

/// The level per education 0 to 3 at `fit`'s slope: e15 of education e is E0 + [`E15_GAP`][e],
/// E0 so that the mean over `education` (persons aged 15 and over, summing to 1) is `national`;
/// each level by bisection, e15 falling in alpha.
pub fn education_levels(
    fit: Fit,
    standard: &[Table; 2],
    e100: [f64; 2],
    sex_weights: [f64; 2],
    education: [f64; 4],
    national: f64,
) -> Result<[f64; 4], String> {
    let e0 = national
        - education
            .iter()
            .zip(E15_GAP)
            .map(|(w, g)| w * g)
            .sum::<f64>();
    let at = |a: f64| mean_e15(a, fit.beta, standard, e100, sex_weights);
    let mut out = [0.0; 4];
    for (e, alpha) in out.iter_mut().enumerate() {
        let target = e0 + E15_GAP[e];
        let (mut lo, mut hi) = (fit.alpha - 20.0, fit.alpha + 20.0);
        if !(at(lo) >= target && target >= at(hi)) {
            return Err(format!(
                "education {e}: e15 {target} outside the Brass range [{}, {}]",
                at(hi),
                at(lo)
            ));
        }
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if mid <= lo || mid >= hi {
                break;
            }
            if at(mid) > target {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        *alpha = 0.5 * (lo + hi);
    }
    Ok(out)
}

/// The life tables of a pack country's source economies `parts`, l and e averaged by sex over
/// the parts with a table, weighted by each part's WPP 2000 population of that sex.
pub fn country_tables(
    parts: &[String],
    tables: &LifeTables,
    population: &BTreeMap<String, BySexBand>,
) -> Result<[Table; 2], String> {
    let found: Vec<(&[Table; 2], &BySexBand)> = parts
        .iter()
        .filter_map(|p| Some((tables.countries.get(p)?, population.get(p)?)))
        .collect();
    if found.is_empty() {
        return Err(format!(
            "no WPP 2000 life table and population for {parts:?}"
        ));
    }
    let mut out = [0, 1].map(|_| Table {
        l: [0.0; EDGES],
        e: [0.0; EDGES],
    });
    for (s, o) in out.iter_mut().enumerate() {
        let total: f64 = found.iter().map(|(_, p)| p[s].iter().sum::<f64>()).sum();
        if total <= 0.0 {
            return Err(format!("{parts:?}: no population of sex {s}"));
        }
        for (t, p) in &found {
            let w = p[s].iter().sum::<f64>() / total;
            for i in 0..EDGES {
                o.l[i] += w * t[s].l[i];
                o.e[i] += w * t[s].e[i];
            }
        }
    }
    Ok(out)
}

/// Whether `cohorts` has anyone aged 15 and over, so [`country`] can weigh its levels.
pub fn has_adults(cohorts: &Country) -> bool {
    cohorts
        .counts
        .iter()
        .any(|bands| bands[AGE_15..].iter().flatten().any(|&n| n > 0))
}

/// The World standard's own line (ADR 0735): slope 1, level 0 at every education, the
/// standard's e100; the row of a country without adults whose WPP rows have none either.
pub fn standard_row(standard: &[Table; 2]) -> CountryMortality {
    CountryMortality {
        fit: Fit {
            alpha: 0.0,
            beta: 1.0,
            residual: 0.0,
        },
        alpha_edu: [0.0; 4],
        e100: [standard[0].e[EDGES - 1], standard[1].e[EDGES - 1]],
    }
}

/// One row per country of `codes` (ADR 0735): its own fitted row, else that of the country whose
/// WPP rows it uses (`rows_of`), else [`standard_row`].
pub fn rows(
    codes: &[String],
    rows_of: impl Fn(&str) -> String,
    fitted: &BTreeMap<String, CountryMortality>,
    standard: &[Table; 2],
) -> Vec<CountryMortality> {
    codes
        .iter()
        .map(|code| {
            fitted
                .get(code)
                .or_else(|| fitted.get(&rows_of(code)))
                .cloned()
                .unwrap_or_else(|| standard_row(standard))
        })
        .collect()
}

/// The Brass row of one country: the pooled fit on `tables`, levels by education from its
/// cohorts aged 15 and over, and its WPP e100 by sex.
pub fn country(
    tables: &[Table; 2],
    standard: &[Table; 2],
    cohorts: &Country,
) -> Result<CountryMortality, String> {
    let f = fit(tables, standard);
    let mut by_sex = [0.0; 2];
    let mut education = [0.0; 4];
    for (s, bands) in cohorts.counts.iter().enumerate() {
        for levels in &bands[AGE_15..] {
            for (e, &n) in levels.iter().enumerate() {
                by_sex[s] += n as f64;
                education[e] += n as f64;
            }
        }
    }
    let adults = by_sex[0] + by_sex[1];
    if adults <= 0.0 {
        return Err("no persons aged 15 and over".into());
    }
    let w = by_sex.map(|n| n / adults);
    let e100 = [tables[0].e[EDGES - 1], tables[1].e[EDGES - 1]];
    let national = w[0] * tables[0].e[AGE_15] + w[1] * tables[1].e[AGE_15];
    let alpha_edu = education_levels(
        f,
        standard,
        e100,
        w,
        education.map(|n| n / adults),
        national,
    )?;
    Ok(CountryMortality {
        fit: f,
        alpha_edu,
        e100,
    })
}

/// `econ_mortality.arrow`: one row per pack country in `econ_countries` order.
pub fn country_columns(rows: &[CountryMortality]) -> Vec<(String, ArrayRef)> {
    let f = |g: &dyn Fn(&CountryMortality) -> f64| -> ArrayRef {
        Arc::new(rows.iter().map(g).collect::<Float64Array>())
    };
    vec![
        (
            "country".into(),
            Arc::new(UInt32Array::from_iter_values(0..rows.len() as u32)),
        ),
        ("beta".into(), f(&|r| r.fit.beta)),
        ("alpha".into(), f(&|r| r.fit.alpha)),
        ("alpha_edu0".into(), f(&|r| r.alpha_edu[0])),
        ("alpha_edu1".into(), f(&|r| r.alpha_edu[1])),
        ("alpha_edu2".into(), f(&|r| r.alpha_edu[2])),
        ("alpha_edu3".into(), f(&|r| r.alpha_edu[3])),
        ("e100_male".into(), f(&|r| r.e100[0])),
        ("e100_female".into(), f(&|r| r.e100[1])),
        ("residual".into(), f(&|r| r.fit.residual)),
    ]
}

/// One line: the range of the slope and the worst fit residual.
pub fn country_report(codes: &[String], rows: &[CountryMortality]) -> String {
    let min = rows
        .iter()
        .map(|r| r.fit.beta)
        .fold(f64::INFINITY, f64::min);
    let max = rows
        .iter()
        .map(|r| r.fit.beta)
        .fold(f64::NEG_INFINITY, f64::max);
    let worst = rows
        .iter()
        .zip(codes)
        .max_by(|a, b| a.0.fit.residual.total_cmp(&b.0.fit.residual));
    match worst {
        Some((r, c)) => format!(
            "mortality (Brass on WPP 2000): {} countries, beta {min:.3} to {max:.3}, largest residual {:.4} ({c})",
            rows.len(),
            r.fit.residual
        ),
        None => "mortality (Brass on WPP 2000): no countries".into(),
    }
}
