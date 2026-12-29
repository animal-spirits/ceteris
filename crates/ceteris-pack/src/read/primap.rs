//! PRIMAP-hist (`primap-hist`): each country's yearly emissions of CO2, methane and nitrous oxide
//! by IPCC 2006 category, as the countries report them first (scenario HISTCR), in gigagrams.
//! International aviation and shipping are not in it.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use csv::StringRecord;

use super::{Csv, cell, err, float};

/// The file with every digit, the only one with land use.
pub const FILE: &str = "Guetschow_et_al_2024a-PRIMAP-hist_v2.6_final_no_rounding_13-Sep-2024.csv";

/// The gases read, by the file's names for them.
pub const GASES: [&str; 3] = ["CO2", "CH4", "N2O"];

/// The scenario that takes what a country reports before what others estimate for it.
const SCENARIO: &str = "HISTCR";

/// Gigagrams a year of [`GASES`] by (economy, category), ISO alpha-3.
pub type ByCategory = BTreeMap<(String, String), [f64; GASES.len()]>;

/// The emissions of `categories` in `year`, or their mean over the years from `since` to `year`. A
/// gas the file has no value for is 0.
///
/// # Errors
///
/// A file without one of its columns, and a gas in another unit.
pub fn read(path: &Path, categories: &[&str], since: i64, year: i64) -> Result<ByCategory, String> {
    let file = File::open(path).map_err(|e| err(path, e))?;
    read_from(BufReader::new(file), path, categories, since, year)
}

fn read_from(
    input: impl Read,
    path: &Path,
    categories: &[&str],
    since: i64,
    year: i64,
) -> Result<ByCategory, String> {
    let mut csv = Csv::new(input, path)?;
    // the names carry the terminology in brackets, which the file's versions write differently
    let column = |name: &str| {
        let found = csv.header().iter().position(|h| {
            h.strip_prefix(name)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(" ("))
        });
        found.ok_or_else(|| err(path, format!("no column {name}")))
    };
    let [scenario, area, category, entity, unit] =
        ["scenario", "area", "category", "entity", "unit"].map(column);
    let (scenario, area, category) = (scenario?, area?, category?);
    let (entity, unit) = (entity?, unit?);
    let years = (since..=year)
        .map(|y| column(&y.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    let mut out = ByCategory::new();
    let mut row = StringRecord::new();
    while csv.next(&mut row)? {
        let kind = cell(&row, category);
        let gas = GASES.iter().position(|g| *g == cell(&row, entity));
        let Some(gas) = gas.filter(|_| categories.contains(&kind)) else {
            continue;
        };
        if cell(&row, scenario) != SCENARIO {
            continue;
        }
        let expected = format!("{} * gigagram / a", GASES[gas]);
        if cell(&row, unit) != expected {
            let found = cell(&row, unit);
            return Err(err(
                path,
                format!("{} in {found}, not {expected}", GASES[gas]),
            ));
        }
        let mut values = Vec::new();
        for &y in &years {
            if !cell(&row, y).is_empty() {
                values.push(float(cell(&row, y), "PRIMAP-hist")?);
            }
        }
        if !values.is_empty() {
            let mean = values.iter().sum::<f64>() / values.len() as f64;
            let key = (cell(&row, area).to_owned(), kind.to_owned());
            out.entry(key).or_default()[gas] = mean;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "source,scenario (PRIMAP),provenance,area (ISO3),entity,unit,category (IPCC2006),1999,2000\n";

    fn read(rows: &str) -> Result<ByCategory, String> {
        let text = format!("{HEAD}{rows}");
        read_from(
            text.as_bytes(),
            Path::new("primap"),
            &["1.A", "4"],
            1999,
            2000,
        )
    }

    #[test]
    fn the_reported_scenario_gives_each_gas_by_country_and_category() {
        let got = read(
            "P,HISTCR,m,AAA,CO2,CO2 * gigagram / a,1.A,80,100\n\
             P,HISTTP,m,AAA,CO2,CO2 * gigagram / a,1.A,900,900\n\
             P,HISTCR,m,AAA,CH4,CH4 * gigagram / a,1.A,,2\n\
             P,HISTCR,m,AAA,CO2,CO2 * gigagram / a,1,500,500\n\
             P,HISTCR,m,AAA,KYOTOGHG (AR6GWP100),CO2 * gigagram / a,4,7,7\n\
             P,HISTCR,m,BBB,N2O,N2O * gigagram / a,4,1,3\n",
        )
        .unwrap();
        let key = |a: &str, k: &str| (a.to_owned(), k.to_owned());
        assert_eq!(
            got,
            BTreeMap::from([
                (key("AAA", "1.A"), [90.0, 2.0, 0.0]),
                (key("BBB", "4"), [0.0, 0.0, 2.0]),
            ])
        );
    }

    #[test]
    fn another_unit_is_refused() {
        let e = read("P,HISTCR,m,AAA,CO2,C * gigagram / a,1.A,1,1\n").unwrap_err();
        assert!(e.contains("CO2 in C * gigagram / a"), "{e}");
    }
}
