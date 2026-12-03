//! USGS Data Series 140, historical statistics for mineral and material commodities: one workbook
//! per commodity, one worksheet (the first unless the commodity names another) a table by year whose column labels may span several rows
//! above the first year. Read: world production and the unit value in current dollars per
//! metric ton.

use std::collections::BTreeMap;
use std::path::Path;

use super::xlsx::{Cell, each_row_in};
use super::{ByYear, err};

/// One commodity's yearly world production in metric tons and unit value in current dollars per
/// metric ton (years where the table has a number).
#[derive(Debug, Clone, PartialEq)]
pub struct Commodity {
    pub production: ByYear,
    pub unit_value: ByYear,
}

fn year_of(cell: &Option<Cell>) -> Option<i64> {
    let x = cell.as_ref()?.to_number()?;
    (x.fract() == 0.0 && (1800.0..=2100.0).contains(&x)).then_some(x as i64)
}

/// The column whose label holds every word of `want` and none of `not`, lowercased; exactly one.
fn column(
    labels: &BTreeMap<usize, String>,
    want: &[&str],
    not: &[&str],
    path: &Path,
) -> Result<usize, String> {
    let found: Vec<usize> = labels
        .iter()
        .filter(|(_, l)| want.iter().all(|w| l.contains(w)) && !not.iter().any(|n| l.contains(n)))
        .map(|(&j, _)| j)
        .collect();
    match found[..] {
        [j] => Ok(j),
        _ => Err(err(
            path,
            format!("{} columns labelled {want:?}: {labels:?}", found.len()),
        )),
    }
}

/// Tons per unit of a production label (metric tons, or thousand metric tons), or else of the
/// table's title rows.
fn tons(label: &str, title: &str, path: &Path) -> Result<f64, String> {
    let unit = |t: &str| {
        if t.contains("thousand metric ton") {
            Some(1e3)
        } else if t.contains("metric ton") || t.contains("(t)") {
            Some(1.0)
        } else {
            None
        }
    };
    unit(label).or_else(|| unit(title)).ok_or_else(|| {
        err(
            path,
            format!("world production in no known unit: {label} / {title}"),
        )
    })
}

/// The world production and unit value of worksheet `sheet` (from 0) of the workbook at `path`.
pub fn read(path: &Path, sheet: usize) -> Result<Commodity, String> {
    let mut labels: BTreeMap<usize, String> = BTreeMap::new();
    let mut title = String::new();
    let mut rows: Vec<(i64, Vec<Option<Cell>>)> = Vec::new();
    let mut ended = false;
    each_row_in(path, sheet, |cells| {
        match (
            year_of(cells.first().unwrap_or(&None)),
            rows.is_empty(),
            ended,
        ) {
            (Some(y), _, false) => rows.push((y, cells)),
            (None, true, _) => {
                for (j, c) in cells.iter().enumerate() {
                    if let Some(Cell::Text(t)) = c {
                        let l = if j == 0 {
                            &mut title
                        } else {
                            labels.entry(j).or_default()
                        };
                        l.push(' ');
                        l.push_str(&t.to_lowercase());
                    }
                }
            }
            _ => ended = true,
        }
        Ok(())
    })?;
    if rows.is_empty() {
        return Err(err(path, "no row starts with a year"));
    }
    let prod = column(&labels, &["world", "production"], &[], path)?;
    let scale = tons(&labels[&prod], &title, path)?;
    let value = column(
        &labels,
        &["unit value", "$/t"],
        &["98", "constant", "real"],
        path,
    )?;
    let pick = |j: usize, k: f64| -> ByYear {
        rows.iter()
            .filter_map(|(y, cells)| Some((*y, cells.get(j)?.as_ref()?.number()? * k)))
            .collect()
    };
    Ok(Commodity {
        production: pick(prod, scale),
        unit_value: pick(value, 1.0),
    })
}
