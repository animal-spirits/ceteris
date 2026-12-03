//! The supply-shock sizes of the stored goods (P189, RFC 0421) and their readers: FAOSTAT world
//! cereals, EIA world fuel production and USGS DS140 metal workbooks.

mod common;

use std::path::Path;

use ceteris_pack::econ::shocks::{self, DS140, FIRST, INTL, LAST, detrended_sd};
use ceteris_pack::read::eia::{Fuel, world_production};
use ceteris_pack::read::{ds140, faostat};
use common::{V, approx, write_rows, write_zip};

/// `exp(a + 0.02 t + d)` for t = 0.. over the window, `d` alternating in sign.
fn series(a: f64, d: f64) -> Vec<(i64, f64)> {
    (FIRST..=LAST)
        .map(|y| {
            let t = (y - FIRST) as f64;
            let s = if (y - FIRST) % 2 == 0 { d } else { -d };
            (y, libm::exp(a + 0.02 * t + s))
        })
        .collect()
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
fn faostat_series_reads_one_area_item_and_element() {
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
    let got = faostat::series(&path, "5000", "1717", "5510").unwrap();
    assert_eq!(
        got.into_iter().collect::<Vec<_>>(),
        [(1999, 100.0), (2000, 110.0)]
    );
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
    let e = faostat::series(&path, "5000", "1717", "5510").unwrap_err();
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
    let cereals: Vec<(&str, &str, &str, i64, String)> = series(21.0, d0)
        .into_iter()
        .map(|(y, v)| ("5000", "1717", "5510", y, format!("{v:?}")))
        .collect();
    let rows: Vec<(&str, &str, &str, i64, &str)> = cereals
        .iter()
        .map(|(a, i, e, y, v)| (*a, *i, *e, *y, v.as_str()))
        .collect();
    qcl(cache, &rows);
    // Oil and gas with the same deviations: their sum keeps them.
    let text = [
        intl_row("57-1-USA-MTOE", &series(8.0, d1)),
        intl_row("26-1-USA-MTOE", &series(7.5, d1)),
        intl_row("7-1-USA-MTOE", &series(7.6, d2)),
    ]
    .concat();
    write_zip(&cache.join(INTL), &[("INTL.txt", &text)]);
    for (k, (_, file, sheet)) in DS140.iter().enumerate() {
        ds140_book(
            &cache.join(file),
            &series(14.0 + k as f64, d5),
            1000.0 * (k + 1) as f64,
            *sheet,
        );
    }
    let got = shocks::shocks(cache).unwrap();
    assert_eq!(got.iter().map(|s| s.good).collect::<Vec<_>>(), [0, 1, 2, 5]);
    for (s, d) in got.iter().zip([d0, d1, d2, d5]) {
        assert!(approx(s.sigma, 12f64.sqrt() * s.sd_annual, 1e-15));
        assert!(
            (s.sd_annual - d).abs() < 0.06 * d,
            "good {}: {} vs {d}",
            s.good,
            s.sd_annual
        );
    }
    let one = series(21.0, d0)
        .into_iter()
        .map(|(_, v)| v)
        .collect::<Vec<_>>();
    assert_eq!(got[0].sd_annual, detrended_sd(&one));
    assert_eq!(got[3].source, "usgs-ds140");
    assert!(shocks::report(&got).contains("good 0 sigma 0.07"));
}

#[test]
fn shocks_name_a_missing_year_of_a_metal() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path();
    let rows: Vec<(i64, String)> = series(21.0, 0.02)
        .into_iter()
        .map(|(y, v)| (y, format!("{v:?}")))
        .collect();
    let rows: Vec<(&str, &str, &str, i64, &str)> = rows
        .iter()
        .map(|(y, v)| ("5000", "1717", "5510", *y, v.as_str()))
        .collect();
    qcl(cache, &rows);
    let text = [
        intl_row("57-1-USA-MTOE", &series(8.0, 0.01)),
        intl_row("26-1-USA-MTOE", &series(7.5, 0.01)),
        intl_row("7-1-USA-MTOE", &series(7.6, 0.01)),
    ]
    .concat();
    write_zip(&cache.join(INTL), &[("INTL.txt", &text)]);
    for (k, (_, file, sheet)) in DS140.iter().enumerate() {
        let mut s = series(14.0, 0.02);
        if k == 4 {
            s.retain(|(y, _)| *y != 1985);
        }
        ds140_book(&cache.join(file), &s, 500.0, *sheet);
    }
    let e = shocks::shocks(cache).unwrap_err();
    assert!(e.contains("nickel") && e.contains("1985"), "{e}");
}
