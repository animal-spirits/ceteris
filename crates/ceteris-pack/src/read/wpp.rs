//! UN World Population Prospects 2024 (gzip CSV): the abridged life tables, population by age
//! and sex and demographic indicators behind the 2000 population tables (RFC 0483, ADRs 0717
//! to 0719).

use std::collections::BTreeMap;
use std::io::BufReader;
use std::path::Path;

use csv::StringRecord;
use flate2::read::MultiGzDecoder;

use super::{Csv, cell, float, int};

/// Abridged life tables to 100 by sex, medium variant, 1950 to 2023.
pub const LIFE_TABLE: &str = "WPP2024_Life_Table_Abridged_Medium_1950-2023.csv.gz";
/// Population on 1 July by five-year age group and sex, medium variant, 1950 to 2100.
pub const POPULATION: &str = "WPP2024_PopulationByAge5GroupSex_Medium.csv.gz";
/// Demographic indicators by location and year, medium variant, 1950 to 2100.
pub const INDICATORS: &str = "WPP2024_Demographic_Indicators_Medium.csv.gz";
/// Five-year bands 0-4 to 95-99 and the open band 100 and over (RFC 0484).
pub const BANDS: usize = 21;
/// Persons by sex (0 male, 1 female) and band.
pub type BySexBand = [[f64; BANDS]; 2];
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

/// One year's life tables by sex (0 male, 1 female): the World's and each country's by ISO
/// code. l is radix 1 at x = 0, 5, ..., 100 (the age-1 row is skipped), e is the life
/// expectancy at x.
#[derive(Debug, Default)]
pub struct LifeTables {
    pub world: Option<[Table; 2]>,
    pub countries: BTreeMap<String, [Table; 2]>,
}

/// The life tables of `year` in the file at `path` (see [`LifeTables`]).
pub fn read_life_tables(path: &Path, year: i64) -> Result<LifeTables, String> {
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
    let year = year.to_string();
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

/// Persons on 1 July `year` by sex and band, by ISO code; rows without a code are aggregates.
pub fn read_population(path: &Path, year: i64) -> Result<BTreeMap<String, BySexBand>, String> {
    let mut csv = open(path)?;
    let (iso, time, age, male, female) = (
        csv.col("ISO3_code")?,
        csv.col("Time")?,
        csv.col("AgeGrpStart")?,
        csv.col("PopMale")?,
        csv.col("PopFemale")?,
    );
    let origin = path.display().to_string();
    let year = year.to_string();
    let mut out: BTreeMap<String, BySexBand> = BTreeMap::new();
    let mut row = StringRecord::new();
    while csv.next(&mut row)? {
        let code = cell(&row, iso);
        if code.is_empty() || cell(&row, time) != year {
            continue;
        }
        let a = int(cell(&row, age), &origin)?;
        if a % 5 != 0 || !(0..=100).contains(&a) {
            return Err(format!("{origin}: {code} age group {a}"));
        }
        let cells = out.entry(code.to_owned()).or_insert([[f64::NAN; BANDS]; 2]);
        let i = (a / 5) as usize;
        if !cells[0][i].is_nan() {
            return Err(format!("{origin}: {code} age {a} repeated in {year}"));
        }
        // WPP counts in thousands.
        for (s, col) in [male, female].into_iter().enumerate() {
            let n = float(cell(&row, col), &origin)? * 1000.0;
            if !n.is_finite() || n < 0.0 {
                return Err(format!("{origin}: {code} age {a} persons {n}"));
            }
            cells[s][i] = n;
        }
    }
    for (code, cells) in &out {
        if let Some(i) = (0..BANDS).find(|&i| cells[0][i].is_nan()) {
            return Err(format!("{origin}: {code} has no age {} in {year}", 5 * i));
        }
    }
    Ok(out)
}

/// A location's total fertility rate (births per woman) and mean age at childbearing (years).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Births {
    pub tfr: f64,
    pub mac: f64,
}

/// One year's fertility indicators: the World's and each country's by ISO code.
#[derive(Debug, Default)]
pub struct Indicators {
    pub world: Option<Births>,
    pub countries: BTreeMap<String, Births>,
}

/// TFR and MAC of `year` by location; rows without a code, the World's aside, are aggregates.
pub fn read_indicators(path: &Path, year: i64) -> Result<Indicators, String> {
    let mut csv = open(path)?;
    let (loc, iso, time, tfr, mac) = (
        csv.col("LocID")?,
        csv.col("ISO3_code")?,
        csv.col("Time")?,
        csv.col("TFR")?,
        csv.col("MAC")?,
    );
    let origin = path.display().to_string();
    let year = year.to_string();
    let mut out = Indicators::default();
    let mut row = StringRecord::new();
    while csv.next(&mut row)? {
        if cell(&row, time) != year {
            continue;
        }
        let code = cell(&row, iso);
        let world = int(cell(&row, loc), &origin)? == WORLD;
        if !world && code.is_empty() {
            continue;
        }
        let name = if world { "World" } else { code };
        let b = Births {
            tfr: float(cell(&row, tfr), &origin)?,
            mac: float(cell(&row, mac), &origin)?,
        };
        if !(b.tfr.is_finite() && b.tfr > 0.0 && b.mac.is_finite() && b.mac > 0.0) {
            return Err(format!(
                "{origin}: {name} TFR {}, mean age {} in {year}",
                b.tfr, b.mac
            ));
        }
        let repeated = if world {
            out.world.replace(b).is_some()
        } else {
            out.countries.insert(code.to_owned(), b).is_some()
        };
        if repeated {
            return Err(format!("{origin}: {name} repeated in {year}"));
        }
    }
    Ok(out)
}

/// WPP persons over a span of years with the location names and tree, for rates whose
/// denominator is another year's population and whose fallback is a region's (RFC 0483 D6,
/// ADR 0721).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct PopulationYears {
    /// Persons on 1 July by sex and band, by (ISO code, year).
    pub persons: BTreeMap<(String, i64), BySexBand>,
    /// ISO code by WPP `Location` name.
    pub names: BTreeMap<String, String>,
    /// Each ISO code's `LocID`s up WPP's location tree (`ParentID`), the nearest first.
    pub ancestors: BTreeMap<String, Vec<i64>>,
}

/// Persons of the years `years` by ISO code, with each country's name and ancestors. Rows
/// without a code are aggregates: they give the tree and no persons.
pub fn read_population_years(
    path: &Path,
    years: std::ops::RangeInclusive<i64>,
) -> Result<PopulationYears, String> {
    let mut csv = open(path)?;
    let (loc, parent, name, iso, time, age, male, female) = (
        csv.col("LocID")?,
        csv.col("ParentID")?,
        csv.col("Location")?,
        csv.col("ISO3_code")?,
        csv.col("Time")?,
        csv.col("AgeGrpStart")?,
        csv.col("PopMale")?,
        csv.col("PopFemale")?,
    );
    let origin = path.display().to_string();
    let mut out = PopulationYears::default();
    let mut parents: BTreeMap<i64, i64> = BTreeMap::new();
    let mut ids: BTreeMap<String, i64> = BTreeMap::new();
    let mut row = StringRecord::new();
    while csv.next(&mut row)? {
        let year = int(cell(&row, time), &origin)?;
        if !years.contains(&year) {
            continue;
        }
        let id = int(cell(&row, loc), &origin)?;
        // The World's row has no parent.
        if let Ok(p) = int(cell(&row, parent), &origin) {
            parents.insert(id, p);
        }
        let code = cell(&row, iso);
        if code.is_empty() {
            continue;
        }
        let a = int(cell(&row, age), &origin)?;
        if a % 5 != 0 || !(0..=100).contains(&a) {
            return Err(format!("{origin}: {code} age group {a}"));
        }
        ids.insert(code.to_owned(), id);
        out.names
            .insert(cell(&row, name).trim().to_owned(), code.to_owned());
        let cells = out
            .persons
            .entry((code.to_owned(), year))
            .or_insert([[f64::NAN; BANDS]; 2]);
        let i = (a / 5) as usize;
        if !cells[0][i].is_nan() {
            return Err(format!("{origin}: {code} age {a} repeated in {year}"));
        }
        // WPP counts in thousands.
        for (s, col) in [male, female].into_iter().enumerate() {
            let n = float(cell(&row, col), &origin)? * 1000.0;
            if !n.is_finite() || n < 0.0 {
                return Err(format!("{origin}: {code} age {a} persons {n}"));
            }
            cells[s][i] = n;
        }
    }
    for ((code, year), cells) in &out.persons {
        if let Some(i) = (0..BANDS).find(|&i| cells[0][i].is_nan()) {
            return Err(format!("{origin}: {code} has no age {} in {year}", 5 * i));
        }
    }
    for (code, id) in ids {
        let mut chain = Vec::new();
        let mut at = id;
        while let Some(&p) = parents.get(&at) {
            // A tree has no cycle; a file with one stops here.
            if p == at || chain.contains(&p) {
                break;
            }
            chain.push(p);
            at = p;
        }
        out.ancestors.insert(code, chain);
    }
    Ok(out)
}
