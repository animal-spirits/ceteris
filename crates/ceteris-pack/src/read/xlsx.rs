//! Worksheet rows as maps from the header row's names to cell values.

use std::collections::BTreeMap;
use std::path::Path;

use calamine::{DataRef, Range, Reader, Xlsx, XlsxError, open_workbook};

use crate::numeric::repr_f64;

use super::err;

/// The Excel serial number of a calendar date from 1 March 1900 on: days since 30 December 1899.
pub fn serial(year: i64, month: u32, day: u32) -> f64 {
    // Days since 1 January 1970 (Hinnant's days_from_civil), then 25569, that day's serial.
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(month);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era * 146_097 + doe - 719_468 + 25_569) as f64
}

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

// Budget for the rectangle's cell slots, with room for the ADB MRIO workbook
// (about 2,200 rows by 2,500 columns). Calamine's ceiling is 100 million slots.
const MAX_RANGE_BYTES: usize = 256 * 1024 * 1024;

fn bounded_range<'a, R: std::io::Read + std::io::Seek>(
    book: &'a mut Xlsx<R>,
    name: &str,
    pad_to_column_a: bool,
) -> Result<Range<DataRef<'a>>, String> {
    let mut reader = match book.worksheet_cells_reader(name) {
        Ok(reader) => reader,
        Err(XlsxError::NotAWorksheet(_)) => return Ok(Range::empty()),
        Err(e) => return Err(e.to_string()),
    };
    let mut cells = Vec::new();
    let (mut top, mut left, mut bottom, mut right) = (u32::MAX, u32::MAX, 0, 0);
    let max_slots = MAX_RANGE_BYTES / size_of::<DataRef<'_>>();
    while let Some(cell) = reader.next_cell().map_err(|e| e.to_string())? {
        if matches!(cell.get_value(), DataRef::Empty) {
            continue;
        }
        let (row, col) = cell.get_position();
        top = top.min(row);
        left = if pad_to_column_a { 0 } else { left.min(col) };
        bottom = bottom.max(row);
        right = right.max(col);
        let height = u64::from(bottom - top) + 1;
        let width = u64::from(right - left) + 1;
        // Divide before multiplying so even malformed coordinates cannot overflow.
        // Also bound the sparse list if XML repeats coordinates.
        if height > max_slots as u64 / width || cells.len() == max_slots {
            return Err("worksheet exceeds the cell storage budget".into());
        }
        cells.push(cell);
    }
    Range::from_sparse(cells).map_err(|e| e.to_string())
}

/// The rows of worksheet `name` below its first row with a value, which names the columns
/// (numbers by their Python `str`); a row without any value is skipped, and cells in a column
/// without a name are left out.
/// Returns an error if the populated rectangle exceeds the cell storage budget.
pub fn sheet(path: &Path, name: &str) -> Result<impl Iterator<Item = Row>, String> {
    let mut book: Xlsx<_> = open_workbook(path).map_err(|e| err(path, e))?;
    let range =
        bounded_range(&mut book, name, false).map_err(|e| err(path, format!("{name}: {e}")))?;
    let mut rows = range.rows().map(|row| {
        row.iter()
            .enumerate()
            .filter_map(|(j, d)| Some((j, value(d)?)))
            .collect::<Vec<_>>()
    });
    let header: BTreeMap<usize, String> = rows
        .by_ref()
        .find(|cells| !cells.is_empty())
        .unwrap_or_default()
        .into_iter()
        .map(|(j, c)| (j, c.to_text()))
        .collect();
    let out: Vec<Row> = rows
        .filter(|cells| !cells.is_empty())
        .map(|cells| {
            cells
                .into_iter()
                .filter_map(|(j, c)| Some((header.get(&j)?.clone(), c)))
                .collect()
        })
        .collect();
    Ok(out.into_iter())
}

/// Calls `f` with every row of the first worksheet, cell by cell from column A (`None` where a
/// cell has no value), for sheets whose labels are not one header row.
pub fn each_row(
    path: &Path,
    f: impl FnMut(Vec<Option<Cell>>) -> Result<(), String>,
) -> Result<(), String> {
    each_row_in(path, 0, f)
}

/// [`each_row`] over worksheet number `sheet` (from 0).
/// Returns an error before calling `f` if the rectangle from column A exceeds the cell storage
/// budget.
pub fn each_row_in(
    path: &Path,
    sheet: usize,
    f: impl FnMut(Vec<Option<Cell>>) -> Result<(), String>,
) -> Result<(), String> {
    let mut book: Xlsx<_> = open_workbook(path).map_err(|e| err(path, e))?;
    let name = book
        .sheets_metadata()
        .get(sheet)
        .ok_or_else(|| err(path, "no worksheet"))?
        .name
        .clone();
    rows_of(&mut book, &name, path, f)
}

/// [`each_row`] over the worksheet named `name` of the workbook at `path`; a missing sheet is an
/// error.
pub fn each_row_named(
    path: &Path,
    name: &str,
    f: impl FnMut(Vec<Option<Cell>>) -> Result<(), String>,
) -> Result<(), String> {
    let mut book: Xlsx<_> = open_workbook(path).map_err(|e| err(path, e))?;
    rows_of(&mut book, name, path, f)
}

/// [`each_row_named`] over a workbook held in memory, such as a zip member; `path` names it in
/// errors.
pub fn each_row_named_in(
    bytes: Vec<u8>,
    path: &Path,
    name: &str,
    f: impl FnMut(Vec<Option<Cell>>) -> Result<(), String>,
) -> Result<(), String> {
    let mut book = Xlsx::new(std::io::Cursor::new(bytes)).map_err(|e| err(path, e))?;
    rows_of(&mut book, name, path, f)
}

fn rows_of<R: std::io::Read + std::io::Seek>(
    book: &mut Xlsx<R>,
    name: &str,
    path: &Path,
    mut f: impl FnMut(Vec<Option<Cell>>) -> Result<(), String>,
) -> Result<(), String> {
    if !book.sheet_names().iter().any(|n| n == name) {
        return Err(err(path, format!("no worksheet {name}")));
    }
    let range = bounded_range(book, name, true).map_err(|e| err(path, e))?;
    let (top, left) = range.start().unwrap_or((0, 0));
    let blank = || vec![None; left as usize];
    for _ in 0..top {
        f(Vec::new())?;
    }
    for row in range.rows() {
        let mut cells = blank();
        cells.extend(row.iter().map(value));
        f(cells)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::serial;

    #[test]
    fn serials_count_days_from_30_december_1899() {
        assert_eq!(serial(1900, 3, 1), 61.0);
        assert_eq!(serial(1999, 10, 1), 36434.0);
        assert_eq!(serial(2000, 1, 1), 36526.0);
        assert_eq!(serial(2000, 3, 1), 36586.0);
        assert_eq!(serial(2005, 1, 1), 38353.0);
    }
}
