//! The pack's greenhouse gas emissions at the origin (RFC 0680), which
//! [`EconWorld::emissions`](ceteris_econ::world::EconWorld::emissions) moves with a run.

use std::path::Path;

use ceteris_econ::emissions::{BySource, N_SOURCES};
use ceteris_geo::pack::{PackError, read_table};

use crate::population::{bounded, check_keys, k};

/// Gigagrams a year of each gas by country and source.
pub const TABLE: &str = "econ_emissions.arrow";

/// The last source, land use, whose forests can take more than they give.
const LAND: usize = N_SOURCES - 1;

/// The emissions of a pack of `nc` countries; `None` for a pack without them.
///
/// # Errors
///
/// Rows that are not each country's sources in order, and a negative value outside land use.
pub fn read(dir: &Path, nc: usize) -> Result<Option<Vec<BySource>>, PackError> {
    let path = dir.join(TABLE);
    if !path.exists() {
        return Ok(None);
    }
    let t = read_table(&path)?;
    let name = "econ_emissions";
    check_keys(&t, name, &[k("country", nc), k("source", N_SOURCES)])?;
    let gas = |column: &str| bounded(&t, name, column, f64::MIN, f64::MAX);
    let gases = [gas("co2")?, gas("ch4")?, gas("n2o")?];
    let mut out = vec![BySource::default(); nc];
    for r in 0..t.num_rows() {
        let row = gases.each_ref().map(|g| g[r]);
        if r % N_SOURCES != LAND && row.iter().any(|&x| x < 0.0) {
            return Err(PackError(format!(
                "{name}: row {r} emits less than nothing: {row:?}"
            )));
        }
        out[r / N_SOURCES][r % N_SOURCES] = row;
    }
    Ok(Some(out))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use arrow_array::{ArrayRef, Float64Array, RecordBatch, UInt8Array, UInt32Array};

    use super::*;

    /// The table reads back by country and source; a pack without it has none, land may take gas up and a mine may not.
    #[test]
    fn emissions_are_read_by_country_and_source() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        assert_eq!(read(dir, 2).unwrap(), None);
        let put = |taken_up_at: usize| {
            let n = 2 * N_SOURCES;
            let mut co2: Vec<f64> = (0..n).map(|r| r as f64).collect();
            co2[taken_up_at] = -1.0;
            let columns: Vec<(&str, ArrayRef)> = vec![
                (
                    "country",
                    Arc::new(UInt32Array::from_iter_values(
                        (0..n).map(|r| (r / N_SOURCES) as u32),
                    )),
                ),
                (
                    "source",
                    Arc::new(UInt8Array::from_iter_values(
                        (0..n).map(|r| (r % N_SOURCES) as u8),
                    )),
                ),
                ("co2", Arc::new(Float64Array::from(co2))),
                ("ch4", Arc::new(Float64Array::from(vec![2.0; n]))),
                ("n2o", Arc::new(Float64Array::from(vec![3.0; n]))),
            ];
            let t = RecordBatch::try_from_iter(columns).unwrap();
            let file = std::fs::File::create(dir.join(TABLE)).unwrap();
            let mut w = arrow_ipc::writer::FileWriter::try_new(file, &t.schema()).unwrap();
            w.write(&t).unwrap();
            w.finish().unwrap();
        };
        put(LAND);
        let got = read(dir, 2).unwrap().unwrap();
        assert_eq!(got[0][LAND], [-1.0, 2.0, 3.0]);
        assert_eq!(got[1][3], [(N_SOURCES + 3) as f64, 2.0, 3.0]);
        assert!(read(dir, 3).is_err());
        put(2);
        assert!(read(dir, 2).is_err());
    }
}
