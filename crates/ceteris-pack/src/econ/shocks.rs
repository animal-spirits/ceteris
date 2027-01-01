//! `econ_supply_shocks.arrow`: the supply-shock size sigma_g (P189) of each competitively stored
//! good under the rational-expectations storage switch (RFC 0419 D2, ADR 0536; RFCs 0421, 0424):
//! sqrt(12) times the standard deviation of log world production about its least-squares line in
//! levels, annual, from the source's first year (1961 at the earliest) to the year before the
//! origin (1999 for 2000), one row per good
//! with the series it measures.

use crate::cache::Cache;
use crate::econ::goods::Goods;
use std::sync::Arc;

use arrow_array::{ArrayRef, Float64Array, StringArray, UInt8Array, UInt32Array};

use crate::read::eia::{self, Fuel};
use crate::read::{ByYear, ds140, faostat};

/// The window's last year for the origin `year`: the year before it (no look-ahead).
pub fn last(year: i64) -> i64 {
    year - 1
}
/// The first year of crops and metals: FAOSTAT's first, Gouel and Legrand's sample start.
pub const FROM_1961: i64 = 1961;
/// The first year of oil and gas and of coal: EIA International Energy Statistics' first.
pub const FROM_EIA: i64 = 1980;
/// Gouel and Legrand's sample (2017, Table 2), for agriculture's literature check only.
pub const CHECK: (i64, i64) = (1961, 2006);
/// Their coefficient of variation of world production on that sample.
pub const CHECK_CV: f64 = 0.021;
pub const INTL: &str = "INTL.zip";
/// Good 0's crops, Gouel and Legrand's four: name, FAOSTAT item code and kcal per 100 g as
/// produced (FAO, Food Balance Sheets: a handbook, 2001, Annex I; rice as paddy).
pub const CROPS: [(&str, &str, f64); 4] = [
    ("wheat", "15", 334.0),
    ("rice, paddy", "27", 280.0),
    ("maize", "56", 356.0),
    ("soybeans", "236", 335.0),
];
/// The DS140 workbooks of good 5's metals, by commodity, as saved in the cache, and the worksheet
/// that holds the series (from 0). Iron and steel's workbook starts with pig iron, whose unit value
/// is not available; the series is its third worksheet, steel.
pub const DS140: [(&str, &str, usize); 6] = [
    ("aluminum", "ds140-aluminum.xlsx", 0),
    ("copper", "ds140-copper.xlsx", 0),
    ("iron and steel", "ds140-iron-and-steel.xlsx", 2),
    ("lead", "ds140-lead.xlsx", 0),
    ("nickel", "ds140-nickel.xlsx", 0),
    ("zinc", "ds140-zinc.xlsx", 0),
];

/// One stored good's shock size and what it measures.
#[derive(Debug, Clone, PartialEq)]
pub struct Shock {
    pub good: u8,
    /// Per tick (month): sqrt(12) times `sd_annual`.
    pub sigma: f64,
    /// The standard deviation of the annual log series about its trend.
    pub sd_annual: f64,
    /// The robustness figure: the sd of the series' log first differences over sqrt(2).
    pub sd_differenced: f64,
    /// The `sources.toml` id of the data.
    pub source: &'static str,
    pub series: String,
    pub first_year: i64,
    pub last_year: i64,
}

/// The shocks and agriculture's literature check.
#[derive(Debug, Clone, PartialEq)]
pub struct Measured {
    pub shocks: Vec<Shock>,
    /// Gouel and Legrand's coefficient of variation of good 0's series on their sample.
    pub check: f64,
}

/// The series' values at every year from `first` to `last`, an error naming the missing or
/// non-positive.
fn window(series: &ByYear, name: &str, first: i64, last: i64) -> Result<Vec<f64>, String> {
    let bad: Vec<i64> = (first..=last)
        .filter(|y| !series.get(y).is_some_and(|&v| v > 0.0 && v.is_finite()))
        .collect();
    if !bad.is_empty() {
        return Err(format!("{name}: no positive value in {bad:?}"));
    }
    Ok((first..=last).map(|y| series[&y]).collect())
}

/// The least-squares line of `x` (in levels) on the year, at each year.
fn line(x: &[f64]) -> Vec<f64> {
    let n = x.len() as f64;
    let (mt, mx) = ((n - 1.0) / 2.0, x.iter().sum::<f64>() / n);
    let stt: f64 = (0..x.len()).map(|t| (t as f64 - mt).powi(2)).sum();
    let stx: f64 = x
        .iter()
        .enumerate()
        .map(|(t, x)| (t as f64 - mt) * (x - mx))
        .sum();
    (0..x.len())
        .map(|t| mx + stx / stt * (t as f64 - mt))
        .collect()
}

/// The standard deviation of `ln(x / line)`, `line` the least-squares line of `x` in levels on the
/// year (Gouel and Legrand's trend), with n - 2 degrees of freedom (the line's two coefficients);
/// not finite where the line is not positive.
pub fn detrended_sd(x: &[f64]) -> f64 {
    let ssr: f64 = x
        .iter()
        .zip(line(x))
        .map(|(x, l)| libm::log(x / l).powi(2))
        .sum();
    (ssr / (x.len() as f64 - 2.0)).sqrt()
}

/// The standard deviation of `ln x`'s first differences about their mean (n - 2 degrees of
/// freedom: n - 1 differences, one mean) over sqrt(2): the size of i.i.d. deviations about any
/// trend of constant growth.
pub fn differenced_sd(x: &[f64]) -> f64 {
    let d: Vec<f64> = x
        .windows(2)
        .map(|w| libm::log(w[1]) - libm::log(w[0]))
        .collect();
    let m = d.iter().sum::<f64>() / d.len() as f64;
    let ss: f64 = d.iter().map(|d| (d - m).powi(2)).sum();
    (ss / (d.len() as f64 - 1.0) / 2.0).sqrt()
}

/// Gouel and Legrand's measure (2017, section 4.1): the residuals of `x` about its least-squares
/// line in levels, centred on the line's last value and normalised to unit mean; their standard
/// deviation (n - 1 degrees of freedom), so the residuals' sd over the last trend value.
pub fn gouel_legrand_cv(x: &[f64]) -> f64 {
    let l = line(x);
    let ss: f64 = x.iter().zip(&l).map(|(x, l)| (x - l).powi(2)).sum();
    (ss / (x.len() as f64 - 1.0)).sqrt() / l[l.len() - 1]
}

fn shock(
    good: usize,
    x: &[f64],
    (first_year, last_year): (i64, i64),
    source: &'static str,
    series: String,
) -> Result<Shock, String> {
    let sd_annual = detrended_sd(x);
    if !sd_annual.is_finite() {
        return Err(format!(
            "{series}: the trend line is not positive in every year"
        ));
    }
    Ok(Shock {
        good: u8::try_from(good).map_err(|e| e.to_string())?,
        sigma: 12f64.sqrt() * sd_annual,
        sd_annual,
        sd_differenced: differenced_sd(x),
        source,
        series,
        first_year,
        last_year,
    })
}

/// The sum of `parts` at each year of the window, each weighted.
fn weighted(parts: &[(f64, Vec<f64>)]) -> Vec<f64> {
    (0..parts[0].1.len())
        .map(|i| parts.iter().map(|(w, x)| w * x[i]).sum())
        .collect()
}

/// Good 5's world metal production at the unit values of the origin `year` (a Laspeyres quantity
/// index in dollars): each metal's tons times its unit value that year.
fn metals(cache: &Cache, year: i64) -> Result<Vec<f64>, String> {
    let mut parts = Vec::new();
    for (metal, file, sheet) in DS140 {
        let c = ds140::read(&cache.open(file)?, sheet)?;
        let price = *c
            .unit_value
            .get(&year)
            .filter(|p| **p > 0.0)
            .ok_or_else(|| format!("{file}: no {year} unit value of {metal}"))?;
        parts.push((price, window(&c.production, metal, FROM_1961, last(year))?));
    }
    Ok(weighted(&parts))
}

/// Good 0's world production in kcal, on the window ending in `last` and on the literature
/// check's sample.
fn calories(cache: &Cache, last: i64) -> Result<(Vec<f64>, Vec<f64>), String> {
    let items: Vec<&str> = CROPS.iter().map(|(_, item, _)| *item).collect();
    let crops = faostat::series(
        &cache.open(faostat::QCL)?,
        faostat::WORLD,
        &items,
        faostat::PRODUCTION,
    )?;
    let on = |first: i64, last: i64| -> Result<Vec<f64>, String> {
        let parts = CROPS
            .iter()
            .zip(&crops)
            .map(|((name, _, kcal), s)| {
                Ok((
                    kcal * 1e4,
                    window(s, &format!("world {name} production"), first, last)?,
                ))
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(weighted(&parts))
    };
    Ok((on(FROM_1961, last)?, on(CHECK.0, CHECK.1)?))
}

/// The shocks of crops, oil and gas, coal and metals from the sources in `cache` for the origin `year`, and agriculture's
/// check.
pub fn shocks(goods: &Goods, cache: &Cache, year: i64) -> Result<Measured, String> {
    let last = last(year);
    let (food, food_check) = calories(cache, last)?;
    let fuels = eia::world_production(&cache.open(INTL)?)?;
    let fuel = |f: Fuel| -> Result<Vec<f64>, String> {
        let s = fuels
            .get(&f)
            .ok_or_else(|| format!("{INTL}: no world {f:?} production in MTOE"))?;
        window(s, &format!("world {f:?} production"), FROM_EIA, last)
    };
    let (fao, eia) = ((FROM_1961, last), (FROM_EIA, last));
    let span = |(a, b): (i64, i64)| format!("{a} to {b}");
    let crops: Vec<String> = CROPS
        .iter()
        .map(|(name, item, _)| format!("{name} ({item})"))
        .collect();
    let kcal: Vec<String> = CROPS.iter().map(|(_, _, k)| format!("{k}")).collect();
    let metals_named: Vec<&str> = DS140.iter().map(|(m, _, _)| *m).collect();
    Ok(Measured {
        shocks: vec![
            shock(
                goods.crops(),
                &food,
                fao,
                "faostat",
                format!(
                    "FAOSTAT world production of {}, tonnes at {} kcal per 100 g summed, {}",
                    crops.join(", "),
                    kcal.join(", "),
                    span(fao)
                ),
            )?,
            shock(
                goods.oil_gas(),
                &weighted(&[(1.0, fuel(Fuel::Oil)?), (1.0, fuel(Fuel::Gas)?)]),
                eia,
                "eia",
                format!(
                    "EIA world crude oil and dry natural gas production, MTOE summed, {}",
                    span(eia)
                ),
            )?,
            shock(
                goods.coal(),
                &fuel(Fuel::Coal)?,
                eia,
                "eia",
                format!("EIA world coal production, MTOE, {}", span(eia)),
            )?,
            shock(
                goods.metals(),
                &metals(cache, year)?,
                fao,
                "usgs-ds140",
                format!(
                    "USGS DS140 world production of {}, tons at {year} unit values summed, {}",
                    metals_named.join(", "),
                    span(fao)
                ),
            )?,
        ],
        check: gouel_legrand_cv(&food_check),
    })
}

/// The table's columns.
pub fn columns(shocks: &[Shock]) -> Vec<(String, ArrayRef)> {
    let years = |y: fn(&Shock) -> i64| -> ArrayRef {
        Arc::new(UInt32Array::from_iter_values(
            shocks
                .iter()
                .map(|s| u32::try_from(y(s)).expect("a year fits u32")),
        ))
    };
    vec![
        (
            "good".into(),
            Arc::new(UInt8Array::from_iter_values(shocks.iter().map(|s| s.good))),
        ),
        (
            "sigma".into(),
            Arc::new(shocks.iter().map(|s| s.sigma).collect::<Float64Array>()),
        ),
        (
            "sd_annual".into(),
            Arc::new(shocks.iter().map(|s| s.sd_annual).collect::<Float64Array>()),
        ),
        (
            "source".into(),
            Arc::new(StringArray::from_iter_values(
                shocks.iter().map(|s| s.source),
            )),
        ),
        (
            "series".into(),
            Arc::new(StringArray::from_iter_values(
                shocks.iter().map(|s| s.series.as_str()),
            )),
        ),
        ("first_year".into(), years(|s| s.first_year)),
        ("last_year".into(), years(|s| s.last_year)),
    ]
}

/// One line per good with its first-difference robustness figure, and agriculture's literature
/// check: Gouel and Legrand's measure on good 0's series and their sample, against their value.
pub fn report(m: &Measured) -> String {
    let goods: Vec<String> = m
        .shocks
        .iter()
        .map(|s| {
            format!(
                "good {} sigma {:.4} a tick (annual sd {:.4}, first differences {:.4}, {} to {})",
                s.good, s.sigma, s.sd_annual, s.sd_differenced, s.first_year, s.last_year
            )
        })
        .collect();
    format!(
        "supply shocks: {}; agriculture's literature check, Gouel and Legrand's measure on good 0's \
         series {} to {}: {:.4} against their {CHECK_CV}",
        goods.join(", "),
        CHECK.0,
        CHECK.1,
        m.check
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGIN: i64 = 2000;

    fn alternating(t: usize, d: f64) -> f64 {
        if t.is_multiple_of(2) { d } else { -d }
    }

    #[test]
    fn a_trend_in_levels_alone_has_no_spread() {
        let x: Vec<f64> = (0..39).map(|t| 2.0 + 0.05 * t as f64).collect();
        assert!(detrended_sd(&x) < 1e-14, "{}", detrended_sd(&x));
        assert!(gouel_legrand_cv(&x) < 1e-14, "{}", gouel_legrand_cv(&x));
    }

    #[test]
    fn alternating_deviations_about_a_trend_give_their_size() {
        // x = (2 + 0.1 t) exp(+-d): the line fits 2 + 0.1 t times about cosh d, plus a small tilt
        // from the alternation, and the residual sd is close to d.
        let d = 0.05;
        let x: Vec<f64> = (0..39)
            .map(|t| (2.0 + 0.1 * t as f64) * libm::exp(alternating(t, d)))
            .collect();
        let sd = detrended_sd(&x);
        assert!((sd - d).abs() < 0.003, "{sd}");
        let s = shock(0, &x, (1961, 1999), "faostat", String::new()).unwrap();
        assert_eq!(s.sigma, 12f64.sqrt() * sd);
        assert_eq!((s.first_year, s.last_year), (1961, 1999));
    }

    #[test]
    fn first_differences_remove_constant_growth() {
        // ln x = 2 + 0.03 t +- d: the 20 differences are 0.03 +- 2d, ten of each, so their sd
        // about the mean is 2d (times the small-sample factor) and the figure is sqrt(2) d.
        let d = 0.04;
        let x: Vec<f64> = (0..21)
            .map(|t| libm::exp(2.0 + 0.03 * t as f64 + alternating(t, d)))
            .collect();
        let m: f64 = 20.0;
        let want = 2f64.sqrt() * d * (m / (m - 1.0)).sqrt();
        assert!(
            (differenced_sd(&x) - want).abs() < 1e-12,
            "{}",
            differenced_sd(&x)
        );
        let smooth: Vec<f64> = (0..20).map(|t| libm::exp(0.03 * t as f64)).collect();
        assert!(differenced_sd(&smooth) < 1e-14);
    }

    #[test]
    fn the_literature_measure_is_the_residual_sd_over_the_last_trend_value() {
        // x = 100 + 2 t +- c over 46 years: the residuals' sd is close to c and the last trend
        // value close to 190.
        let c = 3.0;
        let x: Vec<f64> = (0..46)
            .map(|t| 100.0 + 2.0 * t as f64 + alternating(t, c))
            .collect();
        let cv = gouel_legrand_cv(&x);
        assert!((cv - c / 190.0).abs() < 0.03 * c / 190.0, "{cv}");
    }

    #[test]
    fn a_trend_line_below_zero_is_an_error() {
        let x = [10.0, 1.0, 0.5, 0.2, 0.1];
        let e = shock(0, &x, (1995, 1999), "faostat", "x".into()).unwrap_err();
        assert!(e.contains("not positive"), "{e}");
    }

    #[test]
    fn a_missing_year_in_the_window_is_an_error() {
        let mut s: ByYear = (FROM_1961..=last(ORIGIN)).map(|y| (y, 1.0)).collect();
        assert_eq!(window(&s, "x", FROM_1961, last(ORIGIN)).unwrap().len(), 39);
        s.remove(&1990);
        s.insert(1991, 0.0);
        let e = window(&s, "x", FROM_1961, last(ORIGIN)).unwrap_err();
        assert!(e.contains("[1990, 1991]"), "{e}");
    }
}
