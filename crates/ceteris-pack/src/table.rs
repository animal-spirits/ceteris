//! Writing one pack table as an Arrow IPC file, and reading its columns back.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use arrow_array::types::ArrowPrimitiveType;
use arrow_array::{Array, ArrayRef, PrimitiveArray, RecordBatch};
use arrow_ipc::reader::FileReader;
use arrow_ipc::writer::FileWriter;
use arrow_schema::{ArrowError, Field, Schema};
use sha2::{Digest, Sha256};

pub use ceteris_geo::pack::PACK_FORMAT;

/// The geography tables `pack build` writes.
pub const GEO_TABLES: [&str; 8] = [
    "provinces.arrow",
    "countries.arrow",
    "cells.arrow",
    "counties.arrow",
    "nodes.arrow",
    "edges.arrow",
    "sea_zones.arrow",
    "chokepoints.arrow",
];

/// Every table of a built pack: the geography tables, then the economy's
/// (`econ::build::TABLES`). The build checks it wrote these and no other; `subset` reads them
/// (#1466).
pub fn pack_tables() -> impl Iterator<Item = &'static str> {
    GEO_TABLES.into_iter().chain(crate::econ::build::TABLES)
}

/// Lowercase hex of a digest, as `hexdigest()` writes it.
pub fn hex(digest: impl AsRef<[u8]>) -> String {
    digest.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// One column of a table as arrays of type `A`, one per batch in order; a null is an error.
pub fn arrays<A: Array + Clone + 'static>(path: &Path, name: &str) -> Result<Vec<A>, String> {
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let reader =
        FileReader::try_new(File::open(path).map_err(|e| fail(&e))?, None).map_err(|e| fail(&e))?;
    let mut out = Vec::new();
    for batch in reader {
        let batch = batch.map_err(|e| fail(&e))?;
        let a = batch
            .column_by_name(name)
            .ok_or_else(|| fail(&format!("no column {name}")))?;
        let a = a.as_any().downcast_ref::<A>().ok_or_else(|| {
            fail(&format!(
                "{name} is {}, not the type asked for",
                a.data_type()
            ))
        })?;
        if a.null_count() > 0 {
            return Err(fail(&format!("null in {name}")));
        }
        out.push(a.clone());
    }
    Ok(out)
}

/// Whether `column` is an imputation flag by its name (ADR 0862): `imputed`, or a name ending in
/// `_imputed` or `_estimated`.
pub fn is_flag(column: &str) -> bool {
    column == "imputed" || column.ends_with("_imputed") || column.ends_with("_estimated")
}

/// The rows of the table at `path` and, for each boolean imputation flag column ([`is_flag`]) in
/// schema order, the rows it marks true.
pub fn flag_counts(path: &Path) -> Result<(u64, Vec<(String, u64)>), String> {
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let reader =
        FileReader::try_new(File::open(path).map_err(|e| fail(&e))?, None).map_err(|e| fail(&e))?;
    let schema = reader.schema();
    let flags: Vec<usize> = (schema.fields().iter().enumerate())
        .filter(|(_, f)| is_flag(f.name()) && *f.data_type() == arrow_schema::DataType::Boolean)
        .map(|(i, _)| i)
        .collect();
    let mut counts = vec![0_u64; flags.len()];
    let mut rows = 0_u64;
    for batch in reader {
        let batch = batch.map_err(|e| fail(&e))?;
        rows += batch.num_rows() as u64;
        for (count, &i) in counts.iter_mut().zip(&flags) {
            let column = batch.column(i);
            let a = (column.as_any())
                .downcast_ref::<arrow_array::BooleanArray>()
                .ok_or_else(|| fail(&"a flag column is not boolean"))?;
            *count += a.true_count() as u64;
        }
    }
    Ok((
        rows,
        flags
            .iter()
            .map(|&i| schema.field(i).name().clone())
            .zip(counts)
            .collect(),
    ))
}

/// One primitive column of a table, every batch in order.
pub fn values<T: ArrowPrimitiveType>(path: &Path, name: &str) -> Result<Vec<T::Native>, String> {
    Ok(arrays::<PrimitiveArray<T>>(path, name)?
        .iter()
        .flat_map(|a| a.values().iter().copied())
        .collect())
}

fn io_error(e: ArrowError) -> io::Error {
    io::Error::other(e)
}

/// Writes `batch` to `path` with `pack_format` in the schema metadata and returns the SHA-256
/// of the file's bytes.
///
/// Arrow serialises schema metadata in hash-map order, which differs between runs, so any
/// entry beyond `pack_format` would make the bytes non-deterministic and is refused.
pub fn write(
    path: &Path,
    batch: &RecordBatch,
    metadata: &BTreeMap<String, String>,
) -> io::Result<[u8; 32]> {
    if !metadata.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "schema metadata beyond pack_format is not byte-deterministic",
        ));
    }
    let schema = Arc::new(
        Schema::new(batch.schema().fields().clone())
            .with_metadata([("pack_format".to_owned(), PACK_FORMAT.to_owned())]),
    );
    let batch = batch
        .clone()
        .with_schema(Arc::clone(&schema))
        .map_err(io_error)?;
    // A new file beside `path`, renamed over it: whatever `path` was (a link into another
    // directory, say) is replaced, never written through.
    let part = part_beside(path)?;
    let written = File::options()
        .write(true)
        .create_new(true)
        .open(&part)
        .and_then(|file| {
            let mut writer =
                FileWriter::try_new(BufWriter::new(file), &schema).map_err(io_error)?;
            writer.write(&batch).map_err(io_error)?;
            writer.finish().map_err(io_error)?;
            writer.into_inner().map_err(io_error)?.flush()
        })
        .and_then(|()| std::fs::rename(&part, path));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    Ok(Sha256::digest(std::fs::read(path)?).into())
}

/// A file name in `path`'s directory that no other write of this process uses.
fn part_beside(path: &Path) -> io::Result<PathBuf> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let name = path.file_name().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{}: not a file path", path.display()),
        )
    })?;
    let mut part = OsString::from(".");
    part.push(name);
    part.push(format!(
        ".{}-{}.part",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    Ok(path.with_file_name(part))
}

/// A record batch of `columns`, every field nullable as pyarrow writes them.
pub fn batch(columns: Vec<(String, ArrayRef)>) -> Result<RecordBatch, String> {
    let fields: Vec<Field> = columns
        .iter()
        .map(|(name, a)| Field::new(name, a.data_type().clone(), true))
        .collect();
    RecordBatch::try_new(
        Arc::new(Schema::new(fields)),
        columns.into_iter().map(|(_, a)| a).collect(),
    )
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow_array::{Float64Array, Int64Array};

    #[test]
    fn the_pack_lists_each_table_once() {
        let names: Vec<&str> = pack_tables().collect();
        let distinct: std::collections::BTreeSet<&str> = names.iter().copied().collect();
        assert_eq!(names.len(), distinct.len(), "{names:?}");
        assert_eq!(
            names.len(),
            GEO_TABLES.len() + crate::econ::build::TABLES.len()
        );
        assert!(names.iter().all(|n| n.ends_with(".arrow")));
    }

    fn batch() -> RecordBatch {
        let cols: Vec<(&str, ArrayRef)> = vec![
            ("id", Arc::new(Int64Array::from(vec![1, 2, 3]))),
            ("x", Arc::new(Float64Array::from(vec![0.5, 1.5, 2.5]))),
        ];
        RecordBatch::try_from_iter(cols).unwrap()
    }

    #[test]
    fn table_write_is_byte_deterministic() {
        let dir = tempfile::tempdir().unwrap();
        let none = BTreeMap::new();
        let (p, q) = (dir.path().join("p.arrow"), dir.path().join("q.arrow"));
        let (hp, hq) = (
            write(&p, &batch(), &none).unwrap(),
            write(&q, &batch(), &none).unwrap(),
        );
        assert_eq!(hp, hq);
        assert_eq!(std::fs::read(&p).unwrap(), std::fs::read(&q).unwrap());
        let back = arrow_ipc::reader::FileReader::try_new(File::open(&p).unwrap(), None).unwrap();
        assert_eq!(back.schema().metadata()["pack_format"], "3");
    }

    #[cfg(unix)]
    #[test]
    fn a_link_at_the_path_is_replaced_not_written_through() {
        let dir = tempfile::tempdir().unwrap();
        let outside = dir.path().join("outside.txt");
        std::fs::write(&outside, "keep").unwrap();
        let p = dir.path().join("p.arrow");
        std::os::unix::fs::symlink(&outside, &p).unwrap();
        write(&p, &batch(), &BTreeMap::new()).unwrap();
        assert_eq!(std::fs::read_to_string(&outside).unwrap(), "keep");
        assert!(std::fs::symlink_metadata(&p).unwrap().file_type().is_file());
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names.len(), 2, "{names:?}");
    }

    #[test]
    fn extra_metadata_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let extra: BTreeMap<String, String> = [("a".to_owned(), "1".to_owned())].into();
        let err = write(&dir.path().join("p.arrow"), &batch(), &extra).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
    }
}
