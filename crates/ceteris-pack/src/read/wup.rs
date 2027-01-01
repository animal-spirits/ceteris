//! The United Nations' people by degree of urbanisation (World Urbanization Prospects 2025, file F01), which only the P4 gate reads.

use std::collections::BTreeMap;
use std::path::Path;

use super::xlsx::{Row, sheet};

/// The file in the fetch cache.
pub const CITIES_AND_TOWNS: &str = "WUP2025-F01-Degree-of-Urbanization_Pop_by_category.xlsx";

/// The share of people of `year` who live in cities and towns, by ISO code.
pub fn read_urban(path: &Path, year: i64) -> Result<BTreeMap<String, f64>, String> {
    let of = |name: &str| -> Result<BTreeMap<String, f64>, String> {
        people(sheet(path, name)?, year).map_err(|e| format!("{}, {name}: {e}", path.display()))
    };
    let (urban, all) = (of("Cities and Towns")?, of("Total")?);
    Ok((urban.into_iter())
        .filter_map(|(code, n)| Some((code.clone(), n / all.get(&code).filter(|x| **x > 0.0)?)))
        .collect())
}

/// Thousands of people of `year` in the countries among `rows`; the rows of regions have no code of three letters.
fn people(rows: impl Iterator<Item = Row>, year: i64) -> Result<BTreeMap<String, f64>, String> {
    let columns = [format!("{year}"), format!("{year}.0")];
    let mut out = BTreeMap::new();
    for row in rows {
        let Some(code) = row.get("ISO3_Code").and_then(|c| c.text()) else {
            continue;
        };
        let n = (columns.iter().find_map(|c| row.get(c)))
            .and_then(|c| c.to_number())
            .ok_or_else(|| format!("{code} has no people in {year}"))?;
        out.insert(code.to_owned(), n);
    }
    if out.is_empty() {
        return Err("no country".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::xlsx::Cell;
    use super::*;

    #[test]
    fn countries_have_a_code_and_regions_none() {
        let row = |code: Option<&str>, n: f64| -> Row {
            let code = code.map(|c| ("ISO3_Code".to_owned(), Cell::Text(c.into())));
            let n = ("2010.0".to_owned(), Cell::Number(n));
            code.into_iter().chain([n]).collect()
        };
        let rows = || [row(None, 9.0), row(Some("JPN"), 2.0)].into_iter();
        let got = people(rows(), 2010).unwrap();
        assert_eq!(got, BTreeMap::from([("JPN".to_owned(), 2.0)]));
        assert!(people(rows(), 2011).is_err());
    }
}
