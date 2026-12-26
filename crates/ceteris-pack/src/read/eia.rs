//! EIA International Energy Statistics bulk file (`INTL.zip`, JSON lines): annual country coal,
//! crude oil, dry gas and petroleum production and consumption in million tonnes of oil
//! equivalent, the calibration source of the spec 07 energy rows (ADR 0357). Only EIA-collected
//! series are read; aggregates (geography codes with `+`) and the world row are left out, except
//! by [`world_production`], which reads the world row alone (the supply-shock sizes, #960).

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::path::Path;

use serde_json::Value;

use super::{ByYear, WINDOW, err, nearest_year, with_member};

const UNIT: &str = "MTOE";
/// The EIA's codes of the world total: `WORL` in the bulk files, `WLD` in older ones.
pub(super) const WORLD: [&str; 2] = ["WORL", "WLD"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fuel {
    Coal,
    Oil,
    Gas,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Flow {
    Production,
    Use,
}

/// INTL product-activity pairs: coal 7, crude oil including lease condensate 57 (production),
/// petroleum and other liquids 5 (use), dry natural gas 26; activity 1 production, 2 consumption.
fn series(product: &str, activity: &str) -> Option<(Fuel, Flow)> {
    Some(match (product, activity) {
        ("7", "1") => (Fuel::Coal, Flow::Production),
        ("7", "2") => (Fuel::Coal, Flow::Use),
        ("57", "1") => (Fuel::Oil, Flow::Production),
        ("5", "2") => (Fuel::Oil, Flow::Use),
        ("26", "1") => (Fuel::Gas, Flow::Production),
        ("26", "2") => (Fuel::Gas, Flow::Use),
        _ => return None,
    })
}

pub(super) fn points(row: &Value) -> ByYear {
    let mut values = ByYear::new();
    for point in row["data"].as_array().into_iter().flatten() {
        let (Some(year), Some(v)) = (
            point[0].as_str().and_then(|y| y.parse::<i64>().ok()),
            point[1].as_f64(),
        ) else {
            continue;
        };
        values.insert(year, v);
    }
    values
}

/// The world's yearly production of each fuel in MTOE: the sum of the country rows of each
/// production series, every year the file holds. The file's own world row is not used: its crude
/// oil row holds about a third of the world's output before 1993 (1,476 MTOE in 1980 against
/// 3,224 summed over countries), a break of coverage, not of production.
pub fn world_production(path: &Path) -> Result<BTreeMap<Fuel, ByYear>, String> {
    with_member(
        path,
        |n| n.ends_with("INTL.txt"),
        |r| {
            let mut out: BTreeMap<Fuel, ByYear> = BTreeMap::new();
            for line in BufReader::new(r).lines() {
                let line = line.map_err(|e| err(path, e))?;
                if !line.contains("-MTOE.A\"") {
                    continue;
                }
                let row: Value = serde_json::from_str(&line).map_err(|e| err(path, e))?;
                let Some(id) = row["series_id"].as_str() else {
                    continue;
                };
                let parts: Vec<&str> = id.strip_prefix("INTL.").unwrap_or(id).split('-').collect();
                let [product, activity, country, unit] = parts[..] else {
                    continue;
                };
                let unit = unit.strip_suffix(".A").unwrap_or(unit);
                let Some((fuel, Flow::Production)) = series(product, activity) else {
                    continue;
                };
                // three letters: a country or a historical entity; the aggregates have more
                if unit == UNIT && country.len() == 3 && !WORLD.contains(&country) {
                    for (year, v) in points(&row) {
                        *out.entry(fuel).or_default().entry(year).or_insert(0.0) += v;
                    }
                }
            }
            Ok(out)
        },
    )
}

/// Nearest-year (within the window of `year`) MTOE by country (ISO 3166 alpha-3 or the EIA code
/// of a historical entity) and series.
pub fn read_intl(path: &Path, year: i64) -> Result<BTreeMap<(String, Fuel, Flow), f64>, String> {
    with_member(
        path,
        |n| n.ends_with("INTL.txt"),
        |r| {
            let mut out = BTreeMap::new();
            for line in BufReader::new(r).lines() {
                let line = line.map_err(|e| err(path, e))?;
                // Cheap filter: the file is 130 MB and almost all rows are other series.
                if !line.contains("-MTOE.A\"") {
                    continue;
                }
                let row: Value = serde_json::from_str(&line).map_err(|e| err(path, e))?;
                let Some(id) = row["series_id"].as_str() else {
                    continue;
                };
                let parts: Vec<&str> = id.strip_prefix("INTL.").unwrap_or(id).split('-').collect();
                let [product, activity, country, unit] = parts[..] else {
                    continue;
                };
                let unit = unit.strip_suffix(".A").unwrap_or(unit);
                let Some(key) = series(product, activity) else {
                    continue;
                };
                if unit != UNIT || country == "WLD" || country.contains('+') {
                    continue;
                }
                let values = points(&row);
                if let Some(v) = nearest_year(&values, year, WINDOW) {
                    out.insert((country.to_owned(), key.0, key.1), v);
                }
            }
            Ok(out)
        },
    )
}
