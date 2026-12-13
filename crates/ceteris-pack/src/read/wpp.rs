//! UN World Population Prospects 2024 abridged life tables (gzip CSV), the source of the 2000
//! mortality tables (RFC 0483, ADR 0718).

use std::collections::BTreeMap;
use std::io::BufReader;
use std::path::Path;

use csv::StringRecord;
use flate2::read::MultiGzDecoder;

use super::{Csv, YEAR, cell, float, int};

/// Abridged life tables to 100 by sex, medium variant, 1950 to 2023.
pub const LIFE_TABLE: &str = "WPP2024_Life_Table_Abridged_Medium_1950-2023.csv.gz";
/// WPP's location id of the World.
const WORLD: i64 = 900;
/// lx radix.
const RADIX: f64 = 100_000.0;
/// Life table edges x = 0, 5, ..., 100.
pub const EDGES: usize = 21;

/// One sex's life table at the edges: survivors l (radix 1) and life expectancy e; e at 100
/// closes the open band.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub l: [f64; EDGES],
    pub e: [f64; EDGES],
}

/// Opens a WPP gzip CSV, several gzip members back to back; rejects oversized records and more
/// than 1 GiB expanded.
fn open(path: &Path) -> Result<Csv<MultiGzDecoder<BufReader<std::fs::File>>>, String> {
    let file = std::fs::File::open(path).map_err(|e| super::err(path, e))?;
    Csv::new_bounded(MultiGzDecoder::new(BufReader::new(file)), path, 1 << 30)
}

/// The `YEAR` life tables by sex (0 male, 1 female): the World's and each country's by ISO
/// code. l is radix 1 at x = 0, 5, ..., 100 (the age-1 row is skipped), e is the life
/// expectancy at x.
#[derive(Debug, Default)]
pub struct LifeTables {
    pub world: Option<[Table; 2]>,
    pub countries: BTreeMap<String, [Table; 2]>,
}

pub fn read_life_tables(path: &Path) -> Result<LifeTables, String> {
    let mut csv = open(path)?;
    let (loc, iso, time, sex, age, lx, ex) = (
        csv.col("LocID")?,
        csv.col("ISO3_code")?,
        csv.col("Time")?,
        csv.col("SexID")?,
        csv.col("AgeGrpStart")?,
        csv.col("lx")?,
        csv.col("ex")?,
    );
    let origin = path.display().to_string();
    let year = YEAR.to_string();
    let empty = || Table {
        l: [f64::NAN; EDGES],
        e: [f64::NAN; EDGES],
    };
    let (mut world, mut countries): (Option<[Table; 2]>, BTreeMap<String, [Table; 2]>) =
        (None, BTreeMap::new());
    let mut row = StringRecord::new();
    while csv.next(&mut row)? {
        if cell(&row, time) != year {
            continue;
        }
        let s = match int(cell(&row, sex), &origin)? {
            1 => 0,
            2 => 1,
            _ => continue,
        };
        let a = int(cell(&row, age), &origin)?;
        if a % 5 != 0 || !(0..=100).contains(&a) {
            continue;
        }
        let code = cell(&row, iso);
        let tables = if int(cell(&row, loc), &origin)? == WORLD {
            world.get_or_insert_with(|| [empty(), empty()])
        } else if code.is_empty() {
            continue;
        } else {
            countries
                .entry(code.to_owned())
                .or_insert_with(|| [empty(), empty()])
        };
        let i = (a / 5) as usize;
        let t = &mut tables[s];
        if !t.l[i].is_nan() {
            return Err(format!(
                "{origin}: {code} sex {s} age {a} repeated in {year}"
            ));
        }
        t.l[i] = float(cell(&row, lx), &origin)? / RADIX;
        t.e[i] = float(cell(&row, ex), &origin)?;
    }
    for (code, tables) in world
        .iter()
        .map(|t| ("World", t))
        .chain(countries.iter().map(|(c, t)| (c.as_str(), t)))
    {
        for (s, t) in tables.iter().enumerate() {
            if let Some(i) = (0..EDGES).find(|&i| t.l[i].is_nan()) {
                return Err(format!(
                    "{origin}: {code} sex {s} has no age {} in {year}",
                    5 * i
                ));
            }
        }
    }
    Ok(LifeTables { world, countries })
}
