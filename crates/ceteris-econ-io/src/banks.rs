//! The pack's bank table (RFC 0589; `specs/money/SPEC.md`, Pack tables), which `section.banks` opens each
//! country's banks from.

use std::path::Path;

use ceteris_econ::banks::{CountryBanks, N_ARCHETYPE, Terms};
use ceteris_geo::pack::{PackError, read_table};

use crate::population::{bounded, check_keys, k};

/// Loans to enterprises over GDP, capital ratio and rates of 2000 by country and archetype.
pub const BANKS: &str = "econ_banks.arrow";

/// The banks of each of the pack's `nc` countries, `None` for one whose rows have no loans (ADR
/// 0369); `None` for a pack without the table.
///
/// # Errors
///
/// Rows that are not each country's archetypes in order, and a country with loans whose rows cannot
/// open a book ([`CountryBanks::is_valid`]).
pub fn read(dir: &Path, nc: usize) -> Result<Option<Vec<Option<CountryBanks>>>, PackError> {
    let path = dir.join(BANKS);
    if !path.exists() {
        return Ok(None);
    }
    let t = read_table(&path)?;
    let name = "econ_banks";
    check_keys(&t, name, &[k("country", nc), k("archetype", N_ARCHETYPE)])?;
    let loans = bounded(&t, name, "loans", 0.0, f64::MAX)?;
    let mortgages = bounded(&t, name, "mortgages", 0.0, f64::MAX)?;
    let column = |column| bounded(&t, name, column, 0.0, 1.0);
    let capital = column("capital")?;
    let (loan, funding) = (column("loan_rate")?, column("funding_rate")?);
    let cost = column("cost_rate")?;
    (0..nc)
        .map(|c| {
            let rows = c * N_ARCHETYPE..(c + 1) * N_ARCHETYPE;
            let total: f64 = loans[rows.clone()].iter().sum();
            if total == 0.0 {
                return Ok(None);
            }
            let banks = CountryBanks {
                loans: total,
                mortgages: mortgages[rows.clone()].iter().sum(),
                archetypes: std::array::from_fn(|a| {
                    let r = rows.start + a;
                    Terms {
                        share: loans[r] / total,
                        capital: capital[r],
                        loan_rate: loan[r],
                        funding_rate: funding[r],
                        cost_rate: cost[r],
                    }
                }),
            };
            if banks.is_valid() {
                Ok(Some(banks))
            } else {
                Err(PackError(format!(
                    "{name}: country {c}'s rows cannot open its banks (RFC 0589)"
                )))
            }
        })
        .collect::<Result<_, _>>()
        .map(Some)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use arrow_array::{ArrayRef, Float64Array, RecordBatch, UInt8Array, UInt32Array};

    use super::*;

    /// Two countries, the second without data; `capital` for the first one's only lender.
    fn write(dir: &Path, capital: f64) {
        let first = |x: f64| -> ArrayRef {
            let mut v = vec![0.0; 2 * N_ARCHETYPE];
            v[1] = x;
            Arc::new(Float64Array::from(v))
        };
        let n = 2 * N_ARCHETYPE;
        let country = UInt32Array::from_iter_values((0..n).map(|r| (r / N_ARCHETYPE) as u32));
        let archetype = UInt8Array::from_iter_values((0..n).map(|r| (r % N_ARCHETYPE) as u8));
        let columns: Vec<(&str, ArrayRef)> = vec![
            ("country", Arc::new(country)),
            ("archetype", Arc::new(archetype)),
            ("loans", first(0.4)),
            ("mortgages", first(0.6)),
            ("capital", first(capital)),
            ("loan_rate", first(0.08)),
            ("funding_rate", first(0.04)),
            ("cost_rate", first(0.01)),
        ];
        let t = RecordBatch::try_from_iter(columns).unwrap();
        let file = std::fs::File::create(dir.join(BANKS)).unwrap();
        let mut w = arrow_ipc::writer::FileWriter::try_new(file, &t.schema()).unwrap();
        w.write(&t).unwrap();
        w.finish().unwrap();
    }

    #[test]
    fn the_table_gives_banks_to_the_countries_with_data() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read(dir.path(), 2).unwrap(), None);
        write(dir.path(), 0.12);
        let banks = read(dir.path(), 2).unwrap().unwrap();
        assert_eq!(banks[1], None);
        let b = banks[0].unwrap();
        assert_eq!(
            (b.loans, b.mortgages, b.archetypes[1].share),
            (0.4, 0.6, 1.0)
        );
        assert_eq!(b.archetypes[1].capital, 0.12);
        assert_eq!(b.archetypes[0].share, 0.0);
        // below the Basel minimum no bank can open
        write(dir.path(), 0.07);
        assert!(read(dir.path(), 2).unwrap_err().0.contains("RFC 0589"));
    }
}
