//! Reading the world pack built by `ceteris pack build` (Section 16.1): Arrow IPC files, one
//! record batch per table.

use std::fs::File;
use std::path::{Path, PathBuf};

use arrow_array::cast::AsArray;
use arrow_array::types::{Float64Type, UInt8Type, UInt32Type, UInt64Type};
use arrow_array::{Array, RecordBatch};
use arrow_ipc::reader::FileReader;

use crate::graph::{EdgeList, Mode, NodeKind, NodeList, TransportGraph, TransportParams};

/// The pack format, written by `ceteris_pack::table` and checked here: the one definition
/// (#1466).
pub const PACK_FORMAT: &str = "4";

/// Schema metadata key under which [`read_table`] records the table's file stem, so a column
/// error can name its table.
const TABLE_KEY: &str = "ceteris.table";

#[derive(Debug)]
pub struct PackError(pub String);

impl std::fmt::Display for PackError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "pack: {}", self.0)
    }
}

impl std::error::Error for PackError {}

fn err(e: impl std::fmt::Display) -> PackError {
    PackError(e.to_string())
}

pub fn read_table(path: &Path) -> Result<RecordBatch, PackError> {
    let file = File::open(path).map_err(|e| err(format!("{}: {e}", path.display())))?;
    let mut batches: Vec<RecordBatch> = FileReader::try_new(file, None)
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    match batches.len() {
        1 => {
            let batch = batches.pop().unwrap();
            let stem = path
                .file_stem()
                .map_or_else(String::new, |s| s.to_string_lossy().into());
            let mut meta = batch.schema().metadata().clone();
            meta.insert(TABLE_KEY.to_owned(), stem);
            let schema = batch.schema().as_ref().clone().with_metadata(meta);
            batch.with_schema(std::sync::Arc::new(schema)).map_err(err)
        }
        n => Err(err(format!(
            "{}: expected one record batch, found {n}",
            path.display()
        ))),
    }
}

/// The `pack_format` the pack in `dir` was built with, read from the provinces table's schema;
/// empty for a pack older than the field.
pub fn format_of(dir: &Path) -> Result<String, PackError> {
    let path = dir.join("provinces.arrow");
    let file = File::open(&path).map_err(|e| err(format!("{}: {e}", path.display())))?;
    let reader = FileReader::try_new(file, None).map_err(err)?;
    Ok(reader
        .schema()
        .metadata()
        .get("pack_format")
        .cloned()
        .unwrap_or_default())
}

fn column<'a>(batch: &'a RecordBatch, name: &str) -> Result<&'a dyn Array, PackError> {
    batch
        .column_by_name(name)
        .map(|c| c.as_ref())
        .ok_or_else(|| err(format!("{}missing column '{name}'", table(batch))))
}

/// `"TABLE: "` for a batch [`read_table`] read, empty otherwise.
fn table(batch: &RecordBatch) -> String {
    batch
        .schema()
        .metadata()
        .get(TABLE_KEY)
        .map_or_else(String::new, |t| format!("{t}: "))
}

/// Refuses a null in a column the schema does not let be null: a reader that defaulted it would
/// read a broken pack as a valid one (#1466).
fn no_null(batch: &RecordBatch, name: &str, a: &dyn Array) -> Result<(), PackError> {
    match (0..a.len()).find(|&r| a.is_null(r)) {
        Some(r) => Err(err(format!("{}'{name}' is null in row {r}", table(batch)))),
        None => Ok(()),
    }
}

pub fn f64s(batch: &RecordBatch, name: &str) -> Result<Vec<f64>, PackError> {
    let a = column(batch, name)?;
    no_null(batch, name, a)?;
    Ok(a.as_primitive_opt::<Float64Type>()
        .ok_or_else(|| err(format!("{}'{name}' is not f64", table(batch))))?
        .values()
        .to_vec())
}

pub fn u32s(batch: &RecordBatch, name: &str) -> Result<Vec<u32>, PackError> {
    let a = column(batch, name)?;
    no_null(batch, name, a)?;
    Ok(a.as_primitive_opt::<UInt32Type>()
        .ok_or_else(|| err(format!("{}'{name}' is not u32", table(batch))))?
        .values()
        .to_vec())
}

/// A `u64` column that may not hold a null.
pub fn u64s(batch: &RecordBatch, name: &str) -> Result<Vec<u64>, PackError> {
    let a = column(batch, name)?;
    no_null(batch, name, a)?;
    Ok(a.as_primitive_opt::<UInt64Type>()
        .ok_or_else(|| err(format!("{}'{name}' is not u64", table(batch))))?
        .values()
        .to_vec())
}

pub fn u8s(batch: &RecordBatch, name: &str) -> Result<Vec<u8>, PackError> {
    let a = column(batch, name)?;
    no_null(batch, name, a)?;
    Ok(a.as_primitive_opt::<UInt8Type>()
        .ok_or_else(|| err(format!("{}'{name}' is not u8", table(batch))))?
        .values()
        .to_vec())
}

pub fn bools(batch: &RecordBatch, name: &str) -> Result<Vec<bool>, PackError> {
    let a = column(batch, name)?;
    no_null(batch, name, a)?;
    Ok(a.as_boolean_opt()
        .ok_or_else(|| err(format!("{}'{name}' is not bool", table(batch))))?
        .values()
        .iter()
        .collect())
}

/// A string column that may not hold a null.
pub fn strings(batch: &RecordBatch, name: &str) -> Result<Vec<String>, PackError> {
    no_null(batch, name, column(batch, name)?)?;
    Ok(strings_opt(batch, name)?
        .into_iter()
        .map(Option::unwrap_or_default)
        .collect())
}

/// A string column whose schema lets a row be null, as a currency period's open end is.
pub fn strings_opt(batch: &RecordBatch, name: &str) -> Result<Vec<Option<String>>, PackError> {
    let a = column(batch, name)?;
    if let Some(s) = a.as_string_opt::<i32>() {
        return Ok(s.iter().map(|v| v.map(str::to_owned)).collect());
    }
    let s = a
        .as_string_opt::<i64>()
        .ok_or_else(|| err(format!("{}'{name}' is not a string", table(batch))))?;
    Ok(s.iter().map(|v| v.map(str::to_owned)).collect())
}

/// Province attributes the core needs; the map reads the full table from `web/`.
#[derive(Clone, Debug)]
pub struct Provinces {
    pub id: Vec<String>,
    pub name: Vec<String>,
    pub country: Vec<String>,
    pub lon: Vec<f64>,
    pub lat: Vec<f64>,
}

impl Provinces {
    pub fn len(&self) -> usize {
        self.id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.id.is_empty()
    }

    pub fn index_of(&self, id: &str) -> Option<u32> {
        self.id.iter().position(|x| x == id).map(|i| i as u32)
    }
}

#[derive(Clone, Debug)]
pub struct Pack {
    pub dir: PathBuf,
    pub provinces: Provinces,
    pub chokepoints: Vec<String>,
    /// H3 index of each sea zone, as `TransportGraph::sea_zone` numbers them.
    pub sea_zones: Vec<String>,
    pub graph: TransportGraph,
}

impl Pack {
    pub fn load(dir: &Path, params: &TransportParams) -> Result<Self, PackError> {
        let format = format_of(dir)?;
        if format != PACK_FORMAT {
            return Err(err(format!(
                "pack format '{format}', expected '{PACK_FORMAT}'; rebuild the pack"
            )));
        }
        let p = read_table(&dir.join("provinces.arrow"))?;
        let provinces = Provinces {
            id: strings(&p, "id")?,
            name: strings(&p, "name")?,
            country: strings(&p, "country")?,
            lon: f64s(&p, "lon")?,
            lat: f64s(&p, "lat")?,
        };
        let n = read_table(&dir.join("nodes.arrow"))?;
        let kind = u8s(&n, "kind")?
            .into_iter()
            .map(|k| NodeKind::from_u8(k).ok_or_else(|| err(format!("unknown node kind {k}"))))
            .collect::<Result<_, _>>()?;
        let nodes = NodeList {
            kind,
            province: u32s(&n, "province")?,
            lon: f64s(&n, "lon")?,
            lat: f64s(&n, "lat")?,
        };
        let e = read_table(&dir.join("edges.arrow"))?;
        let mode = u8s(&e, "mode")?
            .into_iter()
            .map(|m| Mode::from_u8(m).ok_or_else(|| err(format!("unknown mode {m}"))))
            .collect::<Result<_, _>>()?;
        let edges = EdgeList {
            a: u32s(&e, "a")?,
            b: u32s(&e, "b")?,
            mode,
            length_km: f64s(&e, "length_km")?,
            tri_m: f64s(&e, "tri_m")?,
            chokepoint: u8s(&e, "chokepoint")?,
        };
        edges.check().map_err(err)?;
        let chokepoints = strings(&read_table(&dir.join("chokepoints.arrow"))?, "name")?;
        let mut graph = TransportGraph::new(provinces.len(), nodes, edges, params);
        graph.sea_zone = u32s(&n, "sea_zone")?;
        let sea_zones = strings(&read_table(&dir.join("sea_zones.arrow"))?, "h3")?;
        Ok(Self {
            dir: dir.to_owned(),
            provinces,
            chokepoints,
            sea_zones,
            graph,
        })
    }

    /// Chokepoint id (1-based, as stored on edges) by name.
    pub fn chokepoint(&self, name: &str) -> Option<u8> {
        self.chokepoints
            .iter()
            .position(|c| c == name)
            .map(|i| i as u8 + 1)
    }
}

/// The default pack location: `$CETERIS_PACK`, else `data/packs/2000` in the repository.
pub fn default_dir() -> PathBuf {
    std::env::var_os("CETERIS_PACK")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/packs/2000"))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use arrow_array::{
        BooleanArray, Float64Array, RecordBatch, StringArray, UInt8Array, UInt32Array,
    };
    use arrow_schema::{DataType, Field, Schema};

    use super::*;

    fn batch() -> RecordBatch {
        let schema = Schema::new(vec![
            Field::new("name", DataType::Utf8, true),
            Field::new("open", DataType::Utf8, true),
            Field::new("flag", DataType::Boolean, true),
            Field::new("x", DataType::Float64, true),
            Field::new("n", DataType::UInt32, true),
            Field::new("k", DataType::UInt8, true),
        ]);
        let mut meta = schema.metadata().clone();
        meta.insert(TABLE_KEY.to_owned(), "t".to_owned());
        let schema = schema.with_metadata(meta);
        RecordBatch::try_new(
            Arc::new(schema),
            vec![
                Arc::new(StringArray::from(vec![Some("a"), None])),
                Arc::new(StringArray::from(vec![Some("x"), None])),
                Arc::new(BooleanArray::from(vec![Some(true), None])),
                Arc::new(Float64Array::from(vec![Some(1.5), None])),
                Arc::new(UInt32Array::from(vec![None, Some(2)])),
                Arc::new(UInt8Array::from(vec![Some(1), Some(2)])),
            ],
        )
        .unwrap()
    }

    /// A null where the schema allows none is refused with its table and column, not read as
    /// "" or false; a nullable column reads it as `None` (#1466).
    #[test]
    fn a_null_is_refused_unless_the_column_may_hold_one() {
        let b = batch();
        assert_eq!(
            strings(&b, "name").unwrap_err().to_string(),
            "pack: t: 'name' is null in row 1"
        );
        assert_eq!(
            bools(&b, "flag").unwrap_err().to_string(),
            "pack: t: 'flag' is null in row 1"
        );
        assert_eq!(
            strings_opt(&b, "open").unwrap(),
            vec![Some("x".to_owned()), None]
        );
        assert_eq!(
            strings(&b, "missing").unwrap_err().to_string(),
            "pack: t: missing column 'missing'"
        );
        // A numeric column read as `values()` would turn a null into 0.
        assert_eq!(
            f64s(&b, "x").unwrap_err().to_string(),
            "pack: t: 'x' is null in row 1"
        );
        assert_eq!(
            u32s(&b, "n").unwrap_err().to_string(),
            "pack: t: 'n' is null in row 0"
        );
        assert_eq!(u8s(&b, "k").unwrap(), vec![1, 2]);
        assert_eq!(
            f64s(&b, "k").unwrap_err().to_string(),
            "pack: t: 'k' is not f64"
        );
    }
}
