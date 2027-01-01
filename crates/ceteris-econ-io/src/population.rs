//! The pack's population tables (RFC 0483, ADRs 0716 to 0721; RFC 0547, ADRs 0895 to 0897;
//! `specs/pop/SPEC.md`, Pack tables and Run switch), which `section.population` builds the
//! population section from.
//!
//! A pack without `econ_cohorts` has no tables (the fixture, packs before #949); one with it needs
//! the mortality standard, mortality, fertility and progression tables too. `econ_headship` is
//! optional: the CI pack does not have it yet (#1604). Every table is read at its natural key in
//! order, and a row out of order, a missing row or a value outside its range is refused.

use std::path::Path;

use arrow_array::RecordBatch;
use arrow_schema::DataType;
use ceteris_econ::pop::{
    CountryMortality, ENTRY_BAND, FERT_BANDS, InfantStart, LifeTables, N_AGE, N_BANDS, N_EDU,
    N_SEX, OPEN, PACK_CELLS, PROGRESSION_ROWS, PackTables, age_of, band_of,
};
use ceteris_geo::pack::{PackError, f64s, read_table, u8s, u32s, u64s};

/// Persons by pack province, band, sex and education (ADR 0717).
pub const COHORTS: &str = "econ_cohorts.arrow";
/// The Brass standard of each country, survivorship by sex at ages 0, 5, ..., 100 (ADR 0897).
pub const MORTALITY_STANDARD: &str = "econ_mortality_standard.arrow";
/// Brass slope, national level, levels by education and e100 by sex, per country (ADRs 0895 to
/// 0897, 0723), and the life-table columns of RFC 0556 ([`LIFE_COLUMN`]).
pub const MORTALITY: &str = "econ_mortality.arrow";
/// The first of `econ_mortality`'s life-table columns (RFC 0556): a pack without it was built
/// before them, and `section.population` is refused on it.
pub const LIFE_COLUMN: &str = "m_over_h_male_0";
/// The sexes as `econ_mortality`'s columns spell them.
const SEXES: [&str; N_SEX] = ["male", "female"];
/// TFR and mean age at childbearing by country and education (ADR 0719).
pub const FERTILITY: &str = "econ_fertility.arrow";
/// Progression rates by country, sex and start band 2..6 (ADRs 0720, 0730, 0731).
pub const PROGRESSION: &str = "econ_progression.arrow";
/// Households per person by country, band and sex (ADR 0721), optional.
pub const HEADSHIP: &str = "econ_headship.arrow";

fn err(msg: impl Into<String>) -> PackError {
    PackError(msg.into())
}

/// A key column of `t`, `u8` or `u32`.
fn key(t: &RecordBatch, name: &str) -> Result<Vec<u32>, PackError> {
    match t.column_by_name(name).map(|c| c.data_type()) {
        Some(DataType::UInt8) => Ok(u8s(t, name)?.into_iter().map(u32::from).collect()),
        _ => u32s(t, name),
    }
}

/// One key of a table: its column, how many values it takes, and the value of index i,
/// `first + step * i`.
pub(crate) struct Key {
    name: &'static str,
    len: usize,
    first: u32,
    step: u32,
}

pub(crate) const fn k(name: &'static str, len: usize) -> Key {
    Key {
        name,
        len,
        first: 0,
        step: 1,
    }
}

/// Whether `t` has one row per combination of `keys`, the last key fastest, in that order.
pub(crate) fn check_keys(t: &RecordBatch, table: &str, keys: &[Key]) -> Result<(), PackError> {
    if let Some(empty) = keys.iter().find(|k| k.len == 0) {
        return Err(err(format!("{table}: no {} to read", empty.name)));
    }
    let rows: usize = keys.iter().map(|k| k.len).product();
    if t.num_rows() != rows {
        return Err(err(format!(
            "{table}: {} rows, expected {rows} ({})",
            t.num_rows(),
            keys.iter()
                .map(|k| format!("{} {}", k.len, k.name))
                .collect::<Vec<_>>()
                .join(" x ")
        )));
    }
    let mut stride = rows;
    for key_spec in keys {
        stride /= key_spec.len;
        let col = key(t, key_spec.name)?;
        for (r, &v) in col.iter().enumerate() {
            let i = (r / stride) % key_spec.len;
            let want = u64::from(key_spec.first) + u64::from(key_spec.step) * i as u64;
            if u64::from(v) != want {
                return Err(err(format!(
                    "{table}: row {r} has {} {v}, expected {want}: rows are not in key order",
                    key_spec.name
                )));
            }
        }
    }
    Ok(())
}

/// Column `name` of `t`, every value finite and in `[lo, hi]`.
pub(crate) fn bounded(
    t: &RecordBatch,
    table: &str,
    name: &str,
    lo: f64,
    hi: f64,
) -> Result<Vec<f64>, PackError> {
    let v = f64s(t, name)?;
    match v
        .iter()
        .position(|x| !(x.is_finite() && (lo..=hi).contains(x)))
    {
        Some(r) => Err(err(format!(
            "{table}: row {r} has {name} {}, outside [{lo}, {hi}]",
            v[r]
        ))),
        None => Ok(v),
    }
}

/// The pack's population tables for a run over the economy's provinces, `economy[i]` being the
/// pack province of run province i of `n_pack`, and `nc` countries; `None` for a pack without
/// `econ_cohorts`.
///
/// # Errors
///
/// A table missing beside `econ_cohorts` (`econ_headship` aside), out of key order, with
/// another number of rows than its key gives, or with a value outside its range.
pub fn read(
    dir: &Path,
    n_pack: usize,
    economy: &[u32],
    nc: usize,
) -> Result<Option<PackTables>, PackError> {
    if !dir.join(COHORTS).exists() {
        return Ok(None);
    }
    let table = |name: &str| {
        let path = dir.join(name);
        if path.exists() {
            read_table(&path)
        } else {
            Err(err(format!(
                "{name} is missing: a pack with {COHORTS} needs every population table but \
                 {HEADSHIP} (ADR 0716)"
            )))
        }
    };

    let t = table(COHORTS)?;
    check_keys(
        &t,
        "econ_cohorts",
        &[
            k("province", n_pack),
            k("band", N_BANDS),
            k("sex", N_SEX),
            k("edu", N_EDU),
        ],
    )?;
    let persons = u64s(&t, "persons")?;
    let mut inside = vec![false; n_pack];
    let mut cohorts = Vec::with_capacity(economy.len() * PACK_CELLS);
    for &i in economy {
        let i = i as usize;
        if i >= n_pack || inside[i] {
            return Err(err(format!(
                "an economy province on pack province {i}, not one of {n_pack} or taken twice"
            )));
        }
        inside[i] = true;
        let cells = &persons[i * PACK_CELLS..(i + 1) * PACK_CELLS];
        if let Some(&n) = cells.iter().find(|&&n| i64::try_from(n).is_err()) {
            return Err(err(format!(
                "econ_cohorts: {n} persons in a cell of pack province {i}, beyond what a \
                 snapshot holds ({})",
                i64::MAX
            )));
        }
        cohorts.extend_from_slice(cells);
    }
    let outside = (0..n_pack)
        .filter(|&i| !inside[i])
        .flat_map(|i| &persons[i * PACK_CELLS..(i + 1) * PACK_CELLS])
        .try_fold(0u64, |s, &n| s.checked_add(n))
        .ok_or_else(|| err("econ_cohorts: persons beyond u64"))?;

    let t = table(MORTALITY_STANDARD)?;
    let age = || Key {
        name: "age",
        len: N_BANDS,
        first: 0,
        step: 5,
    };
    // ADR 0897: one standard per country. A table keyed by sex and age alone (ADR 0718's World
    // standard) is what the committed CI pack holds until the owner-side build cuts it with
    // RFC 0547's builder; every country then reads it (marked shortcut, #1673).
    let per_country = t.column_by_name("country").is_some();
    let standards = if per_country {
        check_keys(
            &t,
            "econ_mortality_standard",
            &[k("country", nc), k("sex", N_SEX), age()],
        )?;
        nc
    } else {
        check_keys(&t, "econ_mortality_standard", &[k("sex", N_SEX), age()])?;
        1
    };
    let l = bounded(&t, "econ_mortality_standard", "l", f64::MIN_POSITIVE, 1.0)?;
    let tables: Vec<[[f64; N_BANDS]; N_SEX]> = (0..standards)
        .map(|c| std::array::from_fn(|s| std::array::from_fn(|b| l[(c * N_SEX + s) * N_BANDS + b])))
        .collect();
    for (c, table) in tables.iter().enumerate() {
        for (s, row) in table.iter().enumerate() {
            if row[0] != 1.0 || row.windows(2).any(|w| w[1] > w[0]) {
                return Err(err(format!(
                    "econ_mortality_standard: country {c}, sex {s}'s l does not start at 1 and \
                     fall"
                )));
            }
        }
    }
    let std_l = if per_country {
        tables
    } else {
        vec![tables[0]; nc]
    };

    let t = table(MORTALITY)?;
    check_keys(&t, "econ_mortality", &[k("country", nc)])?;
    let finite = |name: &str| bounded(&t, "econ_mortality", name, f64::MIN, f64::MAX);
    let beta = finite("beta")?;
    let national = finite("alpha")?;
    let alpha: Vec<Vec<f64>> = (0..N_EDU)
        .map(|e| finite(&format!("alpha_edu{e}")))
        .collect::<Result<_, _>>()?;
    let e100 = [
        bounded(
            &t,
            "econ_mortality",
            "e100_male",
            f64::MIN_POSITIVE,
            f64::MAX,
        )?,
        bounded(
            &t,
            "econ_mortality",
            "e100_female",
            f64::MIN_POSITIVE,
            f64::MAX,
        )?,
    ];
    let mortality = (0..nc)
        .map(|c| CountryMortality {
            beta: beta[c],
            national: national[c],
            alpha: std::array::from_fn(|e| alpha[e][c]),
            e100: std::array::from_fn(|s| e100[s][c]),
        })
        .collect();
    let life = life_tables(&t, nc)?;

    let t = table(FERTILITY)?;
    check_keys(&t, "econ_fertility", &[k("country", nc), k("edu", N_EDU)])?;
    // At most a birth a woman a month in every band (#1743): 12 births a year over 5 years.
    let tfr = bounded(&t, "econ_fertility", "tfr", 0.0, 60.0)?;
    // The age-at-birth schedule spans the childbearing bands; a mean outside them has no
    // finite schedule.
    let mu = bounded(
        &t,
        "econ_fertility",
        "mu",
        age_of(FERT_BANDS.start) as f64,
        age_of(FERT_BANDS.end) as f64,
    )?;
    let by_edu = |v: &[f64]| -> Vec<[f64; N_EDU]> {
        (0..nc)
            .map(|c| std::array::from_fn(|e| v[c * N_EDU + e]))
            .collect()
    };

    let t = table(PROGRESSION)?;
    check_keys(
        &t,
        "econ_progression",
        &[
            k("country", nc),
            k("sex", N_SEX),
            Key {
                name: "band",
                len: PROGRESSION_ROWS,
                first: band_of(ENTRY_BAND) as u32,
                step: 1,
            },
        ],
    )?;
    let rate: Vec<Vec<f64>> = (1..N_EDU)
        .map(|j| bounded(&t, "econ_progression", &format!("rate_{j}"), 0.0, 1.0))
        .collect::<Result<_, _>>()?;
    let progression = (0..nc)
        .map(|c| {
            std::array::from_fn(|s| {
                std::array::from_fn(|b| {
                    std::array::from_fn(|j| rate[j][(c * N_SEX + s) * PROGRESSION_ROWS + b])
                })
            })
        })
        .collect();

    let headship = if dir.join(HEADSHIP).exists() {
        let t = read_table(&dir.join(HEADSHIP))?;
        check_keys(
            &t,
            "econ_headship",
            &[k("country", nc), k("band", N_BANDS), k("sex", N_SEX)],
        )?;
        let h = bounded(&t, "econ_headship", "h", 0.0, 1.0)?;
        Some(
            (0..nc)
                .map(|c| {
                    std::array::from_fn(|b| {
                        std::array::from_fn(|s| h[(c * N_BANDS + b) * N_SEX + s])
                    })
                })
                .collect(),
        )
    } else {
        None
    };

    Ok(Some(PackTables {
        cohorts,
        outside,
        std_l,
        mortality,
        life,
        tfr: by_edu(&tfr),
        mu: by_edu(&mu),
        progression,
        headship,
        fertility_trend: crate::fertility_trend::read(dir, nc)?,
    }))
}

/// `econ_mortality`'s life-table columns (RFC 0556, ADRs 0917 to 0919): by sex the rate
/// factor `m_over_h_{sex}_{a}` of each kernel age group (non-negative), the exit rate
/// `exit_{sex}_{a}` of each group below the open one (in [0, 12], a monthly share, #1743) and
/// `big_l0_{sex}` (`L_0`, in (0, 1]), and the country's `births` (non-negative); `None` for a table built before them,
/// which has none of these columns. A table with some of them and not others is refused.
fn life_tables(t: &RecordBatch, nc: usize) -> Result<Option<LifeTables>, PackError> {
    let mut names = Vec::new();
    for sex in SEXES {
        names.extend((0..N_AGE).map(|a| format!("m_over_h_{sex}_{a}")));
        names.extend((0..OPEN).map(|a| format!("exit_{sex}_{a}")));
        names.push(format!("big_l0_{sex}"));
    }
    names.push("births".to_owned());
    let present = names
        .iter()
        .filter(|n| t.column_by_name(n).is_some())
        .count();
    if present == 0 {
        return Ok(None);
    }
    if let Some(missing) = names.iter().find(|n| t.column_by_name(n).is_none()) {
        return Err(err(format!(
            "econ_mortality: {present} of its {} life-table columns, no {missing} (RFC 0556)",
            names.len()
        )));
    }
    let col = |name: &str, lo: f64, hi: f64| bounded(t, "econ_mortality", name, lo, hi);
    let mut factor = vec![[[0.0; N_AGE]; N_SEX]; nc];
    let mut exit = vec![[[0.0; OPEN]; N_SEX]; nc];
    let mut start = vec![
        InfantStart {
            births: 0.0,
            big_l0: [0.0; N_SEX],
        };
        nc
    ];
    for (s, sex) in SEXES.iter().enumerate() {
        let factors = (0..N_AGE)
            .map(|a| col(&format!("m_over_h_{sex}_{a}"), 0.0, f64::MAX))
            .collect::<Result<Vec<_>, _>>()?;
        let exits = (0..OPEN)
            .map(|a| col(&format!("exit_{sex}_{a}"), 0.0, 12.0))
            .collect::<Result<Vec<_>, _>>()?;
        for c in 0..nc {
            factor[c][s] = std::array::from_fn(|a| factors[a][c]);
            exit[c][s] = std::array::from_fn(|a| exits[a][c]);
        }
        for (c, v) in col(&format!("big_l0_{sex}"), f64::MIN_POSITIVE, 1.0)?
            .into_iter()
            .enumerate()
        {
            start[c].big_l0[s] = v;
        }
    }
    for (c, v) in col("births", 0.0, f64::MAX)?.into_iter().enumerate() {
        start[c].births = v;
    }
    Ok(Some(LifeTables {
        factor,
        exit,
        start,
    }))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use arrow_array::{ArrayRef, Float64Array, RecordBatch, UInt8Array, UInt32Array, UInt64Array};

    use super::*;

    fn write(dir: &Path, name: &str, columns: Vec<(&str, ArrayRef)>) {
        let t = RecordBatch::try_from_iter(columns).unwrap();
        let file = std::fs::File::create(dir.join(name)).unwrap();
        let mut w = arrow_ipc::writer::FileWriter::try_new(file, &t.schema()).unwrap();
        w.write(&t).unwrap();
        w.finish().unwrap();
    }

    fn u8c(v: impl IntoIterator<Item = usize>) -> ArrayRef {
        Arc::new(UInt8Array::from_iter_values(v.into_iter().map(|x| x as u8)))
    }

    fn u32c(v: impl IntoIterator<Item = usize>) -> ArrayRef {
        Arc::new(UInt32Array::from_iter_values(
            v.into_iter().map(|x| x as u32),
        ))
    }

    fn f64c(v: impl IntoIterator<Item = f64>) -> ArrayRef {
        Arc::new(Float64Array::from_iter_values(v))
    }

    /// The cohort table of two pack provinces, `persons(province, cell)` in each cell.
    fn cohorts(dir: &Path, persons: impl Fn(usize, usize) -> u64) {
        let cells = || (0..2 * PACK_CELLS).map(|r| (r / PACK_CELLS, r % PACK_CELLS));
        write(
            dir,
            COHORTS,
            vec![
                ("province", u32c(cells().map(|(p, _)| p))),
                ("band", u8c(cells().map(|(_, c)| c / (N_SEX * N_EDU)))),
                ("sex", u8c(cells().map(|(_, c)| c / N_EDU % N_SEX))),
                ("edu", u8c(cells().map(|(_, c)| c % N_EDU))),
                (
                    "persons",
                    Arc::new(UInt64Array::from_iter_values(
                        cells().map(|(p, c)| persons(p, c)),
                    )),
                ),
            ],
        );
    }

    /// `econ_mortality` of `tables_for` with RFC 0556's life-table columns: country c's rate
    /// factor of sex s and group a is `1 + 0.01 a + 0.1 s + c`, its exit rate `0.2 + 0.001 a +
    /// c`, its `L_0` by sex 0.98 and 0.985, its births `100 (c + 1)`; `leave_out` names a
    /// column not written.
    fn life(dir: &Path, nc: usize, leave_out: Option<&str>) {
        let t = read_table(&dir.join(MORTALITY)).unwrap();
        let mut cols: Vec<(String, ArrayRef)> = t
            .schema()
            .fields()
            .iter()
            .zip(t.columns())
            .map(|(f, c)| (f.name().clone(), c.clone()))
            .collect();
        let per = |g: &dyn Fn(f64) -> f64| f64c((0..nc).map(|c| g(c as f64)));
        for (s, sex) in SEXES.iter().enumerate() {
            for a in 0..N_AGE {
                cols.push((
                    format!("m_over_h_{sex}_{a}"),
                    per(&|c| 1.0 + 0.01 * a as f64 + 0.1 * s as f64 + c),
                ));
            }
            for a in 0..OPEN {
                cols.push((
                    format!("exit_{sex}_{a}"),
                    per(&|c| 0.2 + 0.001 * a as f64 + c),
                ));
            }
            cols.push((format!("big_l0_{sex}"), per(&|_| 0.98 + 0.005 * s as f64)));
        }
        cols.push(("births".to_owned(), per(&|c| 100.0 * (c + 1.0))));
        cols.retain(|(n, _)| Some(n.as_str()) != leave_out);
        write(
            dir,
            MORTALITY,
            cols.iter().map(|(n, c)| (n.as_str(), c.clone())).collect(),
        );
    }

    /// Two pack provinces and one country, every table but headship, with `rate` as every
    /// progression rate.
    fn tables(dir: &Path, rate: f64) {
        tables_for(dir, rate, 1);
    }

    /// Two pack provinces and `nc` countries, every table but headship, with `rate` as every
    /// progression rate; country c's standard falls by `(1 + c) / 25` an edge.
    fn tables_for(dir: &Path, rate: f64, nc: usize) {
        cohorts(dir, |p, c| (1000 * p + c) as u64);
        let edges = || {
            (0..nc * N_SEX * N_BANDS)
                .map(|r| (r / (N_SEX * N_BANDS), r / N_BANDS % N_SEX, r % N_BANDS))
        };
        write(
            dir,
            MORTALITY_STANDARD,
            vec![
                ("country", u32c(edges().map(|(c, ..)| c))),
                ("sex", u8c(edges().map(|(_, s, _)| s))),
                ("age", u8c(edges().map(|(.., a)| 5 * a))),
                (
                    "l",
                    f64c(
                        edges().map(|(c, _, a)| 1.0 - (1 + c) as f64 * a as f64 / 25.0 / nc as f64),
                    ),
                ),
                ("e", f64c(edges().map(|_| 10.0))),
            ],
        );
        let per = |x: f64| f64c((0..nc).map(|c| x + c as f64));
        write(
            dir,
            MORTALITY,
            vec![
                ("country", u32c(0..nc)),
                ("beta", per(1.1)),
                ("alpha", per(0.1)),
                ("alpha_edu0", per(0.3)),
                ("alpha_edu1", per(0.2)),
                ("alpha_edu2", per(0.1)),
                ("alpha_edu3", per(0.0)),
                ("e100_male", per(2.0)),
                ("e100_female", per(2.5)),
                ("rate_gap", per(0.01)),
            ],
        );
        life(dir, nc, None);
        let cells = || (0..nc * N_EDU).map(|r| (r / N_EDU, r % N_EDU));
        write(
            dir,
            FERTILITY,
            vec![
                ("country", u32c(cells().map(|(c, _)| c))),
                ("edu", u8c(cells().map(|(_, e)| e))),
                ("tfr", f64c(cells().map(|(_, e)| 3.0 - e as f64 / 2.0))),
                ("mu", f64c(cells().map(|(_, e)| 27.0 + e as f64))),
            ],
        );
        let rows = || {
            (0..nc * N_SEX * PROGRESSION_ROWS).map(|r| {
                (
                    r / (N_SEX * PROGRESSION_ROWS),
                    r / PROGRESSION_ROWS % N_SEX,
                    r % PROGRESSION_ROWS,
                )
            })
        };
        let mut prog = vec![
            ("country", u32c(rows().map(|(c, ..)| c))),
            ("sex", u8c(rows().map(|(_, s, _)| s))),
            ("band", u8c(rows().map(|(.., b)| band_of(ENTRY_BAND) + b))),
        ];
        for name in ["rate_1", "rate_2", "rate_3"] {
            prog.push((name, f64c(rows().map(|_| rate))));
        }
        write(dir, PROGRESSION, prog);
    }

    /// The tables are read at their keys for the economy's provinces, the rest counted as
    /// outside; headship is optional; a missing table, rows out of order, a key with no values,
    /// a mean age at childbearing outside the childbearing bands, a cell count a snapshot
    /// cannot hold and a rate above 1 are refused.
    #[test]
    fn the_tables_are_read_for_the_economy_and_checked() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        assert_eq!(read(d, 2, &[1], 1).unwrap(), None);
        tables(d, 0.25);
        let t = read(d, 2, &[1], 1).unwrap().unwrap();
        assert_eq!(
            t.cohorts,
            (0..PACK_CELLS).map(|c| 1000 + c as u64).collect::<Vec<_>>()
        );
        assert_eq!(t.outside, (0..PACK_CELLS as u64).sum::<u64>());
        assert_eq!(t.std_l[0][1][5], 0.8);
        assert_eq!((t.mortality[0].beta, t.mortality[0].national), (1.1, 0.1));
        assert_eq!(t.mortality[0].alpha, [0.3, 0.2, 0.1, 0.0]);
        assert_eq!(t.mortality[0].e100, [2.0, 2.5]);
        assert_eq!((t.tfr[0][1], t.mu[0][3]), (2.5, 30.0));
        assert_eq!(t.progression[0][1][4], [0.25; N_EDU - 1]);
        assert_eq!(t.headship, None);

        let cells = || (0..N_BANDS * N_SEX).map(|r| (r / N_SEX, r % N_SEX));
        write(
            d,
            HEADSHIP,
            vec![
                ("country", u32c(cells().map(|_| 0))),
                ("band", u8c(cells().map(|(a, _)| a))),
                ("sex", u8c(cells().map(|(_, s)| s))),
                (
                    "h",
                    f64c(cells().map(|(a, s)| (a * N_SEX + s) as f64 / 100.0)),
                ),
            ],
        );
        let h = read(d, 2, &[1], 1).unwrap().unwrap().headship.unwrap();
        assert_eq!(h[0][20][1], 0.41);

        write(
            d,
            FERTILITY,
            vec![
                ("country", u32c([0; N_EDU])),
                ("edu", u8c([0, 2, 1, 3])),
                ("tfr", f64c([2.0; N_EDU])),
                ("mu", f64c([28.0; N_EDU])),
            ],
        );
        assert!(read(d, 2, &[1], 1).unwrap_err().0.contains("key order"));
        write(
            d,
            FERTILITY,
            vec![
                ("country", u32c([0; N_EDU])),
                ("edu", u8c(0..N_EDU)),
                ("tfr", f64c([2.0; N_EDU])),
                ("mu", f64c([28.0, 28.0, 1e200, 28.0])),
            ],
        );
        assert!(read(d, 2, &[1], 1).unwrap_err().0.contains("row 2 has mu"));
        tables(d, 0.25);
        cohorts(d, |p, c| if p == 1 && c == 3 { 1 << 63 } else { 1 });
        assert!(read(d, 2, &[1], 1).unwrap_err().0.contains("snapshot"));
        assert_eq!(
            read(d, 2, &[0], 1).unwrap().unwrap().outside,
            (1 << 63) + PACK_CELLS as u64 - 1
        );
        assert!(read(d, 0, &[], 1).unwrap_err().0.contains("no province"));
        tables(d, 1.5);
        assert!(read(d, 2, &[1], 1).unwrap_err().0.contains("rate_1"));
        std::fs::remove_file(d.join(MORTALITY)).unwrap();
        assert!(read(d, 2, &[1], 1).unwrap_err().0.contains(MORTALITY));
    }

    /// ADR 0897: each country reads its own standard. A standard keyed by sex and age alone,
    /// what the committed CI pack holds until it is cut with RFC 0547's builder (marked
    /// shortcut, #1673), is every country's; a standard out of key order, or whose l does not
    /// start at 1 and fall, is refused naming the country.
    #[test]
    fn the_mortality_standard_is_read_per_country() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        tables_for(d, 0.25, 2);
        let t = read(d, 2, &[1], 2).unwrap().unwrap();
        assert_eq!(t.std_l.len(), 2);
        assert_eq!((t.std_l[0][1][5], t.std_l[1][1][5]), (0.9, 0.8));
        assert_eq!(t.std_l[1][0][0], 1.0);
        assert_eq!(t.mortality[1].e100, [3.0, 3.5]);

        let edges = || (0..N_SEX * N_BANDS).map(|r| (r / N_BANDS, r % N_BANDS));
        let legacy = |d: &Path, rise: bool| {
            write(
                d,
                MORTALITY_STANDARD,
                vec![
                    ("sex", u8c(edges().map(|(s, _)| s))),
                    ("age", u8c(edges().map(|(_, a)| 5 * a))),
                    (
                        "l",
                        f64c(edges().map(|(s, a)| {
                            if rise && s == 1 && a == 7 {
                                0.99
                            } else {
                                1.0 - a as f64 / 30.0
                            }
                        })),
                    ),
                    ("e", f64c(edges().map(|_| 10.0))),
                ],
            );
        };
        legacy(d, false);
        let t = read(d, 2, &[1], 2).unwrap().unwrap();
        assert_eq!(t.std_l, vec![t.std_l[0]; 2]);
        assert!((t.std_l[1][0][3] - 0.9).abs() < 1e-15);
        legacy(d, true);
        let e = read(d, 2, &[1], 2).unwrap_err().0;
        assert!(e.contains("country 0, sex 1"), "{e}");

        tables_for(d, 0.25, 2);
        let rows = read_table(&d.join(MORTALITY_STANDARD)).unwrap();
        let mut country = u32s(&rows, "country").unwrap();
        country.swap(0, N_SEX * N_BANDS);
        let mut cols: Vec<(&str, ArrayRef)> =
            vec![("country", u32c(country.iter().map(|&c| c as usize)))];
        for name in ["sex", "age"] {
            cols.push((
                name,
                u8c(u8s(&rows, name).unwrap().iter().map(|&x| x as usize)),
            ));
        }
        for name in ["l", "e"] {
            cols.push((name, f64c(f64s(&rows, name).unwrap())));
        }
        write(d, MORTALITY_STANDARD, cols);
        assert!(read(d, 2, &[1], 2).unwrap_err().0.contains("key order"));
        assert!(read(d, 2, &[1], 3).unwrap_err().0.contains("rows"));
    }

    /// RFC 0556: `econ_mortality`'s life-table columns are read per country, sex and group; a
    /// table without any of them (built before them) reads as `None`, one missing a column is
    /// refused naming it, and an exit rate below zero or an `L_0` above 1 is refused.
    #[test]
    fn the_life_table_columns_are_read_or_absent() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        tables_for(d, 0.25, 2);
        let life = read(d, 2, &[1], 2).unwrap().unwrap().life.unwrap();
        assert_eq!(life.factor[1][1][OPEN], 1.0 + 0.21 + 0.1 + 1.0);
        assert_eq!(life.exit[0][0][3], 0.203);
        assert_eq!(life.start[1].births, 200.0);
        assert_eq!(life.start[0].big_l0, [0.98, 0.985]);

        tables_for(d, 0.25, 2);
        let t = read_table(&d.join(MORTALITY)).unwrap();
        let kept: Vec<(String, ArrayRef)> = t
            .schema()
            .fields()
            .iter()
            .zip(t.columns())
            .filter(|(f, _)| {
                !f.name().contains('_')
                    || f.name().starts_with("alpha")
                    || f.name().starts_with("e100")
                    || f.name() == "rate_gap"
            })
            .map(|(f, c)| (f.name().clone(), c.clone()))
            .filter(|(n, _)| n != "births")
            .collect();
        write(
            d,
            MORTALITY,
            kept.iter().map(|(n, c)| (n.as_str(), c.clone())).collect(),
        );
        assert_eq!(read(d, 2, &[1], 2).unwrap().unwrap().life, None);

        tables_for(d, 0.25, 2);
        let rows = read_table(&d.join(MORTALITY)).unwrap();
        write(
            d,
            MORTALITY,
            rows.schema()
                .fields()
                .iter()
                .zip(rows.columns())
                .filter(|(f, _)| f.name() != "exit_female_20")
                .map(|(f, c)| (f.name().as_str(), c.clone()))
                .collect(),
        );
        let e = read(d, 2, &[1], 2).unwrap_err().0;
        assert!(e.contains("no exit_female_20"), "{e}");

        for (name, bad) in [("exit_male_4", -0.1), ("big_l0_female", 1.5)] {
            tables_for(d, 0.25, 2);
            let rows = read_table(&d.join(MORTALITY)).unwrap();
            write(
                d,
                MORTALITY,
                rows.schema()
                    .fields()
                    .iter()
                    .zip(rows.columns())
                    .map(|(f, c)| {
                        let c = if f.name() == name {
                            f64c([bad; 2])
                        } else {
                            c.clone()
                        };
                        (f.name().as_str(), c)
                    })
                    .collect(),
            );
            let e = read(d, 2, &[1], 2).unwrap_err().0;
            assert!(e.contains(name), "{e}");
        }
    }
}
