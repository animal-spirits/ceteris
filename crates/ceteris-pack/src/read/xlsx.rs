//! Worksheet rows as maps from the header row's names to cell values.

use std::collections::BTreeMap;
use std::io::{Read, Seek};
use std::path::Path;

use calamine::{DataRef, Reader, Xlsx, XlsxError, open_workbook};

use crate::numeric::repr_f64;

use super::err;

/// A cell with a value. Numbers stay `f64` whatever their format: a date is its serial number
/// (1 January 2000 is 36526) and a boolean is 1 or 0.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Number(f64),
    Text(String),
}

impl Cell {
    pub fn number(&self) -> Option<f64> {
        match self {
            Cell::Number(x) => Some(*x),
            Cell::Text(_) => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Cell::Text(s) => Some(s),
            Cell::Number(_) => None,
        }
    }

    /// Python's `str` of the value.
    pub fn to_text(&self) -> String {
        match self {
            Cell::Number(x) => repr_f64(*x),
            Cell::Text(s) => s.clone(),
        }
    }

    /// Python's `float` of the value: a number, or text that parses as one.
    pub fn to_number(&self) -> Option<f64> {
        match self {
            Cell::Number(x) => Some(*x),
            Cell::Text(s) => crate::numeric::parse_f64(s),
        }
    }
}

/// One row: header name to value, cells without a value (empty or an error such as `#REF!`)
/// left out.
pub type Row = BTreeMap<String, Cell>;

fn value(data: &DataRef<'_>) -> Option<Cell> {
    match data {
        DataRef::Float(x) => Some(Cell::Number(*x)),
        DataRef::Int(i) => Some(Cell::Number(*i as f64)),
        DataRef::DateTime(d) => Some(Cell::Number(d.as_f64())),
        DataRef::Bool(b) => Some(Cell::Number(if *b { 1.0 } else { 0.0 })),
        DataRef::String(s) | DataRef::DateTimeIso(s) | DataRef::DurationIso(s) => {
            Some(Cell::Text(s.clone()))
        }
        DataRef::SharedString(s) => Some(Cell::Text((*s).to_owned())),
        DataRef::Error(_) | DataRef::Empty => None,
    }
}

/// The rows of worksheet `name` below its first row with a value, which names the columns
/// (numbers by their Python `str`); a row without any value is skipped, and cells in a column
/// without a name are left out. Oversized worksheets are rejected before rows are expanded.
pub fn sheet(path: &Path, name: &str) -> Result<impl Iterator<Item = Row>, String> {
    let mut book: Xlsx<_> = open_workbook(path).map_err(|e| err(path, e))?;
    let mut header = None::<BTreeMap<usize, String>>;
    let mut out = Vec::new();
    read_rows(
        &mut book,
        name,
        |e| err(path, format!("{name}: {e}")),
        |row| {
            let mut cells = row
                .into_iter()
                .enumerate()
                .filter_map(|(j, c)| Some((j, c?)))
                .peekable();
            if cells.peek().is_some() {
                if let Some(header) = &header {
                    out.push(
                        cells
                            .filter_map(|(j, c)| Some((header.get(&j)?.clone(), c)))
                            .collect(),
                    );
                } else {
                    header = Some(cells.map(|(j, c)| (j, c.to_text())).collect());
                }
            }
            Ok(())
        },
    )?;
    Ok(out.into_iter())
}

/// Calls `f` with every row of the first worksheet, cell by cell from column A (`None` where a
/// cell has no value), for sheets whose labels are not one header row. Oversized worksheets
/// are rejected before any callback runs.
pub fn each_row(
    path: &Path,
    f: impl FnMut(Vec<Option<Cell>>) -> Result<(), String>,
) -> Result<(), String> {
    each_row_in(path, 0, f)
}

/// [`each_row`] over worksheet number `sheet` (from 0).
pub fn each_row_in(
    path: &Path,
    sheet: usize,
    f: impl FnMut(Vec<Option<Cell>>) -> Result<(), String>,
) -> Result<(), String> {
    let mut book: Xlsx<_> = open_workbook(path).map_err(|e| err(path, e))?;
    let names = book.sheet_names();
    let name = names.get(sheet).ok_or_else(|| err(path, "no worksheet"))?;
    read_rows(&mut book, name, |e| err(path, e), f)
}

// The documented ADB MRIO layout (63 blocks including rest of world) needs
// about 5.6 million slots. Bound both the expanded row work and the sparse cell count.
const MAX_WORKSHEET_CELLS: u64 = 8_000_000;

fn within_budget(last_row: u32, last_col: u32, cells: usize) -> bool {
    (u64::from(last_row) + 1)
        .checked_mul(u64::from(last_col) + 1)
        .is_some_and(|slots| slots <= MAX_WORKSHEET_CELLS)
        && cells as u64 <= MAX_WORKSHEET_CELLS
}

fn read_rows(
    book: &mut Xlsx<impl Read + Seek>,
    name: &str,
    context: impl Fn(String) -> String,
    mut f: impl FnMut(Vec<Option<Cell>>) -> Result<(), String>,
) -> Result<(), String> {
    let mut reader = match book.worksheet_cells_reader(name) {
        Ok(reader) => reader,
        // Match Calamine's range reader: chart sheets have no rows.
        Err(XlsxError::NotAWorksheet(_)) => return Ok(()),
        Err(e) => return Err(context(e.to_string())),
    };
    let mut cells = Vec::new();
    let (mut last_row, mut last_col) = (0, 0);
    while let Some(cell) = reader.next_cell().map_err(|e| context(e.to_string()))? {
        if matches!(cell.get_value(), DataRef::Empty) {
            continue;
        }
        let (row, col) = cell.get_position();
        last_row = last_row.max(row);
        last_col = last_col.max(col);
        if !within_budget(last_row, last_col, cells.len() + 1) {
            return Err(context(format!(
                "worksheet exceeds the {MAX_WORKSHEET_CELLS} cell budget"
            )));
        }
        cells.push(cell);
    }

    // Preserve Calamine's absolute positions and last value at duplicate coordinates
    // even if the XML cells arrive out of row order.
    let row_of = |c: &calamine::Cell<_>| c.get_position().0;
    if !cells.is_sorted_by_key(row_of) {
        cells.sort_by_key(row_of);
    }
    let Some(first) = cells.first().map(row_of) else {
        return Ok(());
    };
    for _ in 0..first {
        f(Vec::new())?;
    }
    let mut cells = cells.iter().peekable();
    let mut values = vec![None; last_col as usize + 1];
    for row in first..=last_row {
        values.fill(None);
        while let Some(cell) = cells.next_if(|c| row_of(c) == row) {
            values[cell.get_position().1 as usize] = Some(cell.get_value());
        }
        f(values.iter().map(|cell| cell.and_then(value)).collect())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{MAX_WORKSHEET_CELLS, within_budget};

    #[test]
    fn worksheet_budget_covers_mrio_and_bounds_sparse_spans() {
        // 63 blocks, each with 35 sectors and 5 final demand columns, plus labels and totals.
        assert!(within_budget(2_250, 2_550, 5_600_000));
        assert!(within_budget(3_999, 1_999, 2));
        assert!(!within_budget(4_000, 1_999, 2));
        assert!(!within_budget(u32::MAX, u32::MAX, 2));
        assert!(!within_budget(0, 0, MAX_WORKSHEET_CELLS as usize + 1));
    }
}
