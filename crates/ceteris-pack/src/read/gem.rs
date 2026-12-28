//! World Bank Global Economic Monitor (`wb-gem`): monthly series by country from its bulk zip.

use std::collections::BTreeMap;
use std::path::Path;

use super::xlsx::{Cell, each_row_named_in};
use super::{err, read_member_with_limit};

/// The bulk download.
pub const GEM: &str = "GemDataEXTR.zip";
/// Local currency per US dollar, period average, in the economy's newest currency extended
/// backward at its fixed conversion rates, so a redenomination or a euro entry is a constant
/// factor (ADR 0677).
pub const EXCHANGE_RATE: &str =
    "Exchange rate, new LCU per USD extended backward, period average.xlsx";
/// Consumer price index, not seasonally adjusted.
pub const CPI: &str = "CPI Price, nominal, not seas. adj..xlsx";
/// Reserves of the monetary authorities, US dollars, millions.
pub const RESERVES: &str = "Total Reserves.xlsx";
const SHEET: &str = "monthly";
// Each workbook is a few megabytes unpacked.
const MEMBER_MAX: usize = 64 * 1024 * 1024;

/// Values by (year, month), keyed by GEM's economy name.
pub type Monthly = BTreeMap<String, BTreeMap<(i32, u32), f64>>;

/// `1999M12` as (1999, 12).
fn period(cell: Option<&Cell>) -> Option<(i32, u32)> {
    let (y, m) = cell?.text()?.trim().split_once('M')?;
    let (y, m): (i32, u32) = (y.parse().ok()?, m.parse().ok()?);
    (y.to_string().len() == 4 && (1..=12).contains(&m)).then_some((y, m))
}

/// The `monthly` sheet of workbook `member` in the zip at `path`: economy names along its first
/// row with a value (from column B), periods down column A; `NA` cells are missing.
pub fn read_monthly(path: &Path, member: &str) -> Result<Monthly, String> {
    let bytes = read_member_with_limit(path, |n| n.rsplit('/').next() == Some(member), MEMBER_MAX)?;
    let origin = path.join(member);
    let mut names: BTreeMap<usize, String> = BTreeMap::new();
    let mut out = Monthly::new();
    each_row_named_in(bytes, &origin, SHEET, |cells| {
        if names.is_empty() {
            for (j, c) in cells.iter().enumerate().skip(1) {
                let Some(c) = c else { continue };
                let name = c.to_text().trim().to_owned();
                if names.values().any(|n| *n == name) {
                    return Err(err(&origin, format!("economy {name} appears twice")));
                }
                names.insert(j, name);
            }
            return Ok(());
        }
        let Some(at) = period(cells.first().and_then(Option::as_ref)) else {
            return Ok(());
        };
        for (j, c) in cells.iter().enumerate().skip(1) {
            let x = match c {
                None => continue,
                Some(Cell::Text(t)) if matches!(t.trim(), "NA" | "") => continue,
                Some(Cell::Number(x)) => *x,
                Some(Cell::Text(t)) => {
                    return Err(err(&origin, format!("{at:?}: {t} is not a number")));
                }
            };
            let name = names
                .get(&j)
                .ok_or_else(|| err(&origin, format!("{at:?}: a value under no economy")))?;
            out.entry(name.clone()).or_default().insert(at, x);
        }
        Ok(())
    })?;
    if names.is_empty() {
        return Err(err(&origin, "no economy names"));
    }
    Ok(out)
}
