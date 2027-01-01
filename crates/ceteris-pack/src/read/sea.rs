//! WIOD Socio-Economic Accounts, 2016 release (Timmer et al. 2015; CC BY 4.0): labour
//! compensation (LAB, the self-employed included) and value added (VA) by industry in one year,
//! summed onto the 10 goods (ADR 0307).

use std::collections::BTreeMap;
use std::path::Path;

use super::xlsx::{self, Cell};
use crate::econ::goods::Goods;

/// The SEA file in the fetch cache.
pub const SEA: &str = "WIOD_SEA_Nov16.xlsx";

/// Goods of a WIOD industry code: its first ISIC division (A01, C10-C12, M69_M70), else its
/// section (F, I, R_S). Mining (B) is one industry there and counts in full for both goods 1 and
/// 2, the ICIO split of which it cannot give.
pub fn goods_of(goods: &Goods, code: &str) -> Vec<usize> {
    let division: String = code
        .chars()
        .skip(1)
        .take_while(char::is_ascii_digit)
        .collect();
    if !division.is_empty() {
        return goods.of_division(&division);
    }
    if code == "TOT" {
        // WIOD's total over industries, not an industry
        return Vec::new();
    }
    let mut out: Vec<usize> = code
        .split('_')
        .filter_map(|part| part.chars().next())
        // the few people that work for bodies abroad count with households that employ staff
        .flat_map(|c| goods.of_section(if c == 'U' { 'T' } else { c }))
        .collect();
    out.dedup();
    out
}

/// LAB and VA of one year by good (millions of national currency), per ISO3 economy.
pub type Sea = BTreeMap<String, (Vec<f64>, Vec<f64>)>;

/// The DATA sheet's LAB and VA of `year`, summed by good; industries without a good, the WIOD
/// totals and other variables left out.
pub fn read_sea(goods: &Goods, path: &Path, year: i64) -> Result<Sea, String> {
    let origin = path.display().to_string();
    // the sheet's year headers read as integers or as floats
    let (column, float_column) = (year.to_string(), format!("{year}.0"));
    let mut out = Sea::new();
    for r in xlsx::sheet(path, "DATA")? {
        let text = |name: &str| r.get(name).map(Cell::to_text).unwrap_or_default();
        let variable = text("variable");
        if variable != "LAB" && variable != "VA" {
            continue;
        }
        let Some(value) = r.get(&column).or_else(|| r.get(&float_column)) else {
            continue;
        };
        let value = value
            .to_number()
            .ok_or_else(|| format!("{origin}: {year} '{}' is not a number", value.to_text()))?;
        let entry = out
            .entry(text("country"))
            .or_insert_with(|| (vec![0.0; goods.len()], vec![0.0; goods.len()]));
        for g in goods_of(goods, &text("code")) {
            if variable == "LAB" {
                entry.0[g] += value;
            } else {
                entry.1[g] += value;
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::econ::goods::TEN;

    #[test]
    fn wiod_codes_map_to_goods() {
        assert_eq!(goods_of(&TEN, "A01"), [0]);
        assert_eq!(goods_of(&TEN, "B"), [1, 2]);
        assert_eq!(goods_of(&TEN, "C10-C12"), [3]);
        assert_eq!(goods_of(&TEN, "C19"), [1]);
        assert_eq!(goods_of(&TEN, "C31_C32"), [4]);
        assert_eq!(goods_of(&TEN, "D35"), [7]);
        assert_eq!(goods_of(&TEN, "E37-E39"), [7]);
        assert_eq!(goods_of(&TEN, "F"), [8]);
        assert_eq!(goods_of(&TEN, "G45"), [9]);
        assert_eq!(goods_of(&TEN, "R_S"), [9]);
        assert_eq!(goods_of(&TEN, "U"), [9]);
        assert!(goods_of(&TEN, "TOT").is_empty());
    }
}
