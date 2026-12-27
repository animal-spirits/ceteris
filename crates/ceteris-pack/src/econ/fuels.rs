//! `econ_energy_wedges` (RFC 0582): what each country takes in fuel taxes, or pays in fuel
//! subsidies, in the origin year, over GDP. The tax on a litre is the pump price less the VAT in
//! it and less the untaxed price; below that price it is a subsidy.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use arrow_array::{ArrayRef, BooleanArray, Float64Array, UInt32Array};

use super::fiscal::{VAT_RATES, vat_rates};
use super::people::country_donor;
use super::shocks::INTL;
use crate::cache::Cache;
use crate::read::fuel::{FUELS, read_archive, read_use};
use crate::read::people::{Observed, parts};
use crate::read::wdi::Names;
use crate::sources::{dated_config, dated_path};

/// The written table.
pub const TABLE: &str = "econ_energy_wedges.arrow";

/// The untaxed prices of the survey, `fuel_prices_Y.toml` for the origin Y.
const UNTAXED: &str = "fuel_prices";

/// The survey's two series in the last release of the World Development Indicators that has them.
const PRICES: [&str; FUELS] = ["EP.PMP.SGAS.CD", "EP.PMP.DESL.CD"];

/// The file of one series.
pub fn file(series: &str) -> String {
    format!("wdi202407_{series}.json")
}

/// The EIA's codes for states that split later, by the part that carries their use here.
const FORMER: [(&str, &str); 3] = [("SCG", "SRB"), ("SUD", "SDN"), ("ANT", "CUW")];

/// The sources for one origin.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inputs {
    /// US dollars a litre at the pump by economy, gasoline and diesel.
    pub price: [BTreeMap<String, f64>; FUELS],
    /// US dollars a litre without taxes.
    pub untaxed: [f64; FUELS],
    /// Litres used in the year by economy.
    pub used: BTreeMap<String, [f64; FUELS]>,
    /// Standard VAT rate by economy, percent.
    pub vat: BTreeMap<String, f64>,
}

/// One country's row.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Row {
    /// Fuel taxes less fuel subsidies over GDP.
    pub fuels: f64,
    /// The ratio is the donor's.
    pub imputed: bool,
}

/// The sources from the cache for the origin `year`. `None` where a price file is not cached or
/// the origin has no untaxed prices (ADR 0983's rule for a table without its files).
///
/// # Errors
///
/// A source that cannot be read, or an untaxed price that is no price.
pub fn load(cache: &Cache, root: &Path, year: i64) -> Result<Option<Inputs>, String> {
    if ![UNTAXED, VAT_RATES]
        .iter()
        .all(|s| dated_path(root, s, year).exists())
    {
        return Ok(None);
    }
    let files = PRICES.map(file);
    let Some(paths) = cache.open_together(&[&files[0], &files[1], INTL])? else {
        return Ok(None);
    };
    let table: toml::Table = dated_config(root, UNTAXED, year)?
        .parse()
        .map_err(|e| format!("{UNTAXED}: {e}"))?;
    let untaxed = |fuel: &str| {
        table
            .get(fuel)
            .and_then(toml::Value::as_float)
            .filter(|p| *p > 0.0)
            .ok_or_else(|| format!("{UNTAXED}: no price of {fuel}"))
    };
    Ok(Some(Inputs {
        price: [
            read_archive(&paths[0], PRICES[0])?,
            read_archive(&paths[1], PRICES[1])?,
        ],
        untaxed: [untaxed("gasoline")?, untaxed("diesel")?],
        used: read_use(&paths[2], year)?,
        vat: vat_rates(&dated_config(root, VAT_RATES, year)?)?,
    }))
}

/// Rows by index into `countries` (code, sovereign) on their `gdp` in US dollars, and a summary.
/// A country without both prices or without use takes its donor's ratio, flagged.
///
/// # Errors
///
/// A country without a ratio of its own and without a donor.
pub fn rows(
    inputs: &Inputs,
    countries: &[(String, String)],
    gdp: &BTreeMap<String, f64>,
    iso: &Names,
    obs: &Observed,
) -> Result<(Vec<Row>, String), String> {
    let own = |code: &str| -> Option<f64> {
        let mut parts = parts(code, iso);
        for (former, part) in FORMER {
            if parts.iter().any(|p| p == part) {
                parts.push(former.to_owned());
            }
        }
        let vat = parts.iter().find_map(|p| inputs.vat.get(p)).unwrap_or(&0.0);
        let mut taxes = 0.0;
        for f in 0..FUELS {
            let price = parts.iter().find_map(|p| inputs.price[f].get(p))?;
            let used: f64 = parts
                .iter()
                .filter_map(|p| inputs.used.get(p))
                .map(|u| u[f])
                .sum();
            taxes += used * (price / (1.0 + vat / 100.0) - inputs.untaxed[f]);
        }
        let used = parts.iter().any(|p| inputs.used.contains_key(p));
        let gdp = gdp.get(code).filter(|y| **y > 0.0)?;
        used.then_some(taxes / gdp)
    };
    let mut ratio: BTreeMap<String, f64> = BTreeMap::new();
    for (code, _) in countries {
        if let Some(r) = own(code) {
            // donors are looked up by the source codes
            for part in parts(code, iso) {
                ratio.insert(part, r);
            }
        }
    }
    let mut out = Vec::with_capacity(countries.len());
    let mut imputed = Vec::new();
    for (code, sovereign) in countries {
        out.push(match own(code) {
            Some(fuels) => Row {
                fuels,
                imputed: false,
            },
            None => {
                imputed.push(code.as_str());
                let donor = country_donor(code, sovereign, &ratio, obs, iso)
                    .map_err(|e| format!("fuel taxes: {code}: {e}"))?;
                Row {
                    fuels: ratio[&donor],
                    imputed: true,
                }
            }
        });
    }
    let subsidise: Vec<&str> = countries
        .iter()
        .zip(&out)
        .filter(|(_, r)| r.fuels < 0.0 && !r.imputed)
        .map(|((c, _), _)| c.as_str())
        .collect();
    let mut own: Vec<f64> = out.iter().filter(|r| !r.imputed).map(|r| r.fuels).collect();
    own.sort_by(f64::total_cmp);
    let report = format!(
        "fuel taxes: {:.2}% of GDP in the median of {} countries; subsidies in {}; donors for {}",
        100.0 * own.get(own.len() / 2).copied().unwrap_or(0.0),
        own.len(),
        subsidise.join(" "),
        imputed.join(" "),
    );
    Ok((out, report))
}

/// The table's columns, one row a country.
pub fn columns(rows: &[Row]) -> Vec<(String, ArrayRef)> {
    let n = rows.len() as u32;
    let fuels = rows.iter().map(|r| r.fuels);
    let imputed: Vec<bool> = rows.iter().map(|r| r.imputed).collect();
    vec![
        (
            "country".into(),
            Arc::new(UInt32Array::from_iter_values(0..n)) as ArrayRef,
        ),
        (
            "fuels".into(),
            Arc::new(Float64Array::from_iter_values(fuels)),
        ),
        (
            "fuels_imputed".into(),
            Arc::new(BooleanArray::from(imputed)),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A taxes both fuels under a VAT, B sells below the untaxed price, C has no diesel price.
    #[test]
    fn the_tax_is_the_price_less_vat_less_the_untaxed_price() {
        let map = |x: &[(&str, f64)]| x.iter().map(|&(k, v)| (k.to_owned(), v)).collect();
        let inputs = Inputs {
            price: [
                map(&[("AAA", 0.96), ("BBB", 0.12), ("CCC", 0.5)]),
                map(&[("AAA", 0.72), ("BBB", 0.10)]),
            ],
            untaxed: [0.32, 0.30],
            used: BTreeMap::from([
                ("AAA".to_owned(), [100.0, 50.0]),
                ("BBB".to_owned(), [10.0, 20.0]),
                ("CCC".to_owned(), [1.0, 1.0]),
            ]),
            vat: map(&[("AAA", 20.0)]),
        };
        let codes = ["AAA", "BBB", "CCC"];
        let countries: Vec<(String, String)> =
            codes.iter().map(|c| ((*c).into(), (*c).into())).collect();
        let gdp = map(&[("AAA", 1_000.0), ("BBB", 100.0), ("CCC", 100.0)]);
        let mut obs = Observed::default();
        for (c, y) in [("AAA", 20_000.0), ("BBB", 2_000.0), ("CCC", 3_000.0)] {
            obs.region.insert(c.into(), "R".into());
            obs.gdp_per_capita.insert(c.into(), y);
        }
        let (got, report) = rows(&inputs, &countries, &gdp, &Names::default(), &obs).unwrap();
        // 100 (0.96 / 1.2 - 0.32) + 50 (0.72 / 1.2 - 0.30) = 63 over 1,000
        assert!((got[0].fuels - 0.063).abs() < 1e-12);
        // 10 (0.12 - 0.32) + 20 (0.10 - 0.30) = -6 over 100
        assert!((got[1].fuels + 0.06).abs() < 1e-12);
        assert_eq!((got[0].imputed, got[1].imputed), (false, false));
        // the donor is the one of the region with the closest income
        assert_eq!((got[2].fuels, got[2].imputed), (got[1].fuels, true));
        assert!(
            report.contains("subsidies in BBB; donors for CCC"),
            "{report}"
        );
        assert!(columns(&got).iter().all(|c| c.1.len() == 3));
    }
}
