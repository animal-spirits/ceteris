//! Readers of the monetary sources: wb-gem monthly workbooks and the HLW estimates (ADRs 0677,
//! 0678).

mod common;

use std::fs::File;
use std::io::Write;
use std::path::Path;

use ceteris_pack::read::gem::{EXCHANGE_RATE, read_monthly};
use ceteris_pack::read::hlw::{q4_before, read_hlw};
use common::write_xlsx;
use zip::write::SimpleFileOptions;

/// The origin year of the fixtures and of the 2000 pack.
const ORIGIN: i64 = 2000;

fn s(r: &str, t: &str) -> String {
    format!(r#"<c r="{r}" t="str"><v>{t}</v></c>"#)
}

fn n(r: &str, x: f64) -> String {
    format!(r#"<c r="{r}"><v>{x:?}</v></c>"#)
}

fn row(r: u32, cells: &[String]) -> String {
    format!(r#"<row r="{r}">{}</row>"#, cells.concat())
}

/// A GEM-like zip holding `sheet` as the monthly sheet of the exchange-rate workbook.
fn gem(dir: &Path, sheet: &str) -> std::path::PathBuf {
    let book = write_xlsx(
        &dir.join("book.xlsx"),
        &[],
        &[("annual", ""), ("monthly", sheet)],
    );
    let path = dir.join("GemDataEXTR.zip");
    let mut z = zip::ZipWriter::new(File::create(&path).unwrap());
    z.start_file(
        format!("GemDataEXTR/{EXCHANGE_RATE}"),
        SimpleFileOptions::default(),
    )
    .unwrap();
    z.write_all(&std::fs::read(book).unwrap()).unwrap();
    z.finish().unwrap();
    path
}

#[test]
fn gem_monthly_reads_economies_by_period_and_skips_na() {
    let dir = tempfile::tempdir().unwrap();
    let sheet = [
        row(
            1,
            &[
                s("B1", "United States"),
                s("C1", "Korea, Rep."),
                s("D1", "Euro Area"),
            ],
        ),
        row(
            3,
            &[
                s("A3", "1999M11"),
                n("B3", 1.0),
                n("C3", 1138.5),
                s("D3", "NA"),
            ],
        ),
        row(
            4,
            &[
                s("A4", "1999M12"),
                n("B4", 1.0),
                n("C4", 1145.25),
                n("D4", 0.99),
            ],
        ),
    ]
    .concat();
    let m = read_monthly(&gem(dir.path(), &sheet), EXCHANGE_RATE).unwrap();
    assert_eq!(m.len(), 3);
    assert_eq!(m["Korea, Rep."][&(1999, 11)], 1138.5);
    assert_eq!(m["Korea, Rep."][&(1999, 12)], 1145.25);
    assert_eq!(m["Euro Area"].len(), 1, "NA is missing");
    assert_eq!(m["United States"][&(1999, 12)], 1.0);
}

#[test]
fn gem_monthly_refuses_text_and_unnamed_values() {
    let dir = tempfile::tempdir().unwrap();
    let names = row(1, &[s("B1", "Chile")]);
    let text = [
        names.clone(),
        row(3, &[s("A3", "1999M12"), s("B3", "n.a.")]),
    ]
    .concat();
    let e = read_monthly(&gem(dir.path(), &text), EXCHANGE_RATE).unwrap_err();
    assert!(e.contains("not a number"), "{e}");
    let unnamed = [names, row(3, &[s("A3", "1999M12"), n("C3", 2.0)])].concat();
    let e = read_monthly(&gem(dir.path(), &unnamed), EXCHANGE_RATE).unwrap_err();
    assert!(e.contains("under no economy"), "{e}");
}

/// An HLW-like workbook: notes, group titles in row 5, economies in row 6, quarters from row 7.
fn hlw(dir: &Path, final_point: &str, q4: &[f64; 6]) -> std::path::PathBuf {
    let heads = |at: [&str; 3]| -> Vec<String> {
        at.iter()
            .zip(["US", "Canada", "Euro Area"])
            .map(|(r, t)| s(r, t))
            .collect()
    };
    let mut header = vec![s("A6", "Date")];
    header.extend(heads(["C6", "D6", "E6"]));
    header.extend(heads(["K6", "L6", "M6"]));
    let quarter = |r: u32, date: f64, v: &[f64; 6]| {
        let cols = ["C", "D", "E", "K", "L", "M"];
        let mut cells = vec![n(&format!("A{r}"), date)];
        cells.extend(cols.iter().zip(v).map(|(c, x)| n(&format!("{c}{r}"), *x)));
        row(r, &cells)
    };
    let sheet = [
        row(2, &[s("A2", final_point)]),
        row(
            5,
            &[
                s("C5", "Trend Growth g"),
                s("G5", "Other Determinants z"),
                s("K5", "Natural Rate r*"),
                s("O5", "Output Gap"),
            ],
        ),
        row(6, &header),
        quarter(7, q4_before(ORIGIN) - 92.0, &[9.0; 6]),
        quarter(8, q4_before(ORIGIN), q4),
    ]
    .concat();
    write_xlsx(
        &dir.join("hlw.xlsx"),
        &[],
        &[("info", ""), ("HLW Estimates", &sheet)],
    )
}

#[test]
fn hlw_reads_r_star_and_g_of_the_quarter_in_fractions() {
    let dir = tempfile::tempdir().unwrap();
    let path = hlw(
        dir.path(),
        "Final data point: 2026Q3",
        &[3.5, 2.75, 2.0, 3.25, 3.0, 2.25],
    );
    let (h, vintage) = read_hlw(&path, q4_before(ORIGIN)).unwrap();
    assert_eq!(vintage, "2026Q3");
    assert_eq!(h.usd, (0.0325, 0.035));
    assert_eq!(h.cad, (0.03, 0.0275));
    assert_eq!(h.eur, (0.0225, 0.02));
}

#[test]
fn hlw_refuses_a_missing_quarter_or_vintage() {
    let dir = tempfile::tempdir().unwrap();
    let path = hlw(dir.path(), "Final data point: 2026Q3", &[1.0; 6]);
    let e = read_hlw(&path, q4_before(ORIGIN) + 92.0).unwrap_err();
    assert!(e.contains("no row"), "{e}");
    let path = hlw(dir.path(), "no note", &[1.0; 6]);
    let e = read_hlw(&path, q4_before(ORIGIN)).unwrap_err();
    assert!(e.contains("no final data point"), "{e}");
}
