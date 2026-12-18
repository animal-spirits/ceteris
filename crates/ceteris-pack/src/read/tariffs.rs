//! Trade agreements in force at the pack's origin: the CEPII gravity RTA flags and the World Bank
//! Deep Trade Agreements pair list.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use csv::StringRecord;

use super::xlsx::{self, Cell};
use super::{Csv, cell, float, int, with_member};

/// CEPII gravity package.
pub const GRAVITY: &str = "Gravity_csv_V202211.zip";
/// World Bank DTA 1.0 horizontal content workbook.
pub const DTA: &str = "DTA 1.0 - Horizontal Content (v2).xlsx";
/// CEPII rta_type codes that remove tariffs on goods: customs unions and free trade agreements,
/// with or without an EIA.
pub const CEPII_FREE: [i64; 4] = [1, 2, 4, 5];
/// DTA agreement types that remove tariffs on goods.
pub const DTA_FREE: [&str; 4] = ["CU", "CU & EIA", "FTA", "FTA & EIA"];

/// Pairs of source codes.
pub type Pairs = BTreeSet<(String, String)>;

/// pyarrow's default null spellings, which its float columns read as null.
const NULLS: [&str; 17] = [
    "", "#N/A", "#N/A N/A", "#NA", "-1.#IND", "-1.#QNAN", "-NaN", "-nan", "1.#IND", "1.#QNAN",
    "N/A", "NA", "NULL", "NaN", "n/a", "nan", "null",
];

/// Source code pairs with a goods FTA or customs union flagged in force in both the year before
/// `year` and `year`.
pub fn read_cepii(path: &Path, year: i64) -> Result<Pairs, String> {
    let origin = path.display().to_string();
    let (last, this) = ((year - 1).to_string(), year.to_string());
    let (mut before, mut now) = (Pairs::new(), Pairs::new());
    with_member(
        path,
        |n| n.starts_with("Gravity_V"),
        |member| {
            let mut csv = Csv::new(member, path)?;
            let [at, o, d, fta, rta] =
                ["year", "iso3_o", "iso3_d", "fta_wto", "rta_type"].map(|c| csv.col(c));
            let (at, o, d, fta, rta) = (at?, o?, d?, fta?, rta?);
            let number = |text: &str| -> Result<Option<f64>, String> {
                if NULLS.contains(&text) {
                    Ok(None)
                } else {
                    float(text, &origin).map(Some)
                }
            };
            let mut row = StringRecord::new();
            while csv.next(&mut row)? {
                let y = cell(&row, at);
                let set = if y == last {
                    &mut before
                } else if y == this {
                    &mut now
                } else {
                    continue;
                };
                if number(cell(&row, fta))? != Some(1.0) {
                    continue;
                }
                if let Some(t) = number(cell(&row, rta))?
                    && CEPII_FREE.contains(&(t.trunc() as i64))
                {
                    set.insert((cell(&row, o).to_owned(), cell(&row, d).to_owned()));
                }
            }
            Ok(())
        },
    )?;
    Ok(before.intersection(&now).cloned().collect())
}

/// One CEPII gravity row: origin and destination ISO3 codes, the population-weighted harmonic
/// distance (km) and contiguity, NaN where empty.
#[derive(Clone, Debug, PartialEq)]
pub struct Distance {
    pub iso3_o: String,
    pub iso3_d: String,
    pub distw: f64,
    pub contig: f64,
}

/// The CEPII gravity rows of `year`, in file order.
pub fn read_distances(path: &Path, year: i64) -> Result<Vec<Distance>, String> {
    let origin = path.display().to_string();
    let mut out = Vec::new();
    with_member(
        path,
        |n| n.starts_with("Gravity_V"),
        |member| {
            let mut csv = Csv::new(member, path)?;
            let [y, o, d, dist, contig] =
                ["year", "iso3_o", "iso3_d", "distw_harmonic", "contig"].map(|c| csv.col(c));
            let (y, o, d, dist, contig) = (y?, o?, d?, dist?, contig?);
            let number = |text: &str| -> Result<f64, String> {
                if NULLS.contains(&text) {
                    Ok(f64::NAN)
                } else {
                    float(text, &origin)
                }
            };
            let mut row = StringRecord::new();
            while csv.next(&mut row)? {
                let text = cell(&row, y);
                if NULLS.contains(&text) || int(text, &origin)? != year {
                    continue;
                }
                out.push(Distance {
                    iso3_o: cell(&row, o).to_owned(),
                    iso3_d: cell(&row, d).to_owned(),
                    distw: number(cell(&row, dist))?,
                    contig: number(cell(&row, contig))?,
                });
            }
            Ok(())
        },
    )?;
    Ok(out)
}

/// Source code pairs in a goods FTA or customs union in force on 1 January of `year` (World Bank
/// DTA pair list).
///
/// A pair listed for `year` is in force on 1 January when it is also listed for an earlier year,
/// or when its agreement entered into force on 1 January of `year`.
pub fn read_dta(path: &Path, year: i64) -> Result<Pairs, String> {
    let origin = path.display().to_string();
    // the DTA workbook gives dates as Excel serials
    let new_year = xlsx::serial(year, 1, 1);
    let year = year as f64;
    let mut entry: BTreeMap<i64, f64> = BTreeMap::new();
    for r in xlsx::sheet(path, "Agreements")? {
        if let (Some(Cell::Number(id)), Some(Cell::Number(date))) =
            (r.get("WB ID"), r.get("Date of Entry into Force (G)"))
        {
            entry.insert(id.trunc() as i64, *date);
        }
    }
    let mut first: BTreeMap<(String, String, i64), f64> = BTreeMap::new();
    let mut listed = BTreeSet::new();
    for r in xlsx::sheet(path, "Bilateral Information")? {
        let Some(Cell::Number(listed_in)) = r.get("year") else {
            continue;
        };
        let free = r
            .get("type")
            .and_then(Cell::text)
            .is_some_and(|t| DTA_FREE.contains(&t));
        if !free || *listed_in > year {
            continue;
        }
        let text = |name: &str| {
            r.get(name)
                .map(Cell::to_text)
                .ok_or_else(|| format!("{origin}: row without {name}"))
        };
        let wbid = match r.get("WBID") {
            Some(Cell::Number(x)) => x.trunc() as i64,
            Some(Cell::Text(t)) => int(t, &origin)?,
            None => return Err(format!("{origin}: row without WBID")),
        };
        let key = (text("iso1")?, text("iso2")?, wbid);
        let f = first.entry(key.clone()).or_insert(f64::INFINITY);
        *f = f.min(*listed_in);
        if *listed_in == year {
            listed.insert(key);
        }
    }
    Ok(listed
        .into_iter()
        .filter(|key| first[key] < year || entry.get(&key.2) == Some(&new_year))
        .map(|(a, b, _)| (a, b))
        .collect())
}
