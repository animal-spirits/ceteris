//! Reading the GE reference equilibrium `ceteris reference solve` writes, from which
//! `EconWorld::from_equilibrium` starts a run.

use std::fs::{self, File};
use std::path::Path;

use arrow_array::RecordBatch;
use arrow_array::cast::AsArray;
use arrow_array::types::Float64Type;
use arrow_ipc::reader::FileReader;
use ceteris_econ::equilibrium::Equilibrium;

use crate::export::ExportError;

fn read_batch(path: &Path) -> Result<RecordBatch, ExportError> {
    let reader = FileReader::try_new(File::open(path)?, None)?;
    let mut batches = reader.collect::<Result<Vec<_>, _>>()?;
    match batches.len() {
        1 => Ok(batches.remove(0)),
        n => Err(ExportError(format!(
            "{}: {n} record batches",
            path.display()
        ))),
    }
}

fn f64_column(batch: &RecordBatch, name: &str) -> Result<Vec<f64>, ExportError> {
    let column = batch
        .column_by_name(name)
        .ok_or_else(|| ExportError(format!("missing column {name}")))?;
    let values = column
        .as_primitive_opt::<Float64Type>()
        .ok_or_else(|| ExportError(format!("column {name} is not f64")))?;
    Ok(values.values().to_vec())
}

/// Reading a reference solution from the files `ceteris reference solve --out DIR` writes
/// (ADR 0866).
pub trait EquilibriumFile: Sized {
    /// Reads `prices`, `wages`, `enterprises` and the static digest of `solution.json`.
    fn read(dir: &Path) -> Result<Self, ExportError>;
}

impl EquilibriumFile for Equilibrium {
    fn read(dir: &Path) -> Result<Equilibrium, ExportError> {
        let table = |name: &str| read_batch(&dir.join(format!("{name}.arrow")));
        let json = fs::read_to_string(dir.join("solution.json"))?;
        let key = "\"static_digest\": \"";
        let start = json
            .find(key)
            .ok_or_else(|| ExportError("solution.json has no static_digest".into()))?
            + key.len();
        let static_digest = json[start..]
            .split('"')
            .next()
            .unwrap_or_default()
            .to_string();
        let enterprises = table("enterprises")?;
        Ok(Equilibrium {
            price: f64_column(&table("prices")?, "price")?,
            wage: f64_column(&table("wages")?, "wage")?,
            employment: f64_column(&enterprises, "employment")?,
            output: f64_column(&enterprises, "output")?,
            static_digest,
        })
    }
}
