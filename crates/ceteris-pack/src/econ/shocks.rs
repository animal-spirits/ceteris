//! `econ_supply_shocks.arrow`: the supply-shock size sigma_g (P189) of each competitively stored
//! good under the rational-expectations storage switch (RFC 0419 D2, ADR 0536; RFC 0421): sqrt(12)
//! times the standard deviation of log world production about a linear trend, annual 1980 to
//! 1999, one row per good with the series it measures.

use std::path::Path;
use std::sync::Arc;

use arrow_array::{ArrayRef, Float64Array, StringArray, UInt8Array, UInt32Array};

use crate::read::eia::{self, Fuel};
use crate::read::{ByYear, YEAR, ds140, faostat};

/// The window, the years before the start (no look-ahead).
pub const FIRST: i64 = 1980;
pub const LAST: i64 = 1999;
pub const INTL: &str = "INTL.zip";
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
    /// The `sources.toml` id of the data.
    pub source: &'static str,
    pub series: String,
}

/// The series' values at every year of the window, an error naming the missing or non-positive.
fn window(series: &ByYear, name: &str) -> Result<Vec<f64>, String> {
    let bad: Vec<i64> = (FIRST..=LAST)
        .filter(|y| !series.get(y).is_some_and(|&v| v > 0.0 && v.is_finite()))
        .collect();
    if !bad.is_empty() {
        return Err(format!("{name}: no positive value in {bad:?}"));
    }
    Ok((FIRST..=LAST).map(|y| series[&y]).collect())
}

/// The standard deviation of `ln x` about its least-squares line in the year, with n - 2 degrees
/// of freedom (the line's two coefficients).
pub fn detrended_sd(x: &[f64]) -> f64 {
    let n = x.len() as f64;
    let y: Vec<f64> = x.iter().map(|v| libm::log(*v)).collect();
    let t: Vec<f64> = (0..x.len()).map(|i| i as f64).collect();
    let (mt, my) = (t.iter().sum::<f64>() / n, y.iter().sum::<f64>() / n);
    let stt: f64 = t.iter().map(|t| (t - mt).powi(2)).sum();
    let sty: f64 = t.iter().zip(&y).map(|(t, y)| (t - mt) * (y - my)).sum();
    let b = sty / stt;
    let ssr: f64 = t
        .iter()
        .zip(&y)
        .map(|(t, y)| (y - my - b * (t - mt)).powi(2))
        .sum();
    (ssr / (n - 2.0)).sqrt()
}

fn shock(good: u8, x: &[f64], source: &'static str, series: String) -> Shock {
    let sd_annual = detrended_sd(x);
    Shock {
        good,
        sigma: 12f64.sqrt() * sd_annual,
        sd_annual,
        source,
        series,
    }
}

/// The sum of `parts` at each year of the window, each weighted.
fn weighted(parts: &[(f64, Vec<f64>)]) -> Vec<f64> {
    (0..parts[0].1.len())
        .map(|i| parts.iter().map(|(w, x)| w * x[i]).sum())
        .collect()
}

/// Good 5's world metal production at the unit values of `YEAR` (a Laspeyres quantity index in
/// dollars): each metal's tons times its unit value that year.
fn metals(cache: &Path) -> Result<Vec<f64>, String> {
    let mut parts = Vec::new();
    for (metal, file, sheet) in DS140 {
        let c = ds140::read(&cache.join(file), sheet)?;
        let price = *c
            .unit_value
            .get(&YEAR)
            .filter(|p| **p > 0.0)
            .ok_or_else(|| format!("{file}: no {YEAR} unit value of {metal}"))?;
        parts.push((price, window(&c.production, metal)?));
    }
    Ok(weighted(&parts))
}

/// The shocks of goods 0, 1, 2 and 5 from the sources in `cache`.
pub fn shocks(cache: &Path) -> Result<Vec<Shock>, String> {
    let cereals = faostat::series(
        &cache.join(faostat::QCL),
        faostat::WORLD,
        faostat::CEREALS,
        faostat::PRODUCTION,
    )?;
    let fuels = eia::world_production(&cache.join(INTL))?;
    let fuel = |f: Fuel| -> Result<Vec<f64>, String> {
        let s = fuels
            .get(&f)
            .ok_or_else(|| format!("{INTL}: no world {f:?} production in MTOE"))?;
        window(s, &format!("world {f:?} production"))
    };
    let span = format!("{FIRST} to {LAST}");
    let names: Vec<&str> = DS140.iter().map(|(m, _, _)| *m).collect();
    Ok(vec![
        shock(
            0,
            &window(&cereals, "world cereals production")?,
            "faostat",
            format!("FAOSTAT world production of cereals, primary (item 1717), tonnes, {span}"),
        ),
        shock(
            1,
            &weighted(&[(1.0, fuel(Fuel::Oil)?), (1.0, fuel(Fuel::Gas)?)]),
            "eia",
            format!("EIA world crude oil and dry natural gas production, MTOE summed, {span}"),
        ),
        shock(
            2,
            &fuel(Fuel::Coal)?,
            "eia",
            format!("EIA world coal production, MTOE, {span}"),
        ),
        shock(
            5,
            &metals(cache)?,
            "usgs-ds140",
            format!(
                "USGS DS140 world production of {}, tons at {YEAR} unit values summed, {span}",
                names.join(", ")
            ),
        ),
    ])
}

/// The table's columns.
pub fn columns(shocks: &[Shock]) -> Vec<(String, ArrayRef)> {
    let window = |y: i64| -> ArrayRef {
        Arc::new(UInt32Array::from_iter_values(
            shocks
                .iter()
                .map(|_| u32::try_from(y).expect("a year fits u32")),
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
        ("first_year".into(), window(FIRST)),
        ("last_year".into(), window(LAST)),
    ]
}

/// One line per good, with agriculture's literature check (Gouel and Legrand 2017, Table 2: 0.021
/// a year, 0.0727 a tick).
pub fn report(shocks: &[Shock]) -> String {
    let goods: Vec<String> = shocks
        .iter()
        .map(|s| {
            format!(
                "good {} sigma {:.4} a tick (annual sd {:.4})",
                s.good, s.sigma, s.sd_annual
            )
        })
        .collect();
    format!(
        "supply shocks {FIRST} to {LAST}: {}; agriculture's literature check 0.0727 a tick",
        goods.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trend_alone_has_no_spread() {
        let x: Vec<f64> = (0..20).map(|t| libm::exp(0.5 + 0.03 * t as f64)).collect();
        assert!(detrended_sd(&x) < 1e-14, "{}", detrended_sd(&x));
    }

    #[test]
    fn alternating_deviations_about_a_trend_give_their_size() {
        // ln x = 2 + 0.01 t +- d: the line fits 2 + 0.01 t plus a small tilt from the
        // alternation, and the residual sd is close to d.
        let d = 0.05;
        let x: Vec<f64> = (0..20)
            .map(|t| libm::exp(2.0 + 0.01 * t as f64 + if t % 2 == 0 { d } else { -d }))
            .collect();
        let sd = detrended_sd(&x);
        assert!((sd - d).abs() < 0.003, "{sd}");
        let s = shock(0, &x, "faostat", String::new());
        assert_eq!(s.sigma, 12f64.sqrt() * sd);
    }

    #[test]
    fn a_missing_year_in_the_window_is_an_error() {
        let mut s: ByYear = (FIRST..=LAST).map(|y| (y, 1.0)).collect();
        assert_eq!(window(&s, "x").unwrap().len(), 20);
        s.remove(&1990);
        s.insert(1991, 0.0);
        let e = window(&s, "x").unwrap_err();
        assert!(e.contains("[1990, 1991]"), "{e}");
    }
}
