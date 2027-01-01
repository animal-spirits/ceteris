//! The supply-shock sizes of the stored goods (P189, RFCs 0421, 0424) and their readers: FAOSTAT
//! world crop production, EIA world fuel production and USGS DS140 metal workbooks.

mod common;

use std::path::Path;

use ceteris_pack::econ::goods::TEN;
use ceteris_pack::econ::shocks::{
    self, CHECK, CROPS, DS140, FROM_1961, FROM_EIA, INTL, gouel_legrand_cv,
};
use ceteris_pack::read::eia::{Fuel, world_production};
use ceteris_pack::read::{ds140, faostat};
use common::{V, approx, write_rows, write_zip};

/// The origin year of the fixtures and of the 2000 pack.
const ORIGIN: i64 = 2000;

/// `a (1 + 0.02 t) exp(d)` for t = 0.. from `first` to `last`, `d` alternating in sign: a line
/// in levels with deviations of size `d` in logs.
fn series(a: f64, d: f64, first: i64, last: i64) -> Vec<(i64, f64)> {
    (first..=last)
        .map(|y| {
            let t = (y - first) as f64;
            let s = if (y - first) % 2 == 0 { d } else { -d };
            (y, a * (1.0 + 0.02 * t) * libm::exp(s))
        })
        .collect()
}

/// A QCL file with each of good 0's crops on `series(scale, d, 1961, 2006)`, scaled per crop.
fn crops(dir: &Path, d: f64) -> std::path::PathBuf {
    let rows: Vec<(&str, i64, String)> = CROPS
        .iter()
        .enumerate()
        .flat_map(|(k, (_, item, _))| {
            series(1e8 * (k + 1) as f64, d, CHECK.0, CHECK.1)
                .into_iter()
                .map(move |(y, v)| (*item, y, format!("{v:?}")))
        })
        .collect();
    let rows: Vec<(&str, &str, &str, i64, &str)> = rows
        .iter()
        .map(|(i, y, v)| ("5000", *i, "5510", *y, v.as_str()))
        .collect();
    qcl(dir, &rows)
}

fn qcl(dir: &Path, rows: &[(&str, &str, &str, i64, &str)]) -> std::path::PathBuf {
    let mut text =
        "\u{feff}Area Code,Area,Item Code,Item,Element Code,Element,Year,Unit,Value\n".to_owned();
    for (area, item, element, year, value) in rows {
        text += &format!("{area},x,{item},x,{element},x,{year},t,{value}\n");
    }
    write_zip(
        &dir.join(faostat::QCL),
        &[(
            "Production_Crops_Livestock_E_All_Data_(Normalized).csv",
            &text,
        )],
    )
}

fn intl_row(id: &str, points: &[(i64, f64)]) -> String {
    let data: Vec<String> = points
        .iter()
        .map(|(y, v)| format!("[\"{y}\",{v:?}]"))
        .collect();
    format!(
        "{{\"series_id\":\"INTL.{id}.A\",\"data\":[{}]}}\n",
        data.join(",")
    )
}

/// A DS140-shaped workbook: a title row, labels over two rows, a year column, then footnotes;
/// with a row for 2000 (production 1 if `production` has none) holding the unit value, as
/// worksheet number `sheet` (from 0) after worksheets that hold no series.
fn ds140_book(path: &Path, production: &[(i64, f64)], value_2000: f64, sheet: usize) {
    let mut production = production.to_vec();
    if !production.iter().any(|(y, _)| *y == 2000) {
        production.push((2000, 1.0));
    }
    let t = |r: usize, cells: &[(char, &str)]| -> String {
        let c: String = cells
            .iter()
            .map(|(col, s)| format!(r#"<c r="{col}{r}" t="str"><v>{s}</v></c>"#))
            .collect();
        format!(r#"<row r="{r}">{c}</row>"#)
    };
    let mut xml = t(1, &[('A', "Copper statistics (metric tons gross weight)")]);
    xml += &t(
        2,
        &[('B', "World"), ('C', "Unit value"), ('D', "Unit value")],
    );
    xml += &t(
        3,
        &[
            ('A', "Year"),
            ('B', "production"),
            ('C', "($/t)"),
            ('D', "(98$/t)"),
        ],
    );
    for (i, (y, v)) in production.iter().enumerate() {
        let r = i + 4;
        let value = if *y == 2000 { value_2000 } else { 1.0 };
        xml += &format!(
            r#"<row r="{r}"><c r="A{r}"><v>{y}</v></c><c r="B{r}"><v>{v:?}</v></c><c r="C{r}"><v>{value:?}</v></c><c r="D{r}"><v>7</v></c></row>"#
        );
    }
    let end = production.len() + 4;
    xml += &t(end + 1, &[('A', "Footnote: world production from 1980.")]);
    let other = t(1, &[('A', "Another table")]);
    let names: Vec<String> = (0..=sheet).map(|k| format!("Sheet{}", k + 1)).collect();
    let sheets: Vec<(&str, &str)> = names
        .iter()
        .enumerate()
        .map(|(k, n)| {
            (
                n.as_str(),
                if k == sheet {
                    xml.as_str()
                } else {
                    other.as_str()
                },
            )
        })
        .collect();
    common::write_xlsx(path, &[], &sheets);
}

#[test]
fn faostat_series_reads_one_area_and_element_for_each_item() {
    let dir = tempfile::tempdir().unwrap();
    let path = qcl(
        dir.path(),
        &[
            ("5000", "1717", "5510", 1999, "100"),
            ("5000", "1717", "5510", 2000, "110"),
            ("5000", "1717", "5312", 2000, "9"),
            ("5000", "15", "5510", 2000, "9"),
            ("4", "1717", "5510", 2000, "9"),
            ("5000", "1717", "5510", 2001, ""),
        ],
    );
    let got = faostat::series(&path, "5000", &["1717", "15", "27"], "5510").unwrap();
    assert_eq!(
        got[0].clone().into_iter().collect::<Vec<_>>(),
        [(1999, 100.0), (2000, 110.0)]
    );
    assert_eq!(
        got[1].clone().into_iter().collect::<Vec<_>>(),
        [(2000, 9.0)]
    );
    assert!(got[2].is_empty());
}

#[test]
fn faostat_series_refuses_a_year_twice() {
    let dir = tempfile::tempdir().unwrap();
    let path = qcl(
        dir.path(),
        &[
            ("5000", "1717", "5510", 1999, "100"),
            ("5000", "1717", "5510", 1999, "101"),
        ],
    );
    let e = faostat::series(&path, "5000", &["1717"], "5510").unwrap_err();
    assert!(e.contains("year 1999 twice"), "{e}");
}

#[test]
fn eia_world_production_sums_the_country_rows_of_production_in_mtoe() {
    let dir = tempfile::tempdir().unwrap();
    // the world rows are broken before 1993 as in the real file (a third of the countries' sum)
    let text = [
        intl_row("7-1-CHN-MTOE", &[(1999, 1200.0), (2000, 1300.0)]),
        intl_row("7-1-USA-MTOE", &[(1999, 800.0), (2000, 800.0)]),
        intl_row("7-1-WORL-MTOE", &[(1999, 50.0), (2000, 60.0)]),
        intl_row("57-1-SAU-MTOE", &[(2000, 1500.0)]),
        intl_row("57-1-USA-MTOE", &[(2000, 2000.0)]),
        intl_row("57-1-WLD-MTOE", &[(2000, 1.0)]),
        intl_row("26-1-USA-MTOE", &[(2000, 2000.0)]),
        intl_row("7-2-USA-MTOE", &[(2000, 1.0)]),
        intl_row("7-1-USA-QBTU", &[(2000, 1.0)]),
        intl_row("7-1-ASIA-MTOE", &[(2000, 999.0)]),
    ]
    .concat();
    let path = write_zip(&dir.path().join(INTL), &[("INTL.txt", &text)]);
    let got = world_production(&path).unwrap();
    assert_eq!(got.len(), 3);
    assert_eq!(got[&Fuel::Coal][&1999], 2000.0);
    assert_eq!(got[&Fuel::Coal][&2000], 2100.0);
    assert_eq!(got[&Fuel::Oil][&2000], 3500.0);
    assert_eq!(got[&Fuel::Gas][&2000], 2000.0);
}

#[test]
fn ds140_reads_world_production_and_the_current_dollar_unit_value() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("copper.xlsx");
    ds140_book(&path, &[(1999, 12.0e6), (2000, 13.0e6)], 1800.0, 0);
    let got = ds140::read(&path, 0).unwrap();
    assert_eq!(
        got.production.into_iter().collect::<Vec<_>>(),
        [(1999, 12.0e6), (2000, 13.0e6)]
    );
    assert_eq!(got.unit_value[&2000], 1800.0);
}

#[test]
fn ds140_refuses_a_table_without_a_known_unit() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.xlsx");
    let rows = vec![vec![
        ("Year", V::N(2000.0)),
        ("World production (pounds)", V::N(1.0)),
        ("Unit value ($/t)", V::N(1.0)),
    ]];
    write_rows(&path, &[("Sheet1", rows)]);
    let e = ds140::read(&path, 0).unwrap_err();
    assert!(e.contains("no known unit"), "{e}");
}

#[test]
fn shocks_measure_each_stored_good_from_its_source() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path();
    let (d0, d1, d2, d5) = (0.021, 0.01, 0.03, 0.02);
    crops(cache, d0);
    // Oil and gas with the same deviations: their sum keeps them.
    let eia = |a, d| series(a, d, FROM_EIA, shocks::last(ORIGIN));
    let text = [
        intl_row("57-1-USA-MTOE", &eia(3000.0, d1)),
        intl_row("26-1-USA-MTOE", &eia(1800.0, d1)),
        intl_row("7-1-USA-MTOE", &eia(2000.0, d2)),
    ]
    .concat();
    write_zip(&cache.join(INTL), &[("INTL.txt", &text)]);
    for (k, (_, file, sheet)) in DS140.iter().enumerate() {
        ds140_book(
            &cache.join(file),
            &series(1e6 * (k + 1) as f64, d5, FROM_1961, shocks::last(ORIGIN)),
            1000.0 * (k + 1) as f64,
            *sheet,
        );
    }
    let got = shocks::shocks(&TEN, &ceteris_pack::cache::Cache::fixture(cache), ORIGIN).unwrap();
    let goods = &got.shocks;
    assert_eq!(
        goods.iter().map(|s| s.good).collect::<Vec<_>>(),
        [0, 1, 2, 5]
    );
    for (s, d) in goods.iter().zip([d0, d1, d2, d5]) {
        assert!(approx(s.sigma, 12f64.sqrt() * s.sd_annual, 1e-15));
        assert!(
            (s.sd_annual - d).abs() < 0.06 * d,
            "good {}: {} vs {d}",
            s.good,
            s.sd_annual
        );
        assert!(s.sd_differenced.is_finite() && s.sd_differenced > 0.0);
    }
    let years: Vec<(i64, i64)> = goods.iter().map(|s| (s.first_year, s.last_year)).collect();
    assert_eq!(
        years,
        [(1961, 1999), (1980, 1999), (1980, 1999), (1961, 1999)]
    );
    let one: Vec<f64> = series(1.0, d0, CHECK.0, CHECK.1)
        .into_iter()
        .map(|(_, v)| v)
        .collect();
    assert!(approx(got.check, gouel_legrand_cv(&one), 1e-12));
    assert_eq!(goods[3].source, "usgs-ds140");
    assert!(goods[0].series.contains("soybeans (236)"));
    let report = shocks::report(&got);
    assert!(report.contains("good 0 sigma 0.07"), "{report}");
    assert!(report.contains("against their 0.021"), "{report}");
}

#[test]
fn shocks_name_a_missing_year_of_a_crop_in_the_literature_sample() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path();
    let rows: Vec<(i64, String)> = series(1e8, 0.02, CHECK.0, CHECK.1)
        .into_iter()
        .filter(|(y, _)| *y != 2004)
        .map(|(y, v)| (y, format!("{v:?}")))
        .collect();
    let rows: Vec<(&str, &str, &str, i64, &str)> = CROPS
        .iter()
        .flat_map(|(_, item, _)| {
            rows.iter()
                .map(|(y, v)| ("5000", *item, "5510", *y, v.as_str()))
        })
        .collect();
    qcl(cache, &rows);
    let e = shocks::shocks(&TEN, &ceteris_pack::cache::Cache::fixture(cache), ORIGIN).unwrap_err();
    assert!(e.contains("wheat") && e.contains("2004"), "{e}");
}

#[test]
fn shocks_name_a_missing_year_of_a_metal() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path();
    crops(cache, 0.02);
    let text = [
        intl_row(
            "57-1-USA-MTOE",
            &series(3000.0, 0.01, FROM_EIA, shocks::last(ORIGIN)),
        ),
        intl_row(
            "26-1-USA-MTOE",
            &series(1800.0, 0.01, FROM_EIA, shocks::last(ORIGIN)),
        ),
        intl_row(
            "7-1-USA-MTOE",
            &series(2000.0, 0.01, FROM_EIA, shocks::last(ORIGIN)),
        ),
    ]
    .concat();
    write_zip(&cache.join(INTL), &[("INTL.txt", &text)]);
    for (k, (_, file, sheet)) in DS140.iter().enumerate() {
        let mut s = series(1e6, 0.02, FROM_1961, shocks::last(ORIGIN));
        if k == 4 {
            s.retain(|(y, _)| *y != 1965);
        }
        ds140_book(&cache.join(file), &s, 500.0, *sheet);
    }
    let e = shocks::shocks(&TEN, &ceteris_pack::cache::Cache::fixture(cache), ORIGIN).unwrap_err();
    assert!(e.contains("nickel") && e.contains("1965"), "{e}");
}
