//! The MRIO reader on a two-economy table in the ADB layout, and the T0 input-output check.

use std::collections::BTreeMap;

use ceteris_pack::read::xlsx::Cell;
use ceteris_score::mrio::{Builder, Mrio, goods_of_sector};
use ceteris_score::t0::{foreign_share, io_check};

const ECONOMIES: [&str; 2] = ["AUS", "PRC"];

fn t(s: &str) -> Option<Cell> {
    Some(Cell::Text(s.into()))
}

fn n(x: f64) -> Option<Cell> {
    Some(Cell::Number(x))
}

/// Intermediate flow from origin `o` to buyer `b`: 1 at home, 3 abroad; every final demand cell
/// is 2. Economy labels sit on the first cell of their block only, as merged cells read.
fn table() -> Vec<Vec<Option<Cell>>> {
    let lead = || vec![None, None, None];
    let mut economies = lead();
    let mut codes = lead();
    for e in ECONOMIES {
        for s in 1..=35 {
            economies.push(if s == 1 { t(e) } else { None });
            codes.push(t(&format!("c{s}")));
        }
    }
    for e in ECONOMIES {
        for f in 1..=5 {
            economies.push(if f == 1 { t(e) } else { None });
            codes.push(t(&format!("F{f}")));
        }
    }
    codes.push(t("ToT"));
    let mut rows = vec![
        vec![t("Multiregional input-output table, 2000")],
        economies,
        codes,
    ];
    for (o, e) in ECONOMIES.iter().enumerate() {
        for s in 1..=35 {
            let mut row = vec![
                if s == 1 { t(e) } else { None },
                t(&format!("c{s}")),
                t("sector name"),
            ];
            for b in 0..ECONOMIES.len() {
                row.extend((0..35).map(|_| n(if o == b { 1.0 } else { 3.0 })));
            }
            row.extend((0..10).map(|_| n(2.0)));
            row.push(n(1e9));
            rows.push(row);
        }
    }
    rows.push(vec![None, t("r64"), t("Value added"), n(5.0), n(5.0)]);
    rows
}

fn read(rows: Vec<Vec<Option<Cell>>>) -> Result<Mrio, String> {
    let mut b = Builder::default();
    for r in rows {
        b.row(r)?;
    }
    b.finish()
}

/// Sectors of each good, mining (c2) counted in both goods 1 and 2.
fn sectors(g: usize) -> f64 {
    (1..=35)
        .filter(|s| goods_of_sector(&format!("c{s}")).unwrap().contains(&g))
        .count() as f64
}

#[test]
fn every_sector_has_a_good_and_mining_counts_twice() {
    assert_eq!(goods_of_sector("c2"), Some(&[1, 2][..]));
    assert_eq!(goods_of_sector("c8"), Some(&[1][..]));
    assert_eq!(goods_of_sector("c36"), None);
    assert_eq!(goods_of_sector("F1"), None);
    assert_eq!((0..10).map(sectors).sum::<f64>(), 36.0);
}

#[test]
fn reads_uses_and_coefficients_with_adb_codes_mapped() {
    let m = read(table()).unwrap();
    assert_eq!(m.uses.keys().collect::<Vec<_>>(), ["AUS", "CHN"]);
    for (code, u) in &m.uses {
        for g in 0..10 {
            // Per origin row: 35 intermediate cells (1 home, 3 abroad) and 5 final cells of 2.
            let home = sectors(g) * (35.0 + 10.0);
            let foreign = sectors(g) * (35.0 * 3.0 + 10.0);
            assert_eq!(u.home[g], home, "{code} good {g}");
            assert_eq!(u.total[g], home + foreign, "{code} good {g}");
        }
    }
    // Output of a sector: its row over both buyers' blocks, the total column left out.
    let output = 35.0 * (1.0 + 3.0) + 20.0;
    let io = &m.io["CHN"];
    for (k, row) in io.iter().enumerate() {
        for (g, &a) in row.iter().enumerate() {
            let flows = sectors(k) * sectors(g) * (1.0 + 3.0);
            assert_eq!(a, flows / (sectors(g) * output), "{k} {g}");
        }
    }
}

#[test]
fn a_sheet_without_sector_codes_is_refused() {
    let rows = vec![vec![t("a"), t("b")]; 30];
    assert!(read(rows).unwrap_err().contains("c1 to c35"));
    assert!(read(Vec::new()).is_err());
}

#[test]
fn a_sector_row_before_any_economy_is_refused() {
    let mut rows = table();
    rows[3][0] = t("XXX");
    rows[3].truncate(3);
    rows.insert(3, vec![None, t("c1"), t("orphan")]);
    assert!(read(rows).unwrap_err().contains("names no economy"));
}

#[test]
fn io_check_of_a_table_against_itself_passes_exactly() {
    let m = read(table()).unwrap();
    let c = io_check(&m.uses, &m.uses, &m.io, &m.io);
    assert_eq!((c.foreign.n, c.foreign.within), (2, 2));
    assert_eq!(c.foreign.median, 1.0);
    assert_eq!(c.coefficients, 200);
    assert!((c.spearman - 1.0).abs() < 1e-12);
    assert!(c.pass());
}

#[test]
fn io_check_pairs_economies_and_reports_a_miss() {
    let data = read(table()).unwrap();
    let mut model = data.clone();
    // The model is twice as open: foreign share 2/3 against the data's.
    for u in model.uses.values_mut() {
        for g in 0..10 {
            u.home[g] = u.total[g] / 3.0;
        }
    }
    model.uses.insert("FRA".into(), model.uses["AUS"].clone());
    let shares = |m: &Mrio| m.uses.values().map(foreign_share).collect::<Vec<f64>>();
    let d = shares(&data)[0];
    assert!((d - 1.0 + 45.0 / 160.0).abs() < 1e-12, "{d}");
    let c = io_check(&model.uses, &data.uses, &model.io, &BTreeMap::new());
    assert_eq!(c.foreign.n, 2, "FRA is not in the data");
    let ratio = (2.0 / 3.0) / d;
    assert!(ratio < 1.5, "{ratio}");
    assert_eq!(c.foreign.within, 2);
    assert_eq!(c.coefficients, 0);
    assert!(!c.pass(), "no coefficients, no rank correlation");
}
