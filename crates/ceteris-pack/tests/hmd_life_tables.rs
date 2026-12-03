//! HMD period life tables (#502): the held-out P4 mortality validation source. Its file is read
//! here only, never by the pack build or calibration; its `validation.toml` entry (with `read_by`
//! naming this file) lands once the owner has downloaded and pinned it. With the file
//! in the cache the reader checks each table against its own definitions and reports e0 in 2000;
//! the comparison with the run's mortality follows when the population section is wired.

mod common;

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;

use ceteris_pack::{fetch, sources};

const FILE: &str = "lt_both.zip";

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

/// The rows of one tab or space separated table: lines before the one whose first field is
/// `Year` are titles; columns are found by name; a row with a missing value (".") is skipped.
fn parse(text: &str) -> Result<Vec<Row>, String> {
    let mut lines = text.lines().map(str::split_whitespace);
    let header: Vec<&str> = lines
        .by_ref()
        .find_map(|mut f| (f.next() == Some("Year")).then(|| f.collect()))
        .ok_or("no header line starting with Year")?;
    let column = |name: &str| {
        header
            .iter()
            .position(|&h| h == name)
            .map(|i| i + 1)
            .ok_or(format!("no column {name}"))
    };
    let [age, qx, lx, tx, ex] = ["Age", "qx", "lx", "Tx", "ex"].map(column);
    let (age, qx, lx, tx, ex) = (age?, qx?, lx?, tx?, ex?);
    let mut rows = Vec::new();
    for fields in lines {
        let f: Vec<&str> = fields.collect();
        if f.is_empty() || f.contains(&".") {
            continue;
        }
        let num = |i: usize| -> Result<f64, String> {
            let s = f.get(i).ok_or(format!("short row {f:?}"))?;
            s.parse().map_err(|_| format!("bad number {s} in {f:?}"))
        };
        let year = f[0].parse().map_err(|_| format!("bad year in {f:?}"))?;
        let a = f.get(age).ok_or(format!("short row {f:?}"))?;
        let age = a
            .trim_end_matches('+')
            .parse()
            .map_err(|_| format!("bad age {a}"))?;
        rows.push(Row {
            year,
            age,
            qx: num(qx)?,
            lx: num(lx)?,
            tx: num(tx)?,
            ex: num(ex)?,
        });
    }
    Ok(rows)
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

const SAMPLE: &str = "Australia, Life tables (period 1x1), Total\tLast modified: 01 Jan 2025\n\n  \
Year          Age             mx       qx    ax      lx      dx      Lx       Tx     ex\n  \
2000           0       0.005263 0.005239  0.13  100000     524   99546  7930000  79.30\n  \
2000           1       0.000300 0.000300  0.50   99476      30   99461  7830454  78.72\n  \
2000         110+      .        .         .         .       .       .        .      .\n";

#[test]
fn reader_parses_a_table_and_its_check_names_a_planted_error() {
    let rows = parse(SAMPLE).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!((rows[1].age, rows[1].lx), (1, 99_476.0));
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
        parse("Age 110+\n").unwrap_err(),
        "no header line starting with Year"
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

/// With the file in the cache: every both-sexes period table parses and keeps its definitions;
/// e0 in 2000 is reported per country.
#[test]
fn cached_life_tables_keep_their_definitions() {
    let Some(path) = common::cached(FILE) else {
        return;
    };
    let mut zip = zip::ZipArchive::new(File::open(path).unwrap()).unwrap();
    let mut tables = Vec::new();
    for i in 0..zip.len() {
        let mut member = zip.by_index(i).unwrap();
        let name = member.name().unwrap().into_owned();
        if name.ends_with(".bltper_1x1.txt") {
            let mut text = String::new();
            member.read_to_string(&mut text).unwrap();
            tables.push((name, text));
        }
    }
    assert!(!tables.is_empty(), "no bltper_1x1 tables in {FILE}");
    let mut e0 = Vec::new();
    for (name, text) in tables {
        let rows = parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        if let Some(v) = violation(&rows) {
            panic!("{name}: {v}");
        }
        let country = name.rsplit('/').next().unwrap().split('.').next().unwrap();
        if let Some(r) = rows.iter().find(|r| r.year == 2000 && r.age == 0) {
            e0.push(format!("{country} {:.2}", r.ex));
        }
    }
    eprintln!("HMD e0 in 2000 ({} countries): {}", e0.len(), e0.join(", "));
}
