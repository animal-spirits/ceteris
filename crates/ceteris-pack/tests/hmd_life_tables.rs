//! HMD period life tables (#502): the held-out P4 mortality validation source. Its file is read
//! here only, never by the pack build or calibration; its `validation.toml` entry has `read_by`
//! naming this file. With the file in the cache the reader checks each population's table
//! against its own definitions and reports e0 in 2000; the comparison with the run's mortality
//! follows when the population section is wired.

mod common;

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;

use ceteris_pack::{fetch, sources};

/// The owner's all-statistics download from mortality.org (manual: the site has a login).
const FILE: &str = "hmd_statistics_20261111.zip";
/// Both sexes, period, 1-year ages by 1-year periods: every population in one table.
const TABLE: &str = "lt_both/bltper_1x1/bltper_1x1.txt";

/// One life-table row: year, age (the open interval 110+ as 110), q(x), l(x), T(x), e(x).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Row {
    year: u32,
    age: u32,
    qx: f64,
    lx: f64,
    tx: f64,
    ex: f64,
}

/// The rows of a combined table, by population (its first column): lines before the one whose
/// first field is `PopName` are titles; columns are found by name; a row with a missing value
/// (".") is skipped.
fn parse(text: &str) -> Result<BTreeMap<String, Vec<Row>>, String> {
    let mut lines = text.lines().map(str::split_whitespace);
    let header: Vec<&str> = lines
        .by_ref()
        .find_map(|mut f| (f.next() == Some("PopName")).then(|| f.collect()))
        .ok_or("no header line starting with PopName")?;
    let column = |name: &str| {
        header
            .iter()
            .position(|&h| h == name)
            .map(|i| i + 1)
            .ok_or(format!("no column {name}"))
    };
    let [year, age, qx, lx, tx, ex] = ["Year", "Age", "qx", "lx", "Tx", "ex"].map(column);
    let (year, age, qx, lx, tx, ex) = (year?, age?, qx?, lx?, tx?, ex?);
    let mut tables: BTreeMap<String, Vec<Row>> = BTreeMap::new();
    for fields in lines {
        let f: Vec<&str> = fields.collect();
        if f.is_empty() || f.contains(&".") {
            continue;
        }
        let num = |i: usize| -> Result<f64, String> {
            let s = f.get(i).ok_or(format!("short row {f:?}"))?;
            s.parse().map_err(|_| format!("bad number {s} in {f:?}"))
        };
        let y = f.get(year).ok_or(format!("short row {f:?}"))?;
        let year = y.parse().map_err(|_| format!("bad year {y} in {f:?}"))?;
        let a = f.get(age).ok_or(format!("short row {f:?}"))?;
        let age = a
            .trim_end_matches('+')
            .parse()
            .map_err(|_| format!("bad age {a}"))?;
        tables.entry(f[0].to_owned()).or_default().push(Row {
            year,
            age,
            qx: num(qx)?,
            lx: num(lx)?,
            tx: num(tx)?,
            ex: num(ex)?,
        });
    }
    Ok(tables)
}

/// Why a table breaks its own definitions, or None: q(x) in [0, 1], radix l(0) = 100,000, l(x)
/// not rising with age, and e(x) = T(x) / l(x) to the rounding of the printed figures.
fn violation(rows: &[Row]) -> Option<String> {
    let mut by_year: BTreeMap<u32, Vec<&Row>> = BTreeMap::new();
    for r in rows {
        by_year.entry(r.year).or_default().push(r);
    }
    for (year, table) in by_year {
        if table.first().map(|r| (r.age, r.lx)) != Some((0, 100_000.0)) {
            return Some(format!("{year}: does not open at age 0 with l(0) = 100000"));
        }
        for pair in table.windows(2) {
            if pair[1].lx > pair[0].lx {
                return Some(format!("{year}: l({}) rises", pair[1].age));
            }
        }
        for r in &table {
            // e(x) printed to 0.01, T(x) and l(x) to whole persons
            let printed = 0.005 + 0.5 * (1.0 + r.ex) / r.lx;
            if !(0.0..=1.0).contains(&r.qx) || (r.lx > 0.0 && (r.tx / r.lx - r.ex).abs() > printed)
            {
                return Some(format!("{year} age {}: {r:?}", r.age));
            }
        }
    }
    None
}

const SAMPLE: &str = "Life tables (period 1x1), Total \tLast modified: 11 Nov 2026; Methods Protocol: v6 (2017) \n\n\
PopName    Year          Age         mx       qx    ax      lx      dx      Lx       Tx     ex\n\
AUS        2000           0      0.005263 0.005239  0.13  100000     524   99546  7930000  79.30\n\
AUS        2000           1      0.000300 0.000300  0.50   99476      30   99461  7830454  78.72\n\
AUS        2000         110+     .        .         .         .       .       .        .      .\n\
CHE        2000           0      0.004900 0.004880  0.10  100000     488   99561  7998000  79.98\n";

#[test]
fn reader_parses_a_table_and_its_check_names_a_planted_error() {
    let tables = parse(SAMPLE).unwrap();
    assert_eq!(tables.keys().collect::<Vec<_>>(), ["AUS", "CHE"]);
    assert_eq!(tables["CHE"][0].ex, 79.98);
    let rows = tables["AUS"].clone();
    assert_eq!(rows.len(), 2);
    assert_eq!((rows[1].year, rows[1].age, rows[1].lx), (2000, 1, 99_476.0));
    assert_eq!(violation(&rows), None);
    let mut bad = rows.clone();
    bad[1].ex = 80.0;
    assert!(violation(&bad).unwrap().contains("age 1"));
    let mut bad = rows.clone();
    bad[1].lx = 100_001.0;
    assert!(violation(&bad).is_some());
    let mut bad = rows;
    bad[0].qx = 1.5;
    assert!(violation(&bad).is_some());
    assert!(parse("no header\n1 2 3\n").is_err());
    assert_eq!(
        parse("Year Age 110+\n").unwrap_err(),
        "no header line starting with PopName"
    );
}

/// The held-out rule of RFC 0314 for HMD: a report-only validation source, absent from the pack
/// build; once its file is listed, only this test reads it. The manifest check holds for the whole
/// repository.
#[test]
fn hmd_never_feeds_calibration() {
    let root = sources::workspace_root();
    assert!(!sources::pack_sources(&root).unwrap().contains("hmd"));
    for e in fetch::validation_entries(&root).unwrap() {
        assert_eq!(e.source == "hmd", e.name == FILE, "{e:?}");
    }
    let problems = sources::problems(&root, None).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    let manifest =
        std::fs::read_to_string(root.join(sources::CONFIG_DIR).join("sources.toml")).unwrap();
    let entry = manifest
        .split("[[source]]")
        .find(|b| b.contains("id = \"hmd\""))
        .unwrap();
    assert!(entry.contains("use = \"validation\"") && entry.contains("holdout = \"R\""));
}

/// With the file in the cache: every population's both-sexes period table parses and keeps its
/// definitions; e0 in 2000 is reported per population.
#[test]
fn cached_life_tables_keep_their_definitions() {
    let Some(path) = common::cached(FILE) else {
        return;
    };
    let mut zip = zip::ZipArchive::new(File::open(path).unwrap()).unwrap();
    let mut text = None;
    for i in 0..zip.len() {
        let mut member = zip.by_index(i).unwrap();
        if member.name().unwrap() == TABLE {
            let mut t = String::new();
            member.read_to_string(&mut t).unwrap();
            text = Some(t);
        }
    }
    let text = text.unwrap_or_else(|| panic!("no {TABLE} in {FILE}"));
    let tables = parse(&text).unwrap_or_else(|e| panic!("{TABLE}: {e}"));
    assert!(!tables.is_empty(), "no populations in {TABLE}");
    let mut e0 = Vec::new();
    for (pop, rows) in &tables {
        if let Some(v) = violation(rows) {
            panic!("{pop}: {v}");
        }
        if let Some(r) = rows.iter().find(|r| r.year == 2000 && r.age == 0) {
            e0.push(format!("{pop} {:.2}", r.ex));
        }
    }
    eprintln!(
        "HMD e0 in 2000 ({} of {} populations): {}",
        e0.len(),
        tables.len(),
        e0.join(", ")
    );
}
