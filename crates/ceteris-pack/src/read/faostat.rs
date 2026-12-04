//! FAOSTAT crop and livestock production, the bulk normalized file
//! (`Production_Crops_Livestock_E_All_Data_(Normalized).zip`, one CSV): one row per area, item,
//! element and year. Read as bytes, since FAO's area names are not always UTF-8.

use std::path::Path;

use csv::ByteRecord;

use super::{ByYear, err, with_member};

pub const QCL: &str = "Production_Crops_Livestock_E_All_Data_(Normalized).zip";
/// FAOSTAT's area code of the world total.
pub const WORLD: &str = "5000";
/// Element code of production (tonnes).
pub const PRODUCTION: &str = "5510";

/// The yearly values of one area and element for each of `items`, in their order, in one pass; a
/// row without a value is left out.
pub fn series(
    path: &Path,
    area: &str,
    items: &[&str],
    element: &str,
) -> Result<Vec<ByYear>, String> {
    with_member(
        path,
        |n| n.ends_with("_All_Data_(Normalized).csv"),
        |r| {
            let mut csv = csv::ReaderBuilder::new()
                .has_headers(false)
                .flexible(true)
                .from_reader(r);
            let mut row = ByteRecord::new();
            if !csv.read_byte_record(&mut row).map_err(|e| err(path, e))? {
                return Err(err(path, "empty file"));
            }
            let col = |name: &str| {
                row.iter()
                    .position(|c| c.strip_prefix(b"\xef\xbb\xbf").unwrap_or(c) == name.as_bytes())
                    .ok_or_else(|| err(path, format!("no column {name}")))
            };
            let [a, i, e, y, v] =
                ["Area Code", "Item Code", "Element Code", "Year", "Value"].map(col);
            let (a, i, e, y, v) = (a?, i?, e?, y?, v?);
            fn text(row: &ByteRecord, k: usize) -> Result<&str, std::str::Utf8Error> {
                std::str::from_utf8(row.get(k).unwrap_or(b"")).map(str::trim)
            }
            let mut out = vec![ByYear::new(); items.len()];
            while csv.read_byte_record(&mut row).map_err(|e| err(path, e))? {
                if (text(&row, a), text(&row, e)) != (Ok(area), Ok(element)) {
                    continue;
                }
                let Some(k) = text(&row, i)
                    .ok()
                    .and_then(|c| items.iter().position(|x| *x == c))
                else {
                    continue;
                };
                let item = items[k];
                let year = text(&row, y)
                    .ok()
                    .and_then(|t| t.parse::<i64>().ok())
                    .ok_or_else(|| err(path, format!("item {item}: a row without a year")))?;
                let Some(value) = text(&row, v).ok().and_then(crate::numeric::parse_f64) else {
                    continue;
                };
                if out[k].insert(year, value).is_some() {
                    return Err(err(path, format!("item {item}: year {year} twice")));
                }
            }
            Ok(out)
        },
    )
}
