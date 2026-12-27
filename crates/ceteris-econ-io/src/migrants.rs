//! The pack's `econ_migrants` (ADR 0988; `specs/pop/SPEC.md`, Pack tables), which
//! `section.migration` starts from.

use std::path::Path;

use ceteris_econ::migration_start::{Migrants, Pair};
use ceteris_geo::pack::{PackError, Provinces, read_table, u32s};

use crate::population::bounded;

/// Residents from abroad and yearly movers by country pair.
pub const TABLE: &str = "econ_migrants.arrow";

/// The table of a pack of `nc` countries, with the centroids of the run provinces, `economy[i]`
/// being the pack province of run province i; `None` for a pack without it.
///
/// # Errors
///
/// Rows out of (origin, destination) order or naming a country the pack lacks, a stock or flow
/// that is negative or not finite, and persons from abroad born in the country itself.
pub fn read(
    dir: &Path,
    provinces: &Provinces,
    economy: &[u32],
    nc: usize,
) -> Result<Option<Migrants>, PackError> {
    let path = dir.join(TABLE);
    if !path.exists() {
        return Ok(None);
    }
    let name = "econ_migrants";
    let t = read_table(&path)?;
    let (origin, destination) = (u32s(&t, "origin")?, u32s(&t, "destination")?);
    let stock = bounded(&t, name, "stock", 0.0, f64::MAX)?;
    let flow = bounded(&t, name, "flow", 0.0, f64::MAX)?;
    let mut pairs = Vec::with_capacity(t.num_rows());
    for r in 0..t.num_rows() {
        let key = (origin[r], destination[r]);
        let refuse = |why: &str| Err(PackError(format!("{name}: row {r}, {key:?}, {why}")));
        if r > 0 && (origin[r - 1], destination[r - 1]) >= key {
            return refuse("is not after the row before it");
        }
        let (origin, destination) = (key.0 as usize, key.1 as usize);
        if origin >= nc || destination >= nc {
            return refuse("names no country");
        }
        if origin == destination && stock[r] != 0.0 {
            return refuse("counts a country's own persons as from abroad");
        }
        pairs.push(Pair {
            origin,
            destination,
            stock: stock[r],
            flow: flow[r],
        });
    }
    let at = economy.iter().map(|&p| {
        let p = p as usize;
        [provinces.lon[p], provinces.lat[p]]
    });
    Ok(Some(Migrants {
        pairs,
        at: at.collect(),
    }))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use arrow_array::{ArrayRef, Float64Array, RecordBatch, UInt32Array};

    use super::*;

    fn write(dir: &Path, rows: &[(u32, u32, f64, f64)]) {
        let u = |f: fn(&(u32, u32, f64, f64)) -> u32| -> ArrayRef {
            Arc::new(rows.iter().map(f).collect::<UInt32Array>())
        };
        let f = |f: fn(&(u32, u32, f64, f64)) -> f64| -> ArrayRef {
            Arc::new(rows.iter().map(f).collect::<Float64Array>())
        };
        let batch = RecordBatch::try_from_iter([
            ("origin", u(|r| r.0)),
            ("destination", u(|r| r.1)),
            ("stock", f(|r| r.2)),
            ("flow", f(|r| r.3)),
        ])
        .unwrap();
        let file = std::fs::File::create(dir.join(TABLE)).unwrap();
        let mut w = arrow_ipc::writer::FileWriter::try_new(file, &batch.schema()).unwrap();
        w.write(&batch).unwrap();
        w.finish().unwrap();
    }

    #[test]
    fn rows_are_pairs_in_order_and_provinces_have_their_centroids() {
        let dir = tempfile::tempdir().unwrap();
        let provinces = Provinces {
            id: vec!["a".into(), "b".into(), "c".into()],
            name: vec![String::new(); 3],
            country: vec!["A".into(), "A".into(), "B".into()],
            lon: vec![1.0, 2.0, 3.0],
            lat: vec![4.0, 5.0, 6.0],
        };
        let read = |economy: &[u32]| read(dir.path(), &provinces, economy, 2);
        assert_eq!(read(&[0, 2]).unwrap(), None);
        write(
            dir.path(),
            &[(0, 0, 0.0, 7.0), (0, 1, 10.0, 2.0), (1, 0, 0.0, 1.0)],
        );
        let m = read(&[0, 2]).unwrap().unwrap();
        assert_eq!(m.at, [[1.0, 4.0], [3.0, 6.0]]);
        assert_eq!(m.pairs.len(), 3);
        assert_eq!((m.pairs[1].stock, m.pairs[1].flow), (10.0, 2.0));
        for (rows, why) in [
            (vec![(0, 1, 1.0, 1.0), (0, 0, 0.0, 1.0)], "not after"),
            (vec![(0, 2, 1.0, 1.0)], "no country"),
            (vec![(0, 0, 1.0, 1.0)], "from abroad"),
            (vec![(0, 1, 1.0, -1.0)], "flow -1"),
        ] {
            write(dir.path(), &rows);
            let e = read(&[0]).unwrap_err().0;
            assert!(e.contains(why), "{e}");
        }
    }
}
