//! The 2000 cohort counts by province, band, sex and education (RFC 0483 D2, ADR 0717, with
//! RFC 0484's 21 bands and donor fallback): the Wittgenstein reconstruction's structure by sex,
//! band and education, scaled to WPP 2000 by country, sex and band, then split over provinces,
//! each step by largest remainder.

use std::collections::BTreeMap;
use std::sync::Arc;

use arrow_array::{ArrayRef, UInt8Array, UInt32Array, UInt64Array};

use crate::read::people::{COHORT_EDU, CohortCells, N_EDU};
use crate::read::wpp::{BANDS, BySexBand};

pub const TABLE: &str = "econ_cohorts.arrow";
/// Bands below 15, which carry no education split.
const CHILD_BANDS: usize = 3;
/// The econ pops level (below secondary, secondary, tertiary) of each cohort education.
const POPS_LEVEL: [usize; COHORT_EDU] = [0, 0, 1, 2];

/// Persons by sex, band and education.
pub type Counts = [[[u64; COHORT_EDU]; BANDS]; 2];

/// Largest remainder: `total` split in proportion to `weights` (finite, non-negative, a positive
/// sum unless `total` is zero), the larger remainder first and the earlier index on a tie.
pub fn apportion(total: u64, weights: &[f64]) -> Result<Vec<u64>, String> {
    let sum: f64 = weights.iter().sum();
    let bad = || format!("apportion {total} over weights {weights:?}");
    if !sum.is_finite() || weights.iter().any(|w| w.is_nan() || *w < 0.0) {
        return Err(bad());
    }
    if total == 0 {
        return Ok(vec![0; weights.len()]);
    }
    if sum <= 0.0 {
        return Err(bad());
    }
    let exact: Vec<f64> = weights.iter().map(|w| total as f64 * w / sum).collect();
    let mut out: Vec<u64> = exact.iter().map(|x| libm::floor(*x) as u64).collect();
    let mut order: Vec<usize> = (0..weights.len()).collect();
    order.sort_by(|&i, &j| {
        (exact[j] - libm::floor(exact[j]))
            .total_cmp(&(exact[i] - libm::floor(exact[i])))
            .then(i.cmp(&j))
    });
    let given: u64 = out.iter().sum();
    let left = total
        .checked_sub(given)
        .ok_or_else(|| format!("apportion {total}: floors sum to {given}"))?
        as usize;
    for &i in order.iter().cycle().take(left) {
        out[i] += 1;
    }
    Ok(out)
}

/// One country's counts and the reconstruction country whose structure it took, if not its own.
#[derive(Debug, Clone, PartialEq)]
pub struct Country {
    pub counts: Counts,
    pub donor: Option<String>,
}

/// A band's education weights; a band the structure leaves empty takes the band below's.
fn band_weights(structure: &CohortCells, s: usize, a: usize) -> [f64; COHORT_EDU] {
    (0..=a)
        .rev()
        .map(|b| structure[s][b])
        .find(|w| w.iter().sum::<f64>() > 0.0)
        .unwrap_or([1.0, 0.0, 0.0, 0.0])
}

/// Counts of the pack country made of `parts`: WPP's persons by sex and band (rounded) split
/// over education by the reconstruction's structure, the parts' own summed or, with none of
/// them in it, `donor`'s.
pub fn country(
    parts: &[String],
    wic: &BTreeMap<String, CohortCells>,
    wpp: &BTreeMap<String, BySexBand>,
    donor: impl FnOnce() -> Result<String, String>,
) -> Result<Country, String> {
    let found: Vec<&BySexBand> = parts.iter().filter_map(|p| wpp.get(p)).collect();
    if found.is_empty() {
        return Err(format!("no WPP 2000 population for {parts:?}"));
    }
    let mut structure: CohortCells = [[[0.0; COHORT_EDU]; BANDS]; 2];
    let own: Vec<&CohortCells> = parts.iter().filter_map(|p| wic.get(p)).collect();
    let donor = if own.is_empty() {
        let d = donor()?;
        structure = *wic
            .get(&d)
            .ok_or_else(|| format!("donor {d} is not in the reconstruction"))?;
        Some(d)
    } else {
        for c in own {
            for (s, bands) in c.iter().enumerate() {
                for (a, levels) in bands.iter().enumerate() {
                    for (e, v) in levels.iter().enumerate() {
                        structure[s][a][e] += v;
                    }
                }
            }
        }
        None
    };
    let mut counts: Counts = [[[0; COHORT_EDU]; BANDS]; 2];
    for s in 0..2 {
        for a in 0..BANDS {
            let total = libm::round(found.iter().map(|w| w[s][a]).sum::<f64>()) as u64;
            let split = if a < CHILD_BANDS {
                vec![total, 0, 0, 0]
            } else {
                apportion(total, &band_weights(&structure, s, a))?
            };
            counts[s][a].copy_from_slice(&split);
        }
    }
    Ok(Country { counts, donor })
}

/// Per province (pack order) its counts: each country cell split over the country's provinces,
/// bands below 15 by persons, adult levels by persons at the matching econ pops level (persons
/// where the country has none at that level).
pub fn provinces(
    country: &[String],
    pops: &[[f64; N_EDU]],
    by_country: &BTreeMap<String, Country>,
) -> Result<Vec<Counts>, String> {
    let mut out = vec![[[[0u64; COHORT_EDU]; BANDS]; 2]; country.len()];
    let mut members: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, c) in country.iter().enumerate() {
        members.entry(c).or_default().push(i);
    }
    for (code, idx) in members {
        let c = by_country
            .get(code)
            .ok_or_else(|| format!("no cohorts for {code}"))?;
        let persons: Vec<f64> = idx.iter().map(|&i| pops[i].iter().sum()).collect();
        let at_level: [Vec<f64>; N_EDU] =
            std::array::from_fn(|l| idx.iter().map(|&i| pops[i][l]).collect());
        for (s, bands) in c.counts.iter().enumerate() {
            for (a, levels) in bands.iter().enumerate() {
                for (e, &n) in levels.iter().enumerate() {
                    let level = &at_level[POPS_LEVEL[e]];
                    let w = if a < CHILD_BANDS || level.iter().sum::<f64>() <= 0.0 {
                        &persons
                    } else {
                        level
                    };
                    let split = apportion(n, w).map_err(|err| format!("{code}: {err}"))?;
                    for (&i, n) in idx.iter().zip(split) {
                        out[i][s][a][e] = n;
                    }
                }
            }
        }
    }
    Ok(out)
}

/// `econ_cohorts.arrow`: province, band, sex, education, persons; province-major, then band,
/// sex and education, the cell order of the pop module.
pub fn columns(counts: &[Counts]) -> Result<Vec<(String, ArrayRef)>, String> {
    let cells = || {
        (0..counts.len()).flat_map(|p| {
            (0..BANDS).flat_map(move |a| {
                (0..2).flat_map(move |s| (0..COHORT_EDU).map(move |e| (p, a, s, e)))
            })
        })
    };
    let province = |p: usize| u32::try_from(p).map_err(|_| "too many provinces for uint32");
    Ok(vec![
        (
            "province".into(),
            Arc::new(
                cells()
                    .map(|(p, ..)| province(p))
                    .collect::<Result<UInt32Array, _>>()?,
            ),
        ),
        (
            "band".into(),
            Arc::new(UInt8Array::from_iter_values(
                cells().map(|(_, a, ..)| a as u8),
            )),
        ),
        (
            "sex".into(),
            Arc::new(UInt8Array::from_iter_values(
                cells().map(|(_, _, s, _)| s as u8),
            )),
        ),
        (
            "edu".into(),
            Arc::new(UInt8Array::from_iter_values(cells().map(|(.., e)| e as u8))),
        ),
        (
            "persons".into(),
            Arc::new(UInt64Array::from_iter_values(
                cells().map(|(p, a, s, e)| counts[p][s][a][e]),
            )),
        ),
    ])
}

/// One line: persons, and the countries that took a donor's structure.
pub fn report(by_country: &BTreeMap<String, Country>) -> String {
    let total: u64 = by_country
        .values()
        .flat_map(|c| c.counts.iter().flatten().flatten())
        .sum();
    let donors: Vec<String> = by_country
        .iter()
        .filter_map(|(k, c)| c.donor.as_ref().map(|d| format!("{k} from {d}")))
        .collect();
    format!(
        "cohorts: {total} persons in {} countries; {} by donor structure: {}",
        by_country.len(),
        donors.len(),
        donors.join(", ")
    )
}
