//! The WPP 2024 abridged life tables and the mortality standard of 2000 (RFC 0483, ADR 0718).

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use ceteris_pack::econ::mortality;
use ceteris_pack::read::wpp::{EDGES, LIFE_TABLE, read_life_tables};
use common::cached;

const HEADER: &str = "SortOrder,LocID,Notes,ISO3_code,ISO2_code,SDMX_code,LocTypeID,LocTypeName,ParentID,Location,VarID,Variant,Time,MidPeriod,SexID,Sex,AgeGrp,AgeGrpStart,AgeGrpSpan,mx,qx,px,lx,dx,Lx,Sx,Tx,ex,ax";

/// Rows of one location's table: ages 0, 1, 5, ..., 100 with lx falling by `step` per edge.
fn rows(loc: i64, iso: &str, year: i64, sex: i64, step: f64) -> Vec<String> {
    let ages = std::iter::once(0)
        .chain(std::iter::once(1))
        .chain((1..=20).map(|i| 5 * i));
    ages.map(|a| {
        let i = if a == 1 { 0.5 } else { f64::from(a) / 5.0 };
        let lx = 100_000.0 - step * i;
        let ex = 70.0 - 3.0 * i + f64::from(sex as u8);
        format!(
            "1,{loc},,{iso},,,4,Country/Area,1,X,2,Medium,{year},{year}.5,{sex},S,{a},{a},5,0,0,0,{lx},0,0,0,0,{ex},0"
        )
    })
    .collect()
}

fn write(dir: &Path, lines: &[String]) -> PathBuf {
    let path = dir.join(LIFE_TABLE);
    let text = std::iter::once(format!("\u{feff}{HEADER}"))
        .chain(lines.iter().cloned())
        .collect::<Vec<_>>()
        .join("\n");
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    std::io::Write::write_all(&mut gz, text.as_bytes()).unwrap();
    fs::write(&path, gz.finish().unwrap()).unwrap();
    path
}

fn sample() -> Vec<String> {
    let mut lines = Vec::new();
    for (loc, iso) in [(900, ""), (4, "AFG")] {
        for sex in [1, 2, 3] {
            for year in [1999, 2000] {
                lines.extend(rows(loc, iso, year, sex, 1000.0 * sex as f64));
            }
        }
    }
    // an aggregate with no ISO code
    lines.extend(rows(5500, "", 2000, 1, 10.0));
    lines
}

#[test]
fn life_tables_of_2000_by_sex_skip_age_1_and_aggregates() {
    let dir = tempfile::tempdir().unwrap();
    let got = read_life_tables(&write(dir.path(), &sample())).unwrap();
    let world = got.world.unwrap();
    assert_eq!(got.countries.keys().collect::<Vec<_>>(), ["AFG"]);
    assert_eq!(world[0].l[0], 1.0);
    assert_eq!(world[0].l[2], 0.98);
    assert_eq!(world[1].l[20], 0.6);
    assert_eq!(world[1].e[20], 12.0);
    assert_eq!(got.countries["AFG"][0].e[3], 62.0);
}

#[test]
fn a_missing_column_or_age_fails_the_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(LIFE_TABLE);
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    std::io::Write::write_all(&mut gz, b"LocID,ISO3_code,Time,SexID,AgeGrpStart,lx\n").unwrap();
    fs::write(&path, gz.finish().unwrap()).unwrap();
    let e = read_life_tables(&path).unwrap_err();
    assert!(e.ends_with("no column ex"), "{e}");

    let mut lines = sample();
    lines.retain(|l| !(l.starts_with("1,4,") && l.contains(",2000,2000.5,2,S,85,")));
    let e = read_life_tables(&write(dir.path(), &lines)).unwrap_err();
    assert!(e.ends_with("AFG sex 1 has no age 85 in 2000"), "{e}");
}

#[test]
fn the_standard_is_the_world_table_row_by_sex_and_age() {
    let dir = tempfile::tempdir().unwrap();
    let got = read_life_tables(&write(dir.path(), &sample())).unwrap();
    let standard = mortality::standard(&got).unwrap();
    let cols = mortality::columns(standard);
    let names: Vec<&str> = cols.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["sex", "age", "l", "e"]);
    assert!(cols.iter().all(|(_, c)| c.len() == 2 * EDGES));
    let mut bad = got;
    bad.world.as_mut().unwrap()[1].l[7] = 0.99;
    assert!(mortality::standard(&bad).is_err());
    bad.world = None;
    assert!(mortality::standard(&bad).unwrap_err().contains("no World"));
}

#[test]
fn wpp_2000_has_a_world_table_and_every_country() {
    let Some(path) = cached(LIFE_TABLE) else {
        return;
    };
    let got = read_life_tables(&path).unwrap();
    let standard = mortality::standard(&got).unwrap();
    // WPP 2024: World e0 in 2000 near 64 for men and 69 for women.
    assert!((60.0..68.0).contains(&standard[0].e[0]), "{standard:?}");
    assert!((65.0..73.0).contains(&standard[1].e[0]), "{standard:?}");
    assert!(got.countries.len() >= 230, "{}", got.countries.len());
}
