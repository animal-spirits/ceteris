//! Holston, Laubach and Williams' current one-sided estimates: the New York Fed workbook.

use std::path::Path;

use super::err;
use super::xlsx::{Cell, each_row_named};
use crate::econ::monetary::Hlw;

/// The pinned current-estimates workbook (ADR 0678).
pub const HLW: &str = "Holston_Laubach_Williams_current_estimates.xlsx";
const SHEET: &str = "HLW Estimates";
/// The Excel serial the workbook gives the fourth quarter before the origin `year`: 1 October of
/// the year before (36434, 1999Q4, for 2000).
pub fn q4_before(year: i64) -> f64 {
    super::xlsx::serial(year - 1, 10, 1)
}

/// The three economies' columns of one group, from its header row: US, Canada, euro area.
fn economies(header: &[Option<Cell>], from: usize) -> Option<[usize; 3]> {
    let label = |j: usize| {
        header
            .get(j)?
            .as_ref()?
            .text()
            .map(|t| t.trim().to_lowercase())
    };
    let mut found = [None; 3];
    for j in from..from + 3 {
        let l = label(j)?;
        let k = match l.as_str() {
            "us" | "u.s." | "united states" => 0,
            "canada" => 1,
            "euro area" => 2,
            _ => return None,
        };
        found[k] = Some(j);
    }
    Some([found[0]?, found[1]?, found[2]?])
}

/// (r*, g) of the United States, Canada and the euro area in the quarter starting on Excel serial
/// `quarter`, as annual fractions (the workbook gives percent), and the workbook's final data
/// point, which names the vintage.
pub fn read_hlw(path: &Path, quarter: f64) -> Result<(Hlw, String), String> {
    let mut vintage = None;
    let mut groups: Option<(usize, usize)> = None;
    let mut columns: Option<([usize; 3], [usize; 3])> = None;
    let mut found = None;
    each_row_named(path, SHEET, |cells| {
        let text = |j: usize| {
            cells
                .get(j)
                .and_then(Option::as_ref)
                .and_then(Cell::text)
                .map(str::to_lowercase)
        };
        if columns.is_none() {
            for t in cells.iter().flatten().filter_map(Cell::text) {
                if let Some((_, v)) = t.split_once("Final data point:") {
                    vintage = Some(v.trim().to_owned());
                }
            }
            if let Some((g, r)) = groups {
                columns = Some((
                    economies(&cells, g).ok_or("trend growth: no US, Canada, Euro Area header")?,
                    economies(&cells, r).ok_or("natural rate: no US, Canada, Euro Area header")?,
                ));
                return Ok(());
            }
            let at =
                |want: &str| (0..cells.len()).find(|&j| text(j).is_some_and(|t| t.contains(want)));
            if let (Some(g), Some(r)) = (at("trend growth"), at("natural rate")) {
                groups = Some((g, r));
            }
            return Ok(());
        }
        let (g, r) = columns.expect("set above");
        if cells
            .first()
            .and_then(Option::as_ref)
            .and_then(Cell::number)
            != Some(quarter)
        {
            return Ok(());
        }
        if found.is_some() {
            return Err(format!("serial {quarter} appears twice"));
        }
        let value = |j: usize| {
            cells
                .get(j)
                .and_then(Option::as_ref)
                .and_then(Cell::number)
                .map(|x| x / 100.0)
                .ok_or_else(|| format!("serial {quarter}: no number in column {j}"))
        };
        let pair = |k: usize| Ok::<_, String>((value(r[k])?, value(g[k])?));
        found = Some(Hlw {
            usd: pair(0)?,
            cad: pair(1)?,
            eur: pair(2)?,
        });
        Ok(())
    })
    .map_err(|e| err(path, e))?;
    let hlw = found.ok_or_else(|| err(path, format!("{SHEET}: no row for serial {quarter}")))?;
    let vintage = vintage.ok_or_else(|| err(path, format!("{SHEET}: no final data point")))?;
    Ok((hlw, vintage))
}
