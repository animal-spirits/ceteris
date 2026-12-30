//! Where each country stands against the United States in productivity and human capital at the origin (RFC 0691), which
//! `section.catch_up` starts from.

use std::path::Path;

use arrow_array::{Array, BooleanArray};
use ceteris_econ::catch_up::Start;
use ceteris_geo::pack::{PackError, read_table};

use crate::population::{bounded, check_keys, k};

/// Logs of total factor productivity and of human capital per worker over the United States', by country.
pub const TABLE: &str = "econ_catch_up.arrow";

/// Logs past this are no economy of 2000's.
const FAR: f64 = 5.0;

/// The table of a pack of `nc` countries; `None` for a pack without it.
///
/// # Errors
///
/// Rows that are not the countries in order, a value that is out of range, and not one leader.
pub fn read(dir: &Path, nc: usize) -> Result<Option<Start>, PackError> {
    let path = dir.join(TABLE);
    if !path.exists() {
        return Ok(None);
    }
    let t = read_table(&path)?;
    let name = "econ_catch_up";
    check_keys(&t, name, &[k("country", nc)])?;
    let of = |column: &str| bounded(&t, name, column, -FAR, FAR);
    let leader = t
        .column_by_name("leader")
        .and_then(|c| c.as_any().downcast_ref::<BooleanArray>())
        .ok_or_else(|| PackError(format!("{name}: no true or false column leader")))?;
    let leaders: Vec<usize> = (0..nc).filter(|&c| leader.value(c)).collect();
    let [leader] = leaders[..] else {
        return Err(PackError(format!("{name}: {} leaders", leaders.len())));
    };
    Ok(Some(Start {
        gap: of("gap")?,
        schooling: of("schooling")?,
        leader,
    }))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use arrow_array::{ArrayRef, Float64Array, RecordBatch, UInt32Array};

    use super::*;

    #[test]
    fn the_table_reads_back() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        assert_eq!(read(dir, 2).unwrap(), None);
        let put = |gap: f64, leaders: [bool; 2]| {
            let columns: Vec<(&str, ArrayRef)> = vec![
                ("country", Arc::new(UInt32Array::from(vec![0, 1]))),
                ("gap", Arc::new(Float64Array::from(vec![gap, 0.0]))),
                ("schooling", Arc::new(Float64Array::from(vec![-0.5, 0.0]))),
                ("leader", Arc::new(BooleanArray::from(leaders.to_vec()))),
            ];
            let t = RecordBatch::try_from_iter(columns).unwrap();
            let file = std::fs::File::create(dir.join(TABLE)).unwrap();
            let mut w = arrow_ipc::writer::FileWriter::try_new(file, &t.schema()).unwrap();
            w.write(&t).unwrap();
            w.finish().unwrap();
            read(dir, 2)
        };
        let want = Start {
            gap: vec![-1.0, 0.0],
            schooling: vec![-0.5, 0.0],
            leader: 1,
        };
        assert_eq!(put(-1.0, [false, true]).unwrap(), Some(want));
        assert!(put(-1.0, [true, true]).is_err());
        assert!(put(-9.0, [false, true]).is_err());
    }
}
