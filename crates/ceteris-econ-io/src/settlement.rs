//! The pack's `econ_settlement` (ADR 0995; `specs/pop/SPEC.md`, Pack tables), which
//! `section.settlement` starts from.

use std::path::Path;

use arrow_array::RecordBatch;
use ceteris_econ::settlement::N_CLASS;
use ceteris_econ::settlement_start::SettlementStart;
use ceteris_geo::pack::{PackError, f64s, read_table, strings};

use crate::population::{bounded, check_keys, k};

/// Persons by province and settlement class, at the origin and as spread five years before.
pub const TABLE: &str = "econ_settlement.arrow";

/// The table of a pack of `n` provinces for the run provinces `economy`, with `country[i]` run
/// province i's country, and each country's income per person and region from `countries`, the
/// pack's `econ_countries`; `None` for a pack without it.
///
/// # Errors
///
/// A table out of key order or with another number of rows than its key gives, persons that are
/// negative or not finite, and a province whose persons differ between the two spreads.
pub fn read(
    dir: &Path,
    n: usize,
    economy: &[u32],
    country: &[u16],
    countries: &RecordBatch,
) -> Result<Option<SettlementStart>, PackError> {
    let path = dir.join(TABLE);
    if !path.exists() {
        return Ok(None);
    }
    let name = "econ_settlement";
    let t = read_table(&path)?;
    check_keys(&t, name, &[k("province", n), k("class", N_CLASS)])?;
    let column = |c: &str| -> Result<Vec<[f64; N_CLASS]>, PackError> {
        let v = bounded(&t, name, c, 0.0, f64::MAX)?;
        let row = |&p: &u32| std::array::from_fn(|c| v[p as usize * N_CLASS + c]);
        Ok(economy.iter().map(row).collect())
    };
    let (now, before) = (column("persons")?, column("persons_before")?);
    let sum = |c: &[f64; N_CLASS]| c.iter().sum::<f64>();
    if let Some(i) =
        (0..now.len()).find(|&i| (sum(&now[i]) - sum(&before[i])).abs() > 1e-6 * sum(&now[i]))
    {
        return Err(PackError(format!(
            "{name}: province {} has {} persons and {} as spread before",
            economy[i],
            sum(&now[i]),
            sum(&before[i])
        )));
    }
    let (gdp, region) = (f64s(countries, "gdp")?, strings(countries, "region")?);
    let mut persons = vec![0.0; gdp.len()];
    for (&c, now) in country.iter().zip(&now) {
        persons[usize::from(c)] += sum(now);
    }
    let income = gdp
        .iter()
        .zip(&persons)
        .map(|(g, n)| if *n > 0.0 { g / n } else { 0.0 });
    Ok(Some(SettlementStart {
        now,
        before,
        income: income.collect(),
        region,
    }))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use arrow_array::{ArrayRef, Float64Array, StringArray, UInt8Array, UInt32Array};

    use super::*;

    #[test]
    fn run_provinces_take_their_rows_and_countries_their_income() {
        let dir = tempfile::tempdir().unwrap();
        let countries = RecordBatch::try_from_iter([
            (
                "gdp",
                Arc::new(Float64Array::from(vec![6e4, 5e4])) as ArrayRef,
            ),
            (
                "region",
                Arc::new(StringArray::from(vec!["South Asia", ""])) as ArrayRef,
            ),
        ])
        .unwrap();
        let read = || read(dir.path(), 3, &[0, 2], &[0, 1], &countries);
        assert_eq!(read().unwrap(), None);
        let write = |persons: Vec<f64>, before: Vec<f64>| {
            let batch = RecordBatch::try_from_iter([
                (
                    "province",
                    Arc::new((0..9u32).map(|i| i / 3).collect::<UInt32Array>()) as ArrayRef,
                ),
                (
                    "class",
                    Arc::new((0..9u8).map(|i| i % 3).collect::<UInt8Array>()) as ArrayRef,
                ),
                ("persons", Arc::new(Float64Array::from(persons)) as ArrayRef),
                (
                    "persons_before",
                    Arc::new(Float64Array::from(before)) as ArrayRef,
                ),
            ])
            .unwrap();
            let file = std::fs::File::create(dir.path().join(TABLE)).unwrap();
            let mut w = arrow_ipc::writer::FileWriter::try_new(file, &batch.schema()).unwrap();
            w.write(&batch).unwrap();
            w.finish().unwrap();
        };
        let now = vec![5.0, 3.0, 2.0, 1.0, 1.0, 1.0, 0.0, 4.0, 6.0];
        let mut before = vec![6.0, 3.0, 1.0, 1.0, 1.0, 1.0, 0.0, 5.0, 5.0];
        write(now.clone(), before.clone());
        let s = read().unwrap().unwrap();
        assert_eq!(s.now, [[5.0, 3.0, 2.0], [0.0, 4.0, 6.0]]);
        assert_eq!(s.before, [[6.0, 3.0, 1.0], [0.0, 5.0, 5.0]]);
        assert_eq!(s.income, [6e3, 5e3]);
        assert_eq!(s.region, ["South Asia", ""]);
        before[8] = 7.0;
        write(now, before);
        let e = read().unwrap_err().0;
        assert!(e.contains("province 2 has 10 persons and 12"), "{e}");
    }
}
