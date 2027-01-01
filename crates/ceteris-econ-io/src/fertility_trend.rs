//! Births per woman of each country ten years before the origin and at it (RFC 0722), from which its own pace follows.

use std::path::Path;

use ceteris_geo::pack::{PackError, read_table};

use crate::population::{bounded, check_keys, k};

/// Births per woman by country, zeros for one without figures.
pub const TABLE: &str = "econ_fertility_trend.arrow";

/// The table of a pack of `nc` countries; `None` for a pack without it.
///
/// # Errors
///
/// Rows that are not the countries in order, and more births than women have.
pub fn read(dir: &Path, nc: usize) -> Result<Option<Vec<Option<[f64; 2]>>>, PackError> {
    let path = dir.join(TABLE);
    if !path.exists() {
        return Ok(None);
    }
    let t = read_table(&path)?;
    let name = "econ_fertility_trend";
    check_keys(&t, name, &[k("country", nc)])?;
    let [before, now] =
        [("before", 15.0), ("now", 15.0)].map(|(c, most)| bounded(&t, name, c, 0.0, most));
    let of = before?.into_iter().zip(now?);
    Ok(Some(
        of.map(|(a, b)| (a > 0.0 && b > 0.0).then_some([a, b]))
            .collect(),
    ))
}
