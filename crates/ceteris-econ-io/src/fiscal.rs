//! The pack's fiscal tables (ADRs 0883 to 0907; `specs/money/SPEC.md`, Pack tables),
//! which `section.fiscal` starts each country's government from.
//!
//! A pack without `econ_revenue` has no tables (packs before #949); one with it needs the other
//! two. Rows are in key order, and a missing row or a value outside its range is refused.

use std::path::Path;

use arrow_array::RecordBatch;
use ceteris_econ::fiscal::{N_REVENUE, N_SPENDING, ROYALTIES, SEIGNIORAGE, TARIFFS, VAT};
use ceteris_econ::fiscal_start::{CountryStart, Revenue};
use ceteris_geo::pack::{PackError, bools, read_table, strings};

use crate::population::{bounded, check_keys, k};

/// 2000 revenue over GDP by country and instrument, with the rate and informality it is
/// inverted on (ADRs 0883, 0885, 0904).
pub const REVENUE: &str = "econ_revenue.arrow";
/// Debt, its interest rate and other revenue by country (ADR 0883).
pub const FISCAL: &str = "econ_fiscal.arrow";
/// 2000 primary spending over GDP by country and category (ADR 0887).
pub const SPENDING: &str = "econ_spending.arrow";

/// The public finances in 2000 of each country of `countries`, the pack's `econ_countries`, whose
/// `region` column finds the donors (ADR 0974); `None` for a pack without `econ_revenue`.
///
/// # Errors
///
/// `econ_fiscal` or `econ_spending` missing beside it, a table out of key order or with another
/// number of rows than its key gives, a value outside its range, or informality on an
/// instrument that has none (ADR 0902).
pub fn read(dir: &Path, countries: &RecordBatch) -> Result<Option<Vec<CountryStart>>, PackError> {
    if !dir.join(REVENUE).exists() {
        return Ok(None);
    }
    let region = strings(countries, "region")?;
    let nc = region.len();
    let table = |name: &str| {
        let path = dir.join(name);
        if path.exists() {
            read_table(&path)
        } else {
            Err(PackError(format!(
                "{name} is missing: a pack with {REVENUE} needs the three fiscal tables (ADR 0883)"
            )))
        }
    };

    let t = table(REVENUE)?;
    let name = "econ_revenue";
    check_keys(&t, name, &[k("country", nc), k("instrument", N_REVENUE)])?;
    let revenue = bounded(&t, name, "revenue", 0.0, f64::MAX)?;
    let unrated = bounded(&t, name, "unrated_revenue", 0.0, f64::MAX)?;
    let rate = bounded(&t, name, "statutory_rate", 0.0, 1.0)?;
    let informality = bounded(&t, name, "informality", 0.0, 1.0)?;
    let published = bools(&t, "rate_published")?;
    for r in 0..t.num_rows() {
        let i = r % N_REVENUE;
        if [TARIFFS, ROYALTIES, SEIGNIORAGE].contains(&i) && informality[r] != 0.0 {
            return Err(PackError(format!(
                "{name}: row {r} has informality {} on an instrument without any (ADR 0902)",
                informality[r]
            )));
        }
        if unrated[r] > revenue[r] || (i != VAT && unrated[r] != 0.0) {
            return Err(PackError(format!(
                "{name}: row {r} has unrated revenue {} of {} (ADR 0904)",
                unrated[r], revenue[r]
            )));
        }
    }

    let t = table(FISCAL)?;
    let name = "econ_fiscal";
    check_keys(&t, name, &[k("country", nc)])?;
    let debt = bounded(&t, name, "debt", 0.0, f64::MAX)?;
    let other = bounded(&t, name, "other_revenue", 0.0, f64::MAX)?;
    let interest = bounded(&t, name, "interest_rate", 0.0, f64::MAX)?;

    let t = table(SPENDING)?;
    let name = "econ_spending";
    check_keys(&t, name, &[k("country", nc), k("category", N_SPENDING)])?;
    let spending = bounded(&t, name, "spending", 0.0, f64::MAX)?;

    Ok(Some(
        region
            .into_iter()
            .enumerate()
            .map(|(c, region)| CountryStart {
                revenue: std::array::from_fn(|i| {
                    let r = c * N_REVENUE + i;
                    Revenue {
                        revenue: revenue[r],
                        unrated: unrated[r],
                        statutory_rate: rate[r],
                        rate_published: published[r],
                        informality: informality[r],
                    }
                }),
                other_revenue: other[c],
                spending: std::array::from_fn(|j| spending[c * N_SPENDING + j]),
                debt: debt[c],
                interest_rate: interest[c],
                region,
            })
            .collect(),
    ))
}

/// Each country's fuel taxes less fuel subsidies in 2000 over GDP (ADR 0999).
pub const ENERGY: &str = "econ_energy_wedges.arrow";

/// The fuel taxes of a pack of `nc` countries; `None` for a pack without them.
///
/// # Errors
///
/// Rows that are not the countries in order, and a ratio of 1 or more either way.
pub fn read_energy(dir: &Path, nc: usize) -> Result<Option<Vec<f64>>, PackError> {
    let path = dir.join(ENERGY);
    if !path.exists() {
        return Ok(None);
    }
    let t = read_table(&path)?;
    check_keys(&t, "econ_energy_wedges", &[k("country", nc)])?;
    bounded(&t, "econ_energy_wedges", "fuels", -1.0, 1.0).map(Some)
}

/// The state's part of each country's oil and gas extraction and of its power in 2000 (ADR 1215).
pub const STATE_SHARE: &str = "econ_state_share.arrow";

/// The state's shares, `[oil_gas, power]`, of a pack of `nc` countries; `None` for a pack without them.
///
/// # Errors
///
/// Rows that are not the countries in order, and a share outside 0 to 1.
pub fn read_state_share(dir: &Path, nc: usize) -> Result<Option<Vec<[f64; 2]>>, PackError> {
    let path = dir.join(STATE_SHARE);
    if !path.exists() {
        return Ok(None);
    }
    let t = read_table(&path)?;
    let name = "econ_state_share";
    check_keys(&t, name, &[k("country", nc)])?;
    let oil_gas = bounded(&t, name, "oil_gas", 0.0, 1.0)?;
    let power = bounded(&t, name, "power", 0.0, 1.0)?;
    Ok(Some(
        oil_gas
            .into_iter()
            .zip(power)
            .map(|(o, p)| [o, p])
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use arrow_array::{ArrayRef, BooleanArray, Float64Array, StringArray, UInt8Array, UInt32Array};

    use super::*;

    fn write(dir: &Path, name: &str, columns: Vec<(&str, ArrayRef)>) {
        let t = RecordBatch::try_from_iter(columns).unwrap();
        let file = std::fs::File::create(dir.join(name)).unwrap();
        let mut w = arrow_ipc::writer::FileWriter::try_new(file, &t.schema()).unwrap();
        w.write(&t).unwrap();
        w.finish().unwrap();
    }

    fn f(v: Vec<f64>) -> ArrayRef {
        Arc::new(Float64Array::from(v))
    }

    /// Keys of `nc` countries by `n` rows each.
    fn keys(nc: u32, n: u8) -> (ArrayRef, ArrayRef) {
        let rows = || (0..nc).flat_map(|c| (0..n).map(move |i| (c, i)));
        (
            Arc::new(UInt32Array::from_iter_values(rows().map(|r| r.0))),
            Arc::new(UInt8Array::from_iter_values(rows().map(|r| r.1))),
        )
    }

    fn revenue(dir: &Path, unrated: f64, tariff_informality: f64) {
        let (country, instrument) = keys(2, 8);
        let by = |g: &dyn Fn(usize, usize) -> f64| f((0..16).map(|r| g(r / 8, r % 8)).collect());
        write(
            dir,
            REVENUE,
            vec![
                ("country", country),
                ("instrument", instrument),
                ("revenue", by(&|c, i| 0.01 * (c * 8 + i) as f64)),
                (
                    "unrated_revenue",
                    by(&|c, i| if (c, i) == (1, VAT) { unrated } else { 0.0 }),
                ),
                (
                    "statutory_rate",
                    by(&|_, i| if i == VAT { 0.2 } else { 0.0 }),
                ),
                (
                    "informality",
                    by(&|_, i| match i {
                        TARIFFS => tariff_informality,
                        ROYALTIES | SEIGNIORAGE => 0.0,
                        _ => 0.3,
                    }),
                ),
                (
                    "rate_published",
                    Arc::new(BooleanArray::from(
                        (0..16).map(|r| r % 8 == VAT).collect::<Vec<_>>(),
                    )),
                ),
            ],
        );
    }

    /// Fuel taxes and subsidies read back by country; a pack without the table has none, and a
    /// ratio beyond the whole of GDP is refused.
    #[test]
    fn fuel_taxes_are_read_by_country() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        assert_eq!(read_energy(dir, 2).unwrap(), None);
        let put = |fuels: Vec<f64>| {
            let country = Arc::new(UInt32Array::from(vec![0, 1])) as ArrayRef;
            write(dir, ENERGY, vec![("country", country), ("fuels", f(fuels))]);
        };
        put(vec![0.02, -0.06]);
        assert_eq!(read_energy(dir, 2).unwrap(), Some(vec![0.02, -0.06]));
        assert!(read_energy(dir, 3).is_err());
        put(vec![0.02, 1.5]);
        assert!(read_energy(dir, 2).is_err());
    }

    /// The state's shares read back by country; a pack without the table has none, and a share above 1 is refused.
    #[test]
    fn state_shares_are_read_by_country() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        assert_eq!(read_state_share(dir, 2).unwrap(), None);
        let put = |power: Vec<f64>| {
            let country = Arc::new(UInt32Array::from(vec![0, 1])) as ArrayRef;
            let oil_gas = f(vec![1.0, 0.0]);
            let columns = vec![
                ("country", country),
                ("oil_gas", oil_gas),
                ("power", f(power)),
            ];
            write(dir, STATE_SHARE, columns);
        };
        put(vec![0.3, 0.8]);
        assert_eq!(
            read_state_share(dir, 2).unwrap(),
            Some(vec![[1.0, 0.3], [0.0, 0.8]])
        );
        assert!(read_state_share(dir, 3).is_err());
        put(vec![0.3, 1.2]);
        assert!(read_state_share(dir, 2).is_err());
    }

    /// The three tables read back at their keys; a missing table, informality on tariffs and
    /// unrated revenue above the revenue are refused, naming the table.
    #[test]
    fn the_tables_are_read_at_their_keys() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let countries = |region: Vec<&str>| {
            let column = Arc::new(StringArray::from(region)) as ArrayRef;
            RecordBatch::try_from_iter([("region", column)]).unwrap()
        };
        let two = countries(vec!["ECS", ""]);
        assert_eq!(read(dir, &two).unwrap(), None);
        revenue(dir, 0.02, 0.0);
        assert!(read(dir, &two).unwrap_err().0.contains(FISCAL));
        write(
            dir,
            FISCAL,
            vec![
                ("country", Arc::new(UInt32Array::from(vec![0, 1]))),
                ("debt", f(vec![0.6, 0.4])),
                ("other_revenue", f(vec![0.03, 0.02])),
                ("interest_rate", f(vec![0.05, 0.07])),
            ],
        );
        let (country, category) = keys(2, 8);
        write(
            dir,
            SPENDING,
            vec![
                ("country", country),
                ("category", category),
                ("spending", f((0..16).map(|r| 0.001 * r as f64).collect())),
            ],
        );
        let t = read(dir, &two).unwrap().unwrap();
        assert_eq!(
            t[1].revenue[VAT],
            Revenue {
                revenue: 0.1,
                unrated: 0.02,
                statutory_rate: 0.2,
                rate_published: true,
                informality: 0.3,
            }
        );
        assert_eq!(t[0].revenue[TARIFFS].informality, 0.0);
        assert_eq!((t[1].debt, t[1].interest_rate), (0.4, 0.07));
        assert_eq!((t[0].region.as_str(), t[1].region.as_str()), ("ECS", ""));
        assert_eq!(t[1].spending[3], 0.011);
        assert!(
            read(dir, &countries(vec![""; 3]))
                .unwrap_err()
                .0
                .contains("econ_revenue: 16 rows")
        );

        revenue(dir, 0.02, 0.1);
        assert!(read(dir, &two).unwrap_err().0.contains("ADR 0902"));
        revenue(dir, 0.2, 0.0);
        assert!(read(dir, &two).unwrap_err().0.contains("ADR 0904"));
    }
}
