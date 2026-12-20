//! OECD ICIO 2025 (small version) country input-output structure by good, and the income series
//! (WDI, ADB Key Indicators, Maddison Project) the imputation of other economies uses.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use csv::StringRecord;

use super::wdi::read_wdi;
use super::xlsx::{self, Cell};
use super::{ByYear, Csv, WINDOW, cell, err, float, int, nearest_year, open_csv, with_member};
use crate::econ::goods::{Industry, icio_industry};
use crate::numeric::pairwise_sum;

/// Number of goods.
pub const N_GOODS: usize = 10;
/// Quantiles of the positive ICIO industry cost shares over all economies at which an input
/// is rated critical (P193) and important (P194) (ADR 0576): the 85.2nd and 73.9th, so that
/// 14.8% of the rated pairs are critical and 11.3% important, as in the IHS Markit survey
/// (Pichler et al. 2022, 477 critical, 365 important of 3,230 rated pairs).
pub const CRITICAL_QUANTILE: f64 = 0.852;
pub const IMPORTANT_QUANTILE: f64 = 0.739;
/// Electricity, gas, steam and air conditioning (ISIC D35), critical wherever it is used
/// (ADR 0576): the survey's most often critical input.
pub const ALWAYS_CRITICAL: &str = "D";

/// Final demand columns that enter the shares.
pub const FINAL_DEMAND: [&str; 5] = ["HFCE", "NPISH", "GGFC", "GFCF", "INVNT"];
/// Final demanders (ADR 0099): households (HFCE), government (GGFC and NPISH) and investment
/// (GFCF), in that order.
pub const N_DEMANDERS: usize = 3;
/// Each good's final demand bought by households alone.
pub const HOUSEHOLDS_ONLY: [[f64; N_DEMANDERS]; N_GOODS] = [[1.0, 0.0, 0.0]; N_GOODS];

/// The demander of an ICIO final demand column other than INVNT.
fn demander(tail: &str) -> Option<usize> {
    match tail {
        "HFCE" => Some(0),
        "GGFC" | "NPISH" => Some(1),
        "GFCF" => Some(2),
        _ => None,
    }
}

/// Each good's split of final demand over the demanders (sums to 1): their purchases, a
/// negative one taken as 0, so that inventory change (INVNT) is shared in proportion to them;
/// a good that only inventory change buys goes to investment, one with no final demand to
/// households.
fn final_demand_split(
    parts: &[[f64; N_GOODS]; N_DEMANDERS],
    total: &[f64; N_GOODS],
) -> [[f64; N_DEMANDERS]; N_GOODS] {
    std::array::from_fn(|g| {
        let bought: [f64; N_DEMANDERS] = std::array::from_fn(|d| parts[d][g].max(0.0));
        let sum: f64 = bought.iter().sum();
        if sum > 0.0 {
            bought.map(|b| b / sum)
        } else if total[g] > 0.0 {
            [0.0, 0.0, 1.0]
        } else {
            [1.0, 0.0, 0.0]
        }
    })
}
const SPECIAL_ROWS: [&str; 3] = ["TLS", "VA", "OUT"];
/// ADB Key Indicators file of GDP per capita (Cook Islands).
pub const ADB_INCOME: &str = "adb_kidb_NY_GDP_PCAP_CD_COO.csv";
/// Maddison Project Database (North Korea).
pub const MADDISON: &str = "mpd2023_web.xlsx";
/// ADB economy codes that differ from ISO 3166-1 alpha-3.
pub const ADB_ISO: [(&str, &str); 1] = [("COO", "COK")];
/// GDP per person is taken from the year nearest the pack's origin year within these years.
pub const INCOME_YEARS: (i64, i64) = (1995, 2010);

/// Good of an ICIO industry (`goods::icio_industry`), refusing the combined coal, oil and gas
/// industry B05_06 of editions before 2025.
pub fn icio_good(industry: &str) -> Result<usize, String> {
    match icio_industry(industry) {
        Some(Industry::Good(g)) => Ok(g),
        Some(Industry::Split) => Err(format!(
            "{industry} combines coal with oil and gas; use the 2025 edition"
        )),
        None => Err(format!("unknown ICIO industry {industry}")),
    }
}

/// One economy's 2000 structure by good, read from ICIO.
#[derive(Debug, Clone, PartialEq)]
pub struct CountryIo {
    /// Million USD.
    pub output: [f64; N_GOODS],
    /// Million USD: output less intermediate inputs, so it includes taxes less subsidies on products.
    pub va: [f64; N_GOODS],
    /// `io[k][g]` is units of k per unit of g, all source economies.
    pub io: [[f64; N_GOODS]; N_GOODS],
    pub final_demand_shares: [f64; N_GOODS],
    /// `final_demand_split[g][d]` is demander d's part of good g's final demand (ADR 0099).
    pub final_demand_split: [[f64; N_DEMANDERS]; N_GOODS],
    /// Coal (B05) in the value added of good 2.
    pub coal_share: f64,
    /// Million USD: inputs by good of crude oil and gas extraction (B06, B09), good 1 without
    /// refining (ADR 0270); zero outside ICIO.
    pub extraction: [f64; N_GOODS],
    /// Million USD: output of crude oil and gas extraction.
    pub extraction_output: f64,
    /// `phi[k][g]`, the binding weight of input k in good g (ADR 0577): the mean critical-input
    /// rating (1, 1/2, 0; ADR 0576) of the industry pairs it holds, weighted by their positive
    /// flows; 1 where it holds none.
    pub phi: [[f64; N_GOODS]; N_GOODS],
    /// Million USD: [`CountryIo::extraction`]'s positive flows by input good, and those flows
    /// times their rating, from which the world oil and gas column takes its weights.
    pub extraction_flow: [f64; N_GOODS],
    pub extraction_rated: [f64; N_GOODS],
}

/// The cost shares at the critical and important quantiles (P193, P194) of the positive shares
/// `a` (ADR 0576): the share at rank floor(q n) of the ascending order, so that 1 - q of them lie
/// at or above it, up to ties.
pub fn critical_thresholds(a: &mut [f64]) -> (f64, f64) {
    a.sort_by(f64::total_cmp);
    let at = |q: f64| a[((q * a.len() as f64) as usize).min(a.len() - 1)];
    (at(CRITICAL_QUANTILE), at(IMPORTANT_QUANTILE))
}

/// The rating (1 critical, 1/2 important, 0 not; ADR 0576) of an input of `seller` industry at
/// cost share `a`, under thresholds `(s_c, s_m)`.
pub fn rating(seller: &str, a: f64, (s_c, s_m): (f64, f64)) -> f64 {
    if seller == ALWAYS_CRITICAL || a >= s_c {
        1.0
    } else if a >= s_m {
        0.5
    } else {
        0.0
    }
}

/// One year of ICIO: row labels, column names and the numeric columns (without the last, OUT).
struct Table {
    labels: Vec<String>,
    names: Vec<String>,
    columns: Vec<Vec<f64>>,
}

fn read_table(mut csv: Csv<impl Read>, origin: &Path) -> Result<Table, String> {
    let width = csv.header.len();
    if width < 2 {
        return Err(err(origin, "no numeric columns"));
    }
    let names = csv.header[1..width - 1].to_vec();
    let origin_text = origin.display().to_string();
    let (mut labels, mut columns) = (Vec::new(), vec![Vec::new(); names.len()]);
    let mut row = StringRecord::new();
    while csv.next(&mut row)? {
        labels.push(cell(&row, 0).to_owned());
        for (j, column) in columns.iter_mut().enumerate() {
            let v = cell(&row, j + 1);
            if v == "NA" {
                return Err(format!("{} has NA cells", names[j]));
            }
            column.push(float(v, &origin_text)?);
        }
    }
    Ok(Table {
        labels,
        names,
        columns,
    })
}

fn open_table(path: &Path, year: i64) -> Result<Table, String> {
    if path.extension().is_some_and(|e| e == "zip") {
        let suffix = format!("{year}_SML.csv");
        with_member(
            path,
            |n| n.ends_with(&suffix),
            // A yearly matrix has about 4,100 rows by 4,600 columns. Leave room for
            // their numeric text while bounding the actual output of the ZIP decoder.
            |member| read_table(Csv::new_bounded(member, path, 512 * 1024 * 1024)?, path),
        )
    } else {
        let file = File::open(path).map_err(|e| err(path, e))?;
        read_table(Csv::new(BufReader::new(file), path)?, path)
    }
}

fn split_once(name: &str) -> (&str, Option<&str>) {
    match name.split_once('_') {
        Some((a, b)) => (a, Some(b)),
        None => (name, None),
    }
}

/// `np.bincount(good, weights, N_GOODS)`.
fn bincount(good: &[usize], weights: impl Iterator<Item = f64>) -> [f64; N_GOODS] {
    let mut out = [0.0; N_GOODS];
    for (&g, w) in good.iter().zip(weights) {
        out[g] += w;
    }
    out
}

/// Economy code to `CountryIo`, from an ICIO CSV (rows: industries, TLS, VA, OUT) or a package
/// zip of yearly CSVs. A ZIP member is subject to CSV record limits and a 512 MiB expanded limit.
///
/// Output is the OUT row; input coefficients divide the intermediate use of a good by the output
/// of the buying good, summing the sellers of every source economy. Final demand shares sum the
/// `FINAL_DEMAND` columns over all sellers. A negative share is an error. The coal share is
/// B05's part of good 2's value added.
pub fn aggregate(path: &Path, year: i64) -> Result<BTreeMap<String, CountryIo>, String> {
    let table = open_table(path, year)?;
    let mut rows = Vec::new();
    let mut row_good = Vec::new();
    // seller industries in first-seen order, and each row's
    let (mut industries, mut row_industry): (Vec<&str>, Vec<usize>) = (Vec::new(), Vec::new());
    for (i, label) in table.labels.iter().enumerate() {
        if !SPECIAL_ROWS.contains(&label.as_str()) {
            let industry = split_once(label)
                .1
                .ok_or_else(|| format!("row label {label} has no industry"))?;
            row_good.push(icio_good(industry)?);
            rows.push(i);
            let at = industries.iter().position(|&s| s == industry);
            row_industry.push(at.unwrap_or_else(|| {
                industries.push(industry);
                industries.len() - 1
            }));
        }
    }
    let industry_good: Vec<usize> = industries
        .iter()
        .map(|s| icio_good(s))
        .collect::<Result<_, _>>()?;
    // each buyer column's economy, good, extraction flag, output and inputs by seller industry,
    // all source economies summed, which the ratings need after every column is read
    let mut buyers: Vec<(&str, usize, bool, f64, Vec<f64>)> = Vec::new();
    let out_row = table
        .labels
        .iter()
        .position(|l| l == "OUT")
        .ok_or_else(|| err(path, "no OUT row"))?;

    type Matrix = [[f64; N_GOODS]; N_GOODS];
    let mut inputs: BTreeMap<&str, Matrix> = BTreeMap::new();
    let mut output: BTreeMap<&str, [f64; N_GOODS]> = BTreeMap::new();
    let mut fin: BTreeMap<&str, [f64; N_GOODS]> = BTreeMap::new();
    let mut by_demander: BTreeMap<&str, [[f64; N_GOODS]; N_DEMANDERS]> = BTreeMap::new();
    let mut coal: BTreeMap<&str, f64> = BTreeMap::new();
    let mut mining: BTreeMap<&str, f64> = BTreeMap::new();
    let mut extraction: BTreeMap<&str, ([f64; N_GOODS], f64)> = BTreeMap::new();
    let mut picked = vec![0.0; rows.len()];
    for (name, x) in table.names.iter().zip(&table.columns) {
        let (code, tail) = split_once(name);
        let tail = tail.ok_or_else(|| format!("column {name} has no industry"))?;
        for (p, &i) in picked.iter_mut().zip(&rows) {
            *p = x[i];
        }
        if FINAL_DEMAND.contains(&tail) {
            let add = bincount(&row_good, picked.iter().copied());
            let f = fin.entry(code).or_insert([0.0; N_GOODS]);
            for (a, b) in f.iter_mut().zip(add) {
                *a += b;
            }
            if let Some(d) = demander(tail) {
                let parts = by_demander
                    .entry(code)
                    .or_insert([[0.0; N_GOODS]; N_DEMANDERS]);
                for (a, b) in parts[d].iter_mut().zip(add) {
                    *a += b;
                }
            }
        } else if tail != "DPABR" {
            let g = icio_good(tail)?;
            let add = bincount(&row_good, picked.iter().copied());
            let m = inputs.entry(code).or_insert([[0.0; N_GOODS]; N_GOODS]);
            for (k, b) in add.into_iter().enumerate() {
                m[k][g] += b;
            }
            output.entry(code).or_insert([0.0; N_GOODS])[g] += x[out_row];
            let mut by_industry = vec![0.0; industries.len()];
            for (&s, &v) in row_industry.iter().zip(&picked) {
                by_industry[s] += v;
            }
            buyers.push((
                code,
                g,
                matches!(tail, "B06" | "B09"),
                x[out_row],
                by_industry,
            ));
            if matches!(tail, "B06" | "B09") {
                let e = extraction.entry(code).or_insert(([0.0; N_GOODS], 0.0));
                for (a, b) in e.0.iter_mut().zip(add) {
                    *a += b;
                }
                e.1 += x[out_row];
            }
            if g == 2 {
                let va = x[out_row] - pairwise_sum(&picked);
                *mining.entry(code).or_insert(0.0) += va;
                *coal.entry(code).or_insert(0.0) += if tail == "B05" { va } else { 0.0 };
            }
        }
    }

    let mut shares: Vec<f64> = buyers
        .iter()
        .filter(|b| b.3 > 0.0)
        .flat_map(|(_, _, _, x, z)| z.iter().map(move |z| z / x))
        .filter(|a| *a > 0.0)
        .collect();
    if shares.is_empty() {
        return Err(err(path, "no positive input flows to rate"));
    }
    let thresholds = critical_thresholds(&mut shares);
    // positive flows and rated flows by input and buying good, and of extraction by input
    type Flows = ([[f64; N_GOODS]; N_GOODS], [[f64; N_GOODS]; N_GOODS]);
    let mut rated: BTreeMap<&str, Flows> = BTreeMap::new();
    let mut extraction_rated: BTreeMap<&str, ([f64; N_GOODS], [f64; N_GOODS])> = BTreeMap::new();
    for (code, g, extracts, x, z) in &buyers {
        let r = rated
            .entry(code)
            .or_insert(([[0.0; N_GOODS]; N_GOODS], [[0.0; N_GOODS]; N_GOODS]));
        for (s, &z) in z.iter().enumerate().filter(|(_, z)| **z > 0.0) {
            let k = industry_good[s];
            let w = rating(
                industries[s],
                if *x > 0.0 { z / x } else { 0.0 },
                thresholds,
            );
            r.0[k][*g] += z;
            r.1[k][*g] += w * z;
            if *extracts {
                let e = extraction_rated
                    .entry(code)
                    .or_insert(([0.0; N_GOODS], [0.0; N_GOODS]));
                e.0[k] += z;
                e.1[k] += w * z;
            }
        }
    }

    let mut result = BTreeMap::new();
    for (code, x) in output {
        let f = fin
            .get(code)
            .ok_or_else(|| format!("{code} has no final demand"))?;
        let total = pairwise_sum(f);
        let shares = f.map(|v| v / total);
        if shares.iter().any(|s| *s < 0.0) {
            return Err(format!(
                "negative final demand share for {code}: {shares:?}"
            ));
        }
        let m = &inputs[code];
        let mut io = [[0.0; N_GOODS]; N_GOODS];
        let mut used = [0.0; N_GOODS];
        for k in 0..N_GOODS {
            for g in 0..N_GOODS {
                io[k][g] = if x[g] > 0.0 { m[k][g] / x[g] } else { 0.0 };
                used[g] += m[k][g];
            }
        }
        let mining = mining.get(code).copied().unwrap_or(0.0);
        let coal_share = if mining > 0.0 {
            (coal.get(code).copied().unwrap_or(0.0) / mining).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let va = std::array::from_fn(|g| x[g] - used[g]);
        let (extraction, extraction_output) = extraction
            .get(code)
            .copied()
            .unwrap_or(([0.0; N_GOODS], 0.0));
        let (flow, weighted) = &rated[code];
        let phi = std::array::from_fn(|k| {
            std::array::from_fn(|g| {
                if flow[k][g] > 0.0 {
                    weighted[k][g] / flow[k][g]
                } else {
                    1.0
                }
            })
        });
        let (extraction_flow, extraction_rated) = extraction_rated
            .get(code)
            .copied()
            .unwrap_or(([0.0; N_GOODS], [0.0; N_GOODS]));
        result.insert(
            code.to_owned(),
            CountryIo {
                output: x,
                va,
                io,
                final_demand_shares: shares,
                final_demand_split: final_demand_split(
                    &by_demander
                        .get(code)
                        .copied()
                        .unwrap_or([[0.0; N_GOODS]; N_DEMANDERS]),
                    f,
                ),
                coal_share,
                extraction,
                extraction_output,
                phi,
                extraction_flow,
                extraction_rated,
            },
        );
    }
    Ok(result)
}

/// Economy code to sales of its industries to every other economy by good (million USD):
/// intermediate use and final demand of the foreign columns.
pub fn exports(path: &Path, year: i64) -> Result<BTreeMap<String, [f64; N_GOODS]>, String> {
    let table = open_table(path, year)?;
    let (mut rows, mut seller, mut good) = (Vec::new(), Vec::new(), Vec::new());
    for (i, label) in table.labels.iter().enumerate() {
        if !SPECIAL_ROWS.contains(&label.as_str()) {
            let (code, industry) = split_once(label);
            rows.push(i);
            seller.push(code);
            good.push(icio_good(
                industry.ok_or_else(|| format!("row label {label} has no industry"))?,
            )?);
        }
    }
    let mut abroad = vec![0.0; rows.len()];
    for (name, x) in table.names.iter().zip(&table.columns) {
        let buyer = split_once(name).0;
        for ((a, &i), s) in abroad.iter_mut().zip(&rows).zip(&seller) {
            *a += if *s != buyer { x[i] } else { 0.0 };
        }
    }
    let mut out: BTreeMap<String, [f64; N_GOODS]> = BTreeMap::new();
    for ((s, g), a) in seller.iter().zip(&good).zip(&abroad) {
        out.entry((*s).to_owned()).or_insert([0.0; N_GOODS])[*g] += a;
    }
    Ok(out)
}

/// Seller economy to buyer economy to sales by good (million USD): intermediate use and final
/// demand of the buyer's columns, as [`exports`] counts them, home sales included. Report-only
/// (the 2000 against 2014 exposure comparison of #560); no pack table reads it.
pub fn bilateral(
    path: &Path,
    year: i64,
) -> Result<BTreeMap<String, BTreeMap<String, [f64; N_GOODS]>>, String> {
    let table = open_table(path, year)?;
    let (mut rows, mut seller, mut good) = (Vec::new(), Vec::new(), Vec::new());
    for (i, label) in table.labels.iter().enumerate() {
        if !SPECIAL_ROWS.contains(&label.as_str()) {
            let (code, industry) = split_once(label);
            rows.push(i);
            seller.push(code);
            good.push(icio_good(
                industry.ok_or_else(|| format!("row label {label} has no industry"))?,
            )?);
        }
    }
    let mut sums: BTreeMap<&str, BTreeMap<&str, [f64; N_GOODS]>> = BTreeMap::new();
    for (name, x) in table.names.iter().zip(&table.columns) {
        let buyer = split_once(name).0;
        for ((&i, s), &g) in rows.iter().zip(&seller).zip(&good) {
            sums.entry(s)
                .or_default()
                .entry(buyer)
                .or_insert([0.0; N_GOODS])[g] += x[i];
        }
    }
    Ok(sums
        .into_iter()
        .map(|(s, m)| {
            let m = m.into_iter().map(|(b, v)| (b.to_owned(), v)).collect();
            (s.to_owned(), m)
        })
        .collect())
}

/// One economy's use of each good (million USD): intermediate use by its industries plus the
/// `FINAL_DEMAND` columns, from home and from every source economy.
#[derive(Debug, Clone, PartialEq)]
pub struct HomeUse {
    pub home: [f64; N_GOODS],
    pub total: [f64; N_GOODS],
}

impl HomeUse {
    /// Domestic-origin use over total use of good `g`; NaN without use.
    pub fn share(&self, g: usize) -> f64 {
        if self.total[g] > 0.0 {
            self.home[g] / self.total[g]
        } else {
            f64::NAN
        }
    }
}

/// Buyer economy to origin economy to the buyer's use of each good from that origin (million
/// USD), as [`home_use`] counts use; an origin the buyer uses nothing from still has a row.
pub type OriginUse = BTreeMap<String, BTreeMap<String, [f64; N_GOODS]>>;

/// Economy code to its use of each good by origin (ADR 0092's home shares): the buyer is the
/// economy of the column, the origin that of the row; DPABR (purchases abroad by residents) is
/// left out, as in [`aggregate`].
pub fn home_use(path: &Path, year: i64) -> Result<BTreeMap<String, HomeUse>, String> {
    Ok(use_by_origin(path, year)?.0)
}

/// [`home_use`] and, read in the same pass, each economy's use by origin economy (RFC 0490 D2,
/// ADR 0737). A buyer's use from itself is its `HomeUse::home`, added in the same order.
pub fn use_by_origin(
    path: &Path,
    year: i64,
) -> Result<(BTreeMap<String, HomeUse>, OriginUse), String> {
    let table = open_table(path, year)?;
    let (mut rows, mut seller, mut good) = (Vec::new(), Vec::new(), Vec::new());
    for (i, label) in table.labels.iter().enumerate() {
        if !SPECIAL_ROWS.contains(&label.as_str()) {
            let (code, industry) = split_once(label);
            rows.push(i);
            seller.push(code);
            good.push(icio_good(
                industry.ok_or_else(|| format!("row label {label} has no industry"))?,
            )?);
        }
    }
    // the origins in code order, and each row's origin among them
    let mut index: BTreeMap<&str, usize> = seller.iter().map(|s| (*s, 0)).collect();
    for (k, o) in index.values_mut().enumerate() {
        *o = k;
    }
    let origins: Vec<&str> = index.keys().copied().collect();
    let origin: Vec<usize> = seller.iter().map(|s| index[s]).collect();
    let mut out: BTreeMap<String, HomeUse> = BTreeMap::new();
    let mut by_origin: BTreeMap<String, Vec<[f64; N_GOODS]>> = BTreeMap::new();
    for (name, x) in table.names.iter().zip(&table.columns) {
        let (buyer, tail) = split_once(name);
        let tail = tail.ok_or_else(|| format!("column {name} has no industry"))?;
        if tail == "DPABR" {
            continue;
        }
        if !FINAL_DEMAND.contains(&tail) {
            icio_good(tail)?;
        }
        let u = out.entry(buyer.to_owned()).or_insert(HomeUse {
            home: [0.0; N_GOODS],
            total: [0.0; N_GOODS],
        });
        let from = by_origin
            .entry(buyer.to_owned())
            .or_insert_with(|| vec![[0.0; N_GOODS]; origins.len()]);
        for (((&i, s), &g), &o) in rows.iter().zip(&seller).zip(&good).zip(&origin) {
            u.total[g] += x[i];
            if *s == buyer {
                u.home[g] += x[i];
            }
            from[o][g] += x[i];
        }
    }
    let by_origin = by_origin
        .into_iter()
        .map(|(buyer, from)| {
            let from = origins.iter().map(|o| (*o).to_owned()).zip(from).collect();
            (buyer, from)
        })
        .collect();
    Ok((out, by_origin))
}

/// Value of the year nearest `year` within `INCOME_YEARS` (the earlier year on a tie).
pub fn nearest_income(series: &ByYear, year: i64) -> Option<f64> {
    series
        .iter()
        .filter(|(y, _)| (INCOME_YEARS.0..=INCOME_YEARS.1).contains(*y))
        .min_by_key(|(y, _)| ((**y - year).abs(), **y))
        .map(|(_, v)| *v)
}

/// ADB Key Indicators (SDMX CSV) GDP per capita in current USD: value by year for each ISO code.
pub fn read_adb_income(path: &Path) -> Result<BTreeMap<String, ByYear>, String> {
    let mut csv = open_csv(path)?;
    let (indicator, economy, period, value) = (
        csv.col("INDICATOR")?,
        csv.col("ECONOMY_CODE")?,
        csv.col("TIME_PERIOD")?,
        csv.col("OBS_VALUE")?,
    );
    let origin = path.display().to_string();
    let mut out: BTreeMap<String, ByYear> = BTreeMap::new();
    let mut row = StringRecord::new();
    while csv.next(&mut row)? {
        let v = cell(&row, value);
        if cell(&row, indicator) == "NY_GDP_PCAP_CD" && !v.trim().is_empty() {
            let e = cell(&row, economy);
            let iso = ADB_ISO.iter().find(|(a, _)| *a == e).map_or(e, |(_, i)| i);
            let v = float(v, &origin)?;
            out.entry(iso.to_owned())
                .or_default()
                .insert(int(cell(&row, period), &origin)?, v);
        }
    }
    Ok(out)
}

/// Maddison Project Database GDP per capita (2011 international dollars): value by year for each ISO code.
pub fn read_maddison(path: &Path) -> Result<BTreeMap<String, ByYear>, String> {
    let origin = path.display().to_string();
    let mut out: BTreeMap<String, ByYear> = BTreeMap::new();
    for r in xlsx::sheet(path, "Full data")? {
        if let Some(Cell::Number(gdppc)) = r.get("gdppc") {
            let code = r.get("countrycode").map_or("None".into(), Cell::to_text);
            let year = match r.get("year") {
                Some(Cell::Number(y)) => y.trunc() as i64,
                Some(Cell::Text(y)) => int(y, &origin)?,
                None => return Err(format!("{origin}: row without year")),
            };
            out.entry(code).or_default().insert(year, *gdppc);
        }
    }
    Ok(out)
}

/// GDP per person (current USD) of the year nearest `year` within `INCOME_YEARS`, for each
/// economy that has one.
pub fn income_by_year(
    gdp: &BTreeMap<String, ByYear>,
    population: &BTreeMap<String, ByYear>,
    year: i64,
) -> BTreeMap<String, f64> {
    let empty = ByYear::new();
    gdp.iter()
        .filter_map(|(code, g)| {
            let pop = population.get(code).unwrap_or(&empty);
            let per_person: ByYear = g
                .iter()
                .filter_map(|(y, v)| Some((*y, v / pop.get(y)?)))
                .collect();
            Some((code.clone(), nearest_income(&per_person, year)?))
        })
        .collect()
}

/// WDI series by ISO code, year nearest the origin: GDP in current USD, sector value added as
/// fractions of GDP.
#[derive(Debug, Default)]
pub struct Wdi {
    pub gdp: BTreeMap<String, f64>,
    /// GDP per person in current USD, nearest year in `INCOME_YEARS`.
    pub income: BTreeMap<String, f64>,
    /// wdi, or adb where WDI has no value.
    pub income_source: BTreeMap<String, String>,
    /// Maddison Project GDP per person, same years.
    pub maddison: BTreeMap<String, f64>,
    pub agriculture: BTreeMap<String, f64>,
    pub industry: BTreeMap<String, f64>,
    pub manufacturing: BTreeMap<String, f64>,
    pub services: BTreeMap<String, f64>,
    /// Oil and natural gas rents, shares of GDP.
    pub oil_rents: BTreeMap<String, f64>,
    pub gas_rents: BTreeMap<String, f64>,
}

/// The WDI series the imputation needs at the origin `year`, with ADB and Maddison Project income
/// where WDI has none.
pub fn load_wdi(cache: &crate::cache::Cache, year: i64) -> Result<Wdi, String> {
    let wdi = |indicator: &str| read_wdi(&cache.open(format!("wdi_{indicator}.zip"))?);
    let series = |indicator: &str, scale: f64| -> Result<BTreeMap<String, f64>, String> {
        Ok(wdi(indicator)?
            .iter()
            .filter_map(|(k, v)| Some((k.clone(), nearest_year(v, year, WINDOW)? / scale)))
            .collect())
    };
    let mut income = income_by_year(&wdi("NY.GDP.MKTP.CD")?, &wdi("SP.POP.TOTL")?, year);
    let mut source: BTreeMap<String, String> =
        income.keys().map(|k| (k.clone(), "wdi".into())).collect();
    for (code, v) in read_adb_income(&cache.open(ADB_INCOME)?)? {
        if !income.contains_key(&code)
            && let Some(found) = nearest_income(&v, year)
        {
            income.insert(code.clone(), found);
            source.insert(code, "adb".into());
        }
    }
    let maddison = read_maddison(&cache.open(MADDISON)?)?
        .iter()
        .filter_map(|(k, v)| Some((k.clone(), nearest_income(v, year)?)))
        .collect();
    Ok(Wdi {
        gdp: series("NY.GDP.MKTP.CD", 1.0)?,
        income,
        income_source: source,
        maddison,
        agriculture: series("NV.AGR.TOTL.ZS", 100.0)?,
        industry: series("NV.IND.TOTL.ZS", 100.0)?,
        manufacturing: series("NV.IND.MANF.ZS", 100.0)?,
        services: series("NV.SRV.TOTL.ZS", 100.0)?,
        oil_rents: series("NY.GDP.PETR.RT.ZS", 100.0)?,
        gas_rents: series("NY.GDP.NGAS.RT.ZS", 100.0)?,
    })
}
