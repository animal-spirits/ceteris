//! OECD Analytical AMNE, 2026 edition (ICIO 2025 grid): value added of one year by host, industry
//! and ownership, and gross output by host, industry and parent, summed onto the goods with a
//! foreign-owned share (ADR 0309).

use std::collections::BTreeMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::Arc;

use csv::StringRecord;

use super::{Csv, cell, err, float};
use crate::econ::goods::Goods;

/// Value added by ownership and gross output by parent.
pub const VA: &str = "aamne2026-xvem.csv";
pub const OUTPUT: &str = "aamne2026-bilateral-output.csv";
/// AAMNE's rest of the world, as host and as parent.
pub const ROW: &str = "ROW";
/// Whether good `g` has a foreign-owned share: oil and gas, mining and manufacturing (ADR 0104).
pub fn covers(goods: &Goods, g: usize) -> bool {
    goods.list[g]
        .industries
        .iter()
        .any(|i| i.starts_with(['B', 'C']))
}

/// Goods of an AAMNE industry that [`covers`] names: mining (B05T09) is one industry and counts in full
/// for goods 1 and 2, as in SEA; a manufacturing industry its first division's good.
pub fn goods_of(goods: &Goods, code: &str) -> Vec<usize> {
    let division: String = code
        .chars()
        .skip(1)
        .take_while(char::is_ascii_digit)
        .collect();
    match code.chars().next() {
        Some('B') => goods.of_section('B'),
        Some('C') => goods.of_division(&division),
        _ => Vec::new(),
    }
}

/// Domestic- and foreign-owned value added of 2000 by good (million USD), per host economy
/// (ISO3, `ROW` included).
pub type Owned = BTreeMap<String, (Vec<f64>, Vec<f64>)>;

/// Gross output by host and parent economy, with parent labels shared across hosts.
pub type Parents = BTreeMap<String, BTreeMap<Arc<str>, f64>>;

fn value(text: &str, origin: &str) -> Result<f64, String> {
    if text.is_empty() {
        Ok(0.0)
    } else {
        float(text, origin)
    }
}

/// The GVA of `VA` in `at_year` by host, ownership (`D`, `F`) and good.
pub fn read_owned(goods: &Goods, path: &Path, at_year: i64) -> Result<Owned, String> {
    let file = File::open(path).map_err(|e| err(path, e))?;
    let mut csv = Csv::new(BufReader::new(file), path)?;
    let [year, cou, own, isic, gva] = ["year", "cou", "own", "isic", "GVA"].map(|c| csv.col(c));
    let (year, cou, own, isic, gva) = (year?, cou?, own?, isic?, gva?);
    let origin = path.display().to_string();
    let at_year = at_year.to_string();
    let mut out = Owned::new();
    let mut row = StringRecord::new();
    while csv.next(&mut row)? {
        if cell(&row, year) != at_year {
            continue;
        }
        let foreign = match cell(&row, own) {
            "D" => false,
            "F" => true,
            other => return Err(format!("{origin}: ownership '{other}'")),
        };
        let v = value(cell(&row, gva), &origin)?;
        let entry = out
            .entry(cell(&row, cou).to_owned())
            .or_insert_with(|| (vec![0.0; goods.len()], vec![0.0; goods.len()]));
        for g in goods_of(goods, cell(&row, isic)) {
            if foreign {
                entry.1[g] += v;
            } else {
                entry.0[g] += v;
            }
        }
    }
    Ok(out)
}

/// Gross output of `at_year` of the goods that [`covers`] names (mining once) owned abroad, by host and parent
/// economy; a host's own column left out. Missing, empty and zero cells contribute nothing.
pub fn read_parents(goods: &Goods, path: &Path, at_year: i64) -> Result<Parents, String> {
    let file = File::open(path).map_err(|e| err(path, e))?;
    let mut csv = Csv::new(BufReader::new(file), path)?;
    let [year, cou, isic] = ["year", "cou", "isic"].map(|c| csv.col(c));
    let (year, cou, isic) = (year?, cou?, isic?);
    let parents: Vec<(usize, Arc<str>)> = csv
        .header
        .iter()
        .enumerate()
        .filter(|&(i, _)| i != year && i != cou && i != isic)
        .map(|(i, name)| (i, Arc::from(name.as_str())))
        .collect();
    let origin = path.display().to_string();
    let at_year = at_year.to_string();
    let mut out = Parents::new();
    let mut row = StringRecord::new();
    while csv.next(&mut row)? {
        if cell(&row, year) != at_year || goods_of(goods, cell(&row, isic)).is_empty() {
            continue;
        }
        let host = cell(&row, cou);
        let by_parent = out.entry(host.to_owned()).or_default();
        // Columns are in header order. Stop at the end of a short row rather than
        // visiting or retaining its omitted cells.
        for (i, parent) in parents.iter().take_while(|(i, _)| *i < row.len()) {
            if parent.as_ref() != host {
                let v = value(cell(&row, *i), &origin)?;
                if v != 0.0 {
                    *by_parent.entry(Arc::clone(parent)).or_insert(0.0) += v;
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::econ::goods::TEN;

    const ORIGIN: i64 = 2000;

    #[test]
    fn parents_share_labels_and_skip_cells_without_output() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(OUTPUT);
        std::fs::write(
            &path,
            "year,cou,isic,USA,ROW,CAN\n\
             2000,USA,B05T09,99,5,0\n\
             2000,USA,C19,99,-2,\n\
             2000,CAN,C19,,4\n\
             2000,MEX,C19\n",
        )
        .unwrap();

        let parents = read_parents(&TEN, &path, ORIGIN).unwrap();
        assert!(parents["MEX"].is_empty());
        assert_eq!(parents["USA"].len(), 1);
        assert_eq!(parents["CAN"].len(), 1);
        let (usa_parent, &usa_output) = parents["USA"].get_key_value(ROW).unwrap();
        let (can_parent, &can_output) = parents["CAN"].get_key_value(ROW).unwrap();
        assert_eq!((usa_output, can_output), (3.0, 4.0));
        assert!(Arc::ptr_eq(usa_parent, can_parent));
    }

    #[test]
    fn aamne_codes_map_to_goods() {
        assert_eq!(goods_of(&TEN, "B05T09"), [1, 2]);
        assert_eq!(goods_of(&TEN, "C19"), [1]);
        assert_eq!(goods_of(&TEN, "C10T12"), [3]);
        assert_eq!(goods_of(&TEN, "C17T18"), [4]);
        assert_eq!(goods_of(&TEN, "C24"), [5]);
        assert_eq!(goods_of(&TEN, "C29"), [6]);
        assert_eq!(goods_of(&TEN, "C31T33"), [4]);
        assert!(goods_of(&TEN, "A01T03").is_empty());
        assert!(goods_of(&TEN, "D35_E36T39").is_empty());
        assert!(goods_of(&TEN, "K64T66").is_empty());
    }
}
