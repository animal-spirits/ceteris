//! Births and lives of each country ten years before the origin and at it (RFC 0722), from which its own pace follows.

use std::path::Path;

use ceteris_econ::paces::Before;
use ceteris_geo::pack::{PackError, read_table};

use crate::population::{bounded, check_keys, k};

/// Births per woman and life expectancy by country, zeros for one without figures.
pub const TABLE: &str = "econ_paces.arrow";

/// The table of a pack of `nc` countries; `None` for a pack without it.
///
/// # Errors
///
/// Rows that are not the countries in order, and a figure of no people on Earth.
pub fn read(dir: &Path, nc: usize) -> Result<Option<Vec<Option<Before>>>, PackError> {
    let path = dir.join(TABLE);
    if !path.exists() {
        return Ok(None);
    }
    let t = read_table(&path)?;
    let name = "econ_paces";
    check_keys(&t, name, &[k("country", nc)])?;
    let of = |column: &str, most: f64| bounded(&t, name, column, 0.0, most);
    let births = [of("births_before", 15.0)?, of("births", 15.0)?];
    let life = [of("life_before", 120.0)?, of("life", 120.0)?];
    let at = |c: usize| {
        let x = Before {
            births: [births[0][c], births[1][c]],
            life: [life[0][c], life[1][c]],
        };
        let known = x.births.iter().chain(&x.life).all(|x| *x > 0.0);
        known.then_some(x)
    };
    Ok(Some((0..nc).map(at).collect()))
}
