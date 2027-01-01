//! `pack subset`: the small uncalibrated pack of RFC 0353 (ADRs 0370, 0374), cut from a full
//! pack by a fixed country list. Kept countries keep their provinces, graph nodes and econ rows;
//! every other country becomes one rest-of-world economy with one pseudo-province and its one
//! port gateway (RFC 0356, ADR 0377), aggregated by the per-column rules of the config. The
//! output is a deterministic function of the input pack and the config.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::path::Path;
use std::sync::Arc;

use arrow_array::cast::AsArray;
use arrow_array::types::{Float64Type, UInt8Type, UInt16Type, UInt32Type, UInt64Type};
use arrow_array::{
    Array, ArrayRef, BooleanArray, Float64Array, StringArray, UInt8Array, UInt16Array, UInt32Array,
    UInt64Array,
};
use arrow_ipc::reader::FileReader;
use arrow_schema::DataType;
use sha2::{Digest, Sha256};

use crate::econ::icio::USE_BY_ORIGIN;
use crate::table::{self, hex};

const NONE: u32 = u32::MAX;

mod mortality;
mod people;

/// Tables copied unchanged.
const COPIED: [&str; 4] = [
    "econ_goods.arrow",
    "sea_zones.arrow",
    "chokepoints.arrow",
    "econ_supply_shocks.arrow",
];

/// Left out of the subset (#1764): the county display layer, built from geoBoundaries files, some of
/// them share-alike (ADR 0374). No other table takes values from them.
const LEFT_OUT: &str = "counties.arrow";

const HOME_SHARES: &str = "econ_home_shares.arrow";

/// How a column of an aggregated group (the dropped countries) is combined.
#[derive(Debug, Clone, PartialEq)]
pub enum Rule {
    /// Part of the row key (a country index or a plain index).
    Key,
    /// Sum, NaN skipped; NaN if every member is NaN.
    Sum,
    /// Mean weighted by the members' GDP, NaN skipped; unweighted if the weights vanish.
    Mean,
    /// True if any member is true.
    Any,
    /// The first member's value.
    First,
    /// A constant (parsed to the column's type) for aggregated groups.
    Const(String),
    /// `econ_home_shares.home_share` only (RFC 0490 D2, ADR 0737): the merged economy as one
    /// country on the ICIO grid, its members' use from origins among its members
    /// (`econ_use_by_origin`) over their total use.
    Consolidated,
    /// Mean weighted by the members' GDP times another column, GDP-weighted where that weight
    /// vanishes (ADR 0893); for the population rates by the column alone (RFC 0663).
    MeanBy(String),
    /// GDP-weighted mean over the members with a flag set, 0 with none (ADR 0893).
    MeanIf(String),
    /// `econ_revenue.unrated_revenue` only (ADR 0904): beside a member with the flag, the whole
    /// `revenue` of each member without it is unrated too. 0 but for the VAT instrument.
    UnratedUnless(String),
}

impl Rule {
    fn parse(s: &str) -> Result<Rule, String> {
        Ok(match s {
            "key" => Rule::Key,
            "sum" => Rule::Sum,
            "mean" => Rule::Mean,
            "any" => Rule::Any,
            "first" => Rule::First,
            "consolidated" => Rule::Consolidated,
            _ if s.starts_with("mean_by:") => Rule::MeanBy(s["mean_by:".len()..].to_owned()),
            _ if s.starts_with("mean_if:") => Rule::MeanIf(s["mean_if:".len()..].to_owned()),
            _ if s.starts_with("unrated_unless:") => {
                Rule::UnratedUnless(s["unrated_unless:".len()..].to_owned())
            }
            _ => Rule::Const(
                s.strip_prefix("const:")
                    .ok_or_else(|| format!("unknown rule '{s}'"))?
                    .to_owned(),
            ),
        })
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub countries: Vec<String>,
    pub row: String,
    pub cap_bytes: u64,
    pub exclude_sources: Vec<String>,
    /// Per table, column name (or `prefix*`) to rule.
    pub rules: BTreeMap<String, BTreeMap<String, Rule>>,
    text: String,
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        let t: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
        let strings = |key: &str| -> Result<Vec<String>, String> {
            t.get(key)
                .and_then(|v| v.as_array())
                .ok_or_else(|| format!("subset config: no {key} list"))?
                .iter()
                .map(|v| {
                    v.as_str()
                        .map(str::to_owned)
                        .ok_or_else(|| format!("subset config: {key} holds a non-string"))
                })
                .collect()
        };
        let mut countries = strings("countries")?;
        countries.sort();
        let row = t
            .get("row")
            .and_then(|v| v.as_str())
            .ok_or("subset config: no row code")?
            .to_owned();
        let cap_mb = t
            .get("cap_mb")
            .and_then(|v| v.as_integer())
            .ok_or("subset config: no cap_mb")?;
        let mut rules = BTreeMap::new();
        for (table, cols) in t
            .get("rules")
            .and_then(|v| v.as_table())
            .ok_or("subset config: no [rules]")?
        {
            let mut m = BTreeMap::new();
            for (col, rule) in cols.as_table().ok_or("subset config: a rules entry")? {
                let r = rule.as_str().ok_or("subset config: a rule is a string")?;
                m.insert(col.clone(), Rule::parse(r)?);
            }
            rules.insert(table.clone(), m);
        }
        Ok(Config {
            countries,
            row,
            cap_bytes: u64::try_from(cap_mb).map_err(|_| "cap_mb")? * 1_000_000,
            exclude_sources: strings("exclude_sources")?,
            rules,
            text: text.to_owned(),
        })
    }

    /// The rule of `column`: the exact name, else the longest `prefix*` or `*suffix` that matches.
    fn rule(&self, table: &str, column: &str) -> Option<&Rule> {
        let m = self.rules.get(table)?;
        m.get(column).or_else(|| {
            m.iter()
                .filter(|(k, _)| match (k.strip_suffix('*'), k.strip_prefix('*')) {
                    (Some(p), _) => column.starts_with(p),
                    (_, Some(s)) => column.ends_with(s),
                    _ => false,
                })
                .max_by_key(|(k, _)| k.len())
                .map(|(_, r)| r)
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Col {
    F(Vec<f64>),
    U8(Vec<u8>),
    /// Years.
    U16(Vec<u16>),
    U32(Vec<u32>),
    U64(Vec<u64>),
    B(Vec<bool>),
    /// Text, where a null (`price_level_basis` of a non-PWT economy) is kept as null.
    S(Vec<Option<String>>),
}

impl Col {
    fn len(&self) -> usize {
        match self {
            Col::F(v) => v.len(),
            Col::U8(v) => v.len(),
            Col::U16(v) => v.len(),
            Col::U32(v) => v.len(),
            Col::U64(v) => v.len(),
            Col::B(v) => v.len(),
            Col::S(v) => v.len(),
        }
    }

    fn take(&self, rows: &[usize]) -> Col {
        fn pick<T: Clone>(v: &[T], rows: &[usize]) -> Vec<T> {
            rows.iter().map(|&r| v[r].clone()).collect()
        }
        match self {
            Col::F(v) => Col::F(pick(v, rows)),
            Col::U8(v) => Col::U8(pick(v, rows)),
            Col::U16(v) => Col::U16(pick(v, rows)),
            Col::U32(v) => Col::U32(pick(v, rows)),
            Col::U64(v) => Col::U64(pick(v, rows)),
            Col::B(v) => Col::B(pick(v, rows)),
            Col::S(v) => Col::S(pick(v, rows)),
        }
    }

    fn insert_from(&mut self, at: usize, o: &Col, row: usize) -> Result<(), String> {
        match (self, o) {
            (Col::F(a), Col::F(b)) => a.insert(at, b[row]),
            (Col::U8(a), Col::U8(b)) => a.insert(at, b[row]),
            (Col::U16(a), Col::U16(b)) => a.insert(at, b[row]),
            (Col::U32(a), Col::U32(b)) => a.insert(at, b[row]),
            (Col::U64(a), Col::U64(b)) => a.insert(at, b[row]),
            (Col::B(a), Col::B(b)) => a.insert(at, b[row]),
            (Col::S(a), Col::S(b)) => a.insert(at, b[row].clone()),
            _ => return Err("column type changed".into()),
        }
        Ok(())
    }

    /// An integer column's value as a key.
    fn key(&self, r: usize) -> Result<u64, String> {
        match self {
            Col::U8(v) => Ok(u64::from(v[r])),
            Col::U32(v) => Ok(u64::from(v[r])),
            Col::U64(v) => Ok(v[r]),
            _ => Err("a key column must be an unsigned integer".into()),
        }
    }

    fn array(&self) -> ArrayRef {
        match self {
            Col::F(v) => Arc::new(Float64Array::from(v.clone())),
            Col::U8(v) => Arc::new(UInt8Array::from(v.clone())),
            Col::U16(v) => Arc::new(UInt16Array::from(v.clone())),
            Col::U32(v) => Arc::new(UInt32Array::from(v.clone())),
            Col::U64(v) => Arc::new(UInt64Array::from(v.clone())),
            Col::B(v) => Arc::new(BooleanArray::from(v.clone())),
            Col::S(v) => Arc::new(StringArray::from(v.clone())),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub names: Vec<String>,
    pub cols: Vec<Col>,
}

impl Table {
    pub fn rows(&self) -> usize {
        self.cols.first().map_or(0, Col::len)
    }

    fn index(&self, name: &str) -> Result<usize, String> {
        self.names
            .iter()
            .position(|n| n == name)
            .ok_or_else(|| format!("no column {name}"))
    }

    fn col(&self, name: &str) -> Result<&Col, String> {
        Ok(&self.cols[self.index(name)?])
    }

    fn u32s(&self, name: &str) -> Result<&Vec<u32>, String> {
        match self.col(name)? {
            Col::U32(v) => Ok(v),
            _ => Err(format!("{name} is not u32")),
        }
    }

    fn f64s(&self, name: &str) -> Result<&Vec<f64>, String> {
        match self.col(name)? {
            Col::F(v) => Ok(v),
            _ => Err(format!("{name} is not f64")),
        }
    }

    fn flags(&self, name: &str) -> Result<&Vec<bool>, String> {
        match self.col(name)? {
            Col::B(v) => Ok(v),
            _ => Err(format!("{name} is not bool")),
        }
    }

    fn strings(&self, name: &str) -> Result<Vec<String>, String> {
        match self.col(name)? {
            Col::S(v) => v
                .iter()
                .map(|s| s.clone().ok_or(format!("{name}: null value")))
                .collect(),
            _ => Err(format!("{name} is not a string")),
        }
    }

    fn take(&self, rows: &[usize]) -> Table {
        Table {
            names: self.names.clone(),
            cols: self.cols.iter().map(|c| c.take(rows)).collect(),
        }
    }

    fn keep(&self, mask: &[bool]) -> Table {
        let rows: Vec<usize> = (0..mask.len()).filter(|&r| mask[r]).collect();
        self.take(&rows)
    }

    /// `other`'s row `row` inserted at `at`; the columns match by name.
    fn insert_row(&mut self, at: usize, other: &Table, row: usize) -> Result<(), String> {
        for (name, col) in self.names.iter().zip(&mut self.cols) {
            let j = other.index(name)?;
            col.insert_from(at, &other.cols[j], row)?;
        }
        Ok(())
    }

    /// `other`'s rows after this table's.
    fn append(&mut self, other: &Table) -> Result<(), String> {
        for r in 0..other.rows() {
            let at = self.rows();
            self.insert_row(at, other, r)?;
        }
        Ok(())
    }

    /// Column `name` with every value through `map`.
    fn remap(&mut self, name: &str, map: &[u32]) -> Result<(), String> {
        let i = self.index(name)?;
        let Col::U32(v) = &mut self.cols[i] else {
            return Err(format!("{name} is not u32"));
        };
        for x in v.iter_mut() {
            if *x != NONE {
                *x = map[*x as usize];
            }
        }
        Ok(())
    }
}

pub fn read(path: &Path) -> Result<Table, String> {
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let reader =
        FileReader::try_new(File::open(path).map_err(|e| fail(&e))?, None).map_err(|e| fail(&e))?;
    let schema = reader.schema();
    let mut t = Table {
        names: schema.fields().iter().map(|f| f.name().clone()).collect(),
        cols: Vec::new(),
    };
    for f in schema.fields() {
        t.cols.push(match f.data_type() {
            DataType::Float64 => Col::F(Vec::new()),
            DataType::UInt8 => Col::U8(Vec::new()),
            DataType::UInt16 => Col::U16(Vec::new()),
            DataType::UInt32 => Col::U32(Vec::new()),
            DataType::UInt64 => Col::U64(Vec::new()),
            DataType::Boolean => Col::B(Vec::new()),
            DataType::Utf8 => Col::S(Vec::new()),
            other => return Err(fail(&format!("column {} is {other}", f.name()))),
        });
    }
    for batch in reader {
        let batch = batch.map_err(|e| fail(&e))?;
        for (col, a) in t.cols.iter_mut().zip(batch.columns()) {
            if a.null_count() > 0 && !matches!(col, Col::S(_)) {
                return Err(fail(&"null value"));
            }
            match col {
                Col::F(v) => v.extend(a.as_primitive::<Float64Type>().values()),
                Col::U8(v) => v.extend(a.as_primitive::<UInt8Type>().values()),
                Col::U16(v) => v.extend(a.as_primitive::<UInt16Type>().values()),
                Col::U32(v) => v.extend(a.as_primitive::<UInt32Type>().values()),
                Col::U64(v) => v.extend(a.as_primitive::<UInt64Type>().values()),
                Col::B(v) => v.extend(a.as_boolean().iter().flatten()),
                Col::S(v) => v.extend(a.as_string::<i32>().iter().map(|s| s.map(str::to_owned))),
            }
        }
    }
    Ok(t)
}

fn write(dir: &Path, name: &str, t: &Table) -> Result<String, String> {
    let batch = table::batch(
        t.names
            .iter()
            .cloned()
            .zip(t.cols.iter().map(Col::array))
            .collect(),
    )?;
    let path = dir.join(name);
    let digest = table::write(&path, &batch, &BTreeMap::new())
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(hex(digest))
}

/// Dropped countries as one: `map` sends every old country index to its new one, `weight` is
/// the GDP of each old country. Rows are grouped by the country keys (mapped) and the other key
/// columns, in column order, so a table's row order is kept.
fn aggregate(
    config: &Config,
    name: &str,
    t: &Table,
    country_keys: &[&str],
    map: &[u32],
    row_index: u32,
    weight: &[f64],
) -> Result<Table, String> {
    let rules: Vec<&Rule> = t
        .names
        .iter()
        .map(|c| {
            if country_keys.contains(&c.as_str()) {
                Ok(&Rule::Key)
            } else {
                config
                    .rule(name, c)
                    .ok_or_else(|| format!("{name}: no rule for column {c}"))
            }
        })
        .collect::<Result<_, _>>()?;
    let key_cols: Vec<usize> = (0..t.cols.len())
        .filter(|&i| *rules[i] == Rule::Key)
        .collect();
    let country_cols: Vec<usize> = country_keys
        .iter()
        .map(|c| t.index(c))
        .collect::<Result<_, _>>()?;
    let mut groups: BTreeMap<Vec<u64>, Vec<usize>> = BTreeMap::new();
    for r in 0..t.rows() {
        let key = key_cols
            .iter()
            .map(|&i| {
                let k = t.cols[i].key(r)?;
                Ok(if country_cols.contains(&i) {
                    u64::from(map[k as usize])
                } else {
                    k
                })
            })
            .collect::<Result<Vec<u64>, String>>()?;
        groups.entry(key).or_default().push(r);
    }
    let mut out = Table {
        names: t.names.clone(),
        cols: t.cols.iter().map(|c| c.take(&[])).collect(),
    };
    for (key, members) in &groups {
        let aggregated = country_cols.iter().any(|&i| {
            key[key_cols.iter().position(|&k| k == i).unwrap_or(0)] == u64::from(row_index)
        });
        let w: Vec<f64> = members
            .iter()
            .map(|&r| {
                country_cols
                    .iter()
                    .map(|&i| match &t.cols[i] {
                        Col::U32(v) => weight[v[r] as usize],
                        _ => 1.0,
                    })
                    .product()
            })
            .collect();
        for (i, col) in t.cols.iter().enumerate() {
            let first = members[0];
            let rule = rules[i];
            if *rule == Rule::Key {
                let k = key[key_cols.iter().position(|&k| k == i).expect("key column")];
                push_key(&mut out.cols[i], k);
                continue;
            }
            let single = !aggregated;
            match (&mut out.cols[i], col) {
                (Col::F(o), Col::F(v)) => o.push(if single {
                    v[first]
                } else {
                    match rule {
                        Rule::Sum => sum(members.iter().map(|&r| v[r])),
                        Rule::Mean => mean(members.iter().map(|&r| v[r]), &w),
                        Rule::MeanBy(by) => {
                            let by = t.f64s(by)?;
                            let own = |(&r, w): (&usize, &f64)| w * by[r];
                            let owned: Vec<f64> = members.iter().zip(&w).map(own).collect();
                            let whole = owned.iter().sum::<f64>() > 0.0;
                            mean(
                                members.iter().map(|&r| v[r]),
                                if whole { &owned } else { &w },
                            )
                        }
                        Rule::MeanIf(flag) => {
                            let flag = t.flags(flag)?;
                            let of = |r: usize| if flag[r] { v[r] } else { f64::NAN };
                            let m = mean(members.iter().map(|&r| of(r)), &w);
                            if m.is_nan() { 0.0 } else { m }
                        }
                        Rule::UnratedUnless(flag) => {
                            let (flag, revenue) = (t.flags(flag)?, t.f64s("revenue")?);
                            let rated = members.iter().any(|&r| flag[r]);
                            let of = |r: usize| if rated && !flag[r] { revenue[r] } else { v[r] };
                            if t.col("instrument")?.key(first)? == crate::econ::fiscal::VAT as u64 {
                                mean(members.iter().map(|&r| of(r)), &w)
                            } else {
                                0.0
                            }
                        }
                        Rule::First => v[first],
                        Rule::Const(c) => c
                            .parse()
                            .map_err(|_| format!("{name}.{}: const", t.names[i]))?,
                        _ => return Err(format!("{name}.{}: rule does not fit f64", t.names[i])),
                    }
                }),
                (Col::B(o), Col::B(v)) => o.push(if single {
                    v[first]
                } else {
                    match rule {
                        Rule::Any => members.iter().any(|&r| v[r]),
                        Rule::First => v[first],
                        Rule::Const(c) => c
                            .parse()
                            .map_err(|_| format!("{name}.{}: const", t.names[i]))?,
                        _ => return Err(format!("{name}.{}: rule does not fit bool", t.names[i])),
                    }
                }),
                (Col::S(o), Col::S(v)) => o.push(if single {
                    v[first].clone()
                } else {
                    match rule {
                        Rule::First => v[first].clone(),
                        Rule::Const(c) => Some(c.clone()),
                        _ => return Err(format!("{name}.{}: rule does not fit text", t.names[i])),
                    }
                }),
                (Col::U8(o), Col::U8(v)) => {
                    o.push(first_or_const(rule, single, v[first], |c| c.parse().ok())?)
                }
                (Col::U16(o), Col::U16(v)) => {
                    o.push(first_or_const(rule, single, v[first], |c| c.parse().ok())?)
                }
                (Col::U32(o), Col::U32(v)) => {
                    o.push(first_or_const(rule, single, v[first], |c| c.parse().ok())?)
                }
                (Col::U64(o), Col::U64(v)) => o.push(if !single && *rule == Rule::Sum {
                    members
                        .iter()
                        .try_fold(0u64, |a, &r| a.checked_add(v[r]))
                        .ok_or_else(|| format!("{name}.{}: sum overflows u64", t.names[i]))?
                } else {
                    first_or_const(rule, single, v[first], |c| c.parse().ok())?
                }),
                _ => return Err(format!("{name}: column type changed")),
            }
        }
    }
    Ok(out)
}

fn first_or_const<T>(
    rule: &Rule,
    single: bool,
    first: T,
    parse: impl Fn(&str) -> Option<T>,
) -> Result<T, String> {
    match (single, rule) {
        (true, _) | (_, Rule::First) => Ok(first),
        (_, Rule::Const(c)) => parse(c).ok_or_else(|| format!("const {c}")),
        _ => Err("an integer column takes first or const".into()),
    }
}

fn push_key(col: &mut Col, k: u64) {
    match col {
        Col::U8(v) => v.push(k as u8),
        Col::U32(v) => v.push(k as u32),
        Col::U64(v) => v.push(k),
        _ => unreachable!("key columns are unsigned integers"),
    }
}

fn sum(values: impl Iterator<Item = f64>) -> f64 {
    let v: Vec<f64> = values.filter(|x| !x.is_nan()).collect();
    if v.is_empty() {
        f64::NAN
    } else {
        v.iter().sum()
    }
}

fn mean(values: impl Iterator<Item = f64>, weights: &[f64]) -> f64 {
    let pairs: Vec<(f64, f64)> = values
        .zip(weights.iter().copied())
        .filter(|(x, _)| !x.is_nan())
        .collect();
    let total: f64 = pairs.iter().map(|(_, w)| w).sum();
    if pairs.is_empty() {
        f64::NAN
    } else if total > 0.0 {
        pairs.iter().map(|(x, w)| x * w).sum::<f64>() / total
    } else {
        pairs.iter().map(|(x, _)| x).sum::<f64>() / pairs.len() as f64
    }
}

/// `owner_{k}` columns are indexed by country: kept owners keep a column at their new index,
/// the dropped owners' columns are summed into the rest-of-world owner.
fn merge_owner_columns(t: &mut Table, map: &[u32], new_n: usize) -> Result<(), String> {
    let mut summed: BTreeMap<u32, Vec<f64>> = BTreeMap::new();
    let mut keep = Vec::new();
    for (i, name) in t.names.iter().enumerate() {
        let Some(k) = name.strip_prefix("owner_") else {
            keep.push(i);
            continue;
        };
        let old: usize = k.parse().map_err(|_| format!("column {name}"))?;
        let Col::F(v) = &t.cols[i] else {
            return Err(format!("{name} is not f64"));
        };
        let acc = summed
            .entry(
                *map.get(old)
                    .ok_or_else(|| format!("{name}: no such country"))?,
            )
            .or_insert_with(|| vec![0.0; v.len()]);
        for (a, x) in acc.iter_mut().zip(v) {
            *a += x;
        }
    }
    if summed.is_empty() {
        return Ok(());
    }
    let names: Vec<String> = keep.iter().map(|&i| t.names[i].clone()).collect();
    let cols: Vec<Col> = keep.iter().map(|&i| t.cols[i].clone()).collect();
    *t = Table { names, cols };
    for j in 0..new_n as u32 {
        t.names.push(format!("owner_{j}"));
        t.cols.push(Col::F(
            summed.remove(&j).unwrap_or_else(|| vec![0.0; t.rows()]),
        ));
    }
    Ok(())
}

/// What `subset` wrote: file name to SHA-256, total bytes.
#[derive(Debug)]
pub struct Report {
    pub tables: BTreeMap<String, String>,
    pub bytes: u64,
    pub provinces: usize,
    pub countries: usize,
}

/// Every table a pack may hold: a required one missing from it is the reader's error.
fn table_names() -> impl Iterator<Item = &'static str> {
    crate::table::pack_tables().chain(crate::econ::build::OPTIONAL)
}

/// The tables of `pack`: every required one, and the optional ones it has.
fn tables_of(pack: &Path) -> impl Iterator<Item = &'static str> {
    let has: Vec<_> = crate::econ::build::OPTIONAL
        .into_iter()
        .filter(|n| pack.join(n).exists())
        .collect();
    crate::table::pack_tables().chain(has)
}

/// Every table and column of a pack with its type, one `table.column type` line each, and the
/// columns of the aggregated tables that `config` has no rule for.
pub fn schema(pack: &Path, config: &Config) -> Result<(Vec<String>, Vec<String>), String> {
    let (mut lines, mut missing) = (Vec::new(), Vec::new());
    for name in tables_of(pack) {
        let t = read(&pack.join(name))?;
        for (c, col) in t.names.iter().zip(&t.cols) {
            let ty = match col {
                Col::F(_) => "f64",
                Col::U8(_) => "u8",
                Col::U16(_) => "u16",
                Col::U32(_) => "u32",
                Col::U64(_) => "u64",
                Col::B(_) => "bool",
                Col::S(_) => "utf8",
            };
            lines.push(format!("{name}.{c} {ty} rows={}", t.rows()));
            if config.rules.contains_key(name.trim_end_matches(".arrow"))
                && config.rule(name.trim_end_matches(".arrow"), c).is_none()
            {
                missing.push(format!("{name}.{c}"));
            }
        }
    }
    Ok((lines, missing))
}

impl Table {
    /// This table with the named columns added.
    fn with(mut self, cols: &[(&str, Col)]) -> Table {
        for (n, c) in cols {
            self.names.push((*n).to_owned());
            self.cols.push(c.clone());
        }
        self
    }
}

/// A one-row table of `names` and `cols`.
fn one_row(names: &[&str], cols: Vec<Col>) -> Table {
    Table {
        names: names.iter().map(|n| (*n).to_owned()).collect(),
        cols,
    }
}

/// Great-circle distance in km (spherical earth).
fn haversine_km(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (la, lb) = (a.1.to_radians(), b.1.to_radians());
    let h = libm::pow(libm::sin((lb - la) / 2.0), 2.0)
        + libm::cos(la) * libm::cos(lb) * libm::pow(libm::sin((b.0 - a.0).to_radians() / 2.0), 2.0);
    2.0 * 6371.0 * libm::asin(libm::sqrt(h))
}

/// The weighted centroid on the sphere of `points` (lon, lat in degrees) as (lon, lat).
fn centroid(points: &[(f64, f64)], weight: &[f64]) -> (f64, f64) {
    let (mut x, mut y, mut z) = (0.0, 0.0, 0.0);
    for (&(lon, lat), &w) in points.iter().zip(weight) {
        let (lo, la) = (lon.to_radians(), lat.to_radians());
        x += w * libm::cos(la) * libm::cos(lo);
        y += w * libm::cos(la) * libm::sin(lo);
        z += w * libm::sin(la);
    }
    (
        libm::atan2(y, x).to_degrees(),
        libm::atan2(z, libm::hypot(x, y)).to_degrees(),
    )
}

pub fn subset(pack: &Path, config: &Config, out: &Path) -> Result<Report, String> {
    for entry in std::fs::read_dir(pack).map_err(|e| format!("{}: {e}", pack.display()))? {
        let name = entry.map_err(|e| e.to_string())?.file_name();
        let name = name.to_string_lossy();
        if name.ends_with(".arrow") && !table_names().any(|t| t == name) {
            return Err(format!(
                "{name}: not a table of an uncalibrated pack; subset takes the data state"
            ));
        }
    }
    let t = |name: &str| read(&pack.join(name));
    let mut econ_countries = t("econ_countries.arrow")?;
    let codes = econ_countries.strings("code")?.clone();
    // one index per country: a repeated code would give the owner columns a row per repeat
    let mut seen = BTreeSet::new();
    if let Some(c) = codes.iter().find(|c| !seen.insert(c.as_str())) {
        return Err(format!("country {c} appears twice in econ_countries"));
    }
    let kept: BTreeSet<&str> = config.countries.iter().map(String::as_str).collect();
    if let Some(c) = kept.iter().find(|c| !codes.iter().any(|x| x == **c)) {
        return Err(format!("country {c} is not in econ_countries"));
    }
    if codes.contains(&config.row) {
        return Err(format!("row code {} is a pack country", config.row));
    }
    // kept countries in pack order, then the rest of world
    let mut next = 0u32;
    let map: Vec<u32> = codes
        .iter()
        .map(|c| {
            if kept.contains(c.as_str()) {
                next += 1;
                next - 1
            } else {
                u32::MAX
            }
        })
        .collect();
    let row_index = next;
    let map: Vec<u32> = map
        .iter()
        .map(|&m| if m == u32::MAX { row_index } else { m })
        .collect();
    let new_codes: Vec<&str> = codes
        .iter()
        .zip(&map)
        .filter(|(_, m)| **m != row_index)
        .map(|(c, _)| c.as_str())
        .collect();
    let gdp = match econ_countries.col("gdp")? {
        Col::F(v) => v
            .iter()
            .map(|x| if x.is_nan() { 0.0 } else { *x })
            .collect::<Vec<_>>(),
        _ => return Err("gdp is not f64".into()),
    };

    let provinces = t("provinces.arrow")?;
    let province_kept: Vec<bool> = provinces
        .strings("country")?
        .iter()
        .map(|c| kept.contains(c.as_str()))
        .collect();
    let mut next = 0u32;
    let pmap: Vec<u32> = province_kept
        .iter()
        .map(|&k| {
            if k {
                next += 1;
                next - 1
            } else {
                NONE
            }
        })
        .collect();
    let n_provinces = next as usize;
    // Rest of world is one pseudo-province after the kept ones (RFC 0356, ADR 0377): the dropped
    // provinces' rows combined by the `provinces`, `econ_provinces` and `econ_pops` rules, at
    // their value-added weighted centroid.
    let econ_provinces_all = t("econ_provinces.arrow")?;
    if econ_provinces_all.rows() != province_kept.len() {
        return Err("econ_provinces has a row per province".into());
    }
    let dropped: Vec<usize> = (0..province_kept.len())
        .filter(|&p| !province_kept[p])
        .collect();
    if dropped.is_empty() {
        return Err("every province is kept: nothing for the rest of world".into());
    }
    let row_province = n_provinces as u32;
    let to_row = vec![row_province; province_kept.len()];
    let province_weight: Vec<f64> = (0..province_kept.len())
        .map(|p| {
            (0..10)
                .map(|g| match econ_provinces_all.col(&format!("va_{g}")) {
                    Ok(Col::F(v)) if !v[p].is_nan() => v[p],
                    _ => 0.0,
                })
                .sum()
        })
        .collect();
    let row_of = |name: &str, x: &Table| -> Result<Table, String> {
        let mut d = x.take(&dropped);
        d.names.push("__row".into());
        d.cols
            .push(Col::U32(dropped.iter().map(|&p| p as u32).collect()));
        let mut r = aggregate(
            config,
            name,
            &d,
            &["__row"],
            &to_row,
            row_province,
            &province_weight,
        )?;
        r.names.pop();
        r.cols.pop();
        Ok(r)
    };
    let mut row_province_table = row_of("provinces", &provinces)?;
    let points: Vec<(f64, f64)> = {
        let (Col::F(lon), Col::F(lat)) = (provinces.col("lon")?, provinces.col("lat")?) else {
            return Err("lon and lat are not f64".into());
        };
        dropped.iter().map(|&p| (lon[p], lat[p])).collect()
    };
    let weights: Vec<f64> = dropped.iter().map(|&p| province_weight[p]).collect();
    let weights = if weights.iter().sum::<f64>() > 0.0 {
        weights
    } else {
        vec![1.0; dropped.len()]
    };
    let centre = centroid(&points, &weights);
    for (name, v) in [("lon", centre.0), ("lat", centre.1)] {
        let i = row_province_table.index(name)?;
        row_province_table.cols[i] = Col::F(vec![v]);
    }
    let filter_by_province = |mut x: Table| -> Result<Table, String> {
        let mask: Vec<bool> = x
            .u32s("province")?
            .iter()
            .map(|&p| p != NONE && pmap[p as usize] != NONE)
            .collect();
        x = x.keep(&mask);
        x.remap("province", &pmap)?;
        Ok(x)
    };

    let mut kept_provinces = provinces.keep(&province_kept);
    kept_provinces.append(&row_province_table)?;
    let mut tables: Vec<(&str, Table)> = vec![("provinces.arrow", kept_provinces)];
    let countries = t("countries.arrow")?;
    let mask: Vec<bool> = countries
        .strings("code")?
        .iter()
        .map(|c| kept.contains(c.as_str()))
        .collect();
    let mut kept_countries = countries.keep(&mask);
    kept_countries.append(&one_row(
        &["code", "name", "sovereign", "sovereign_name", "colour"],
        vec![
            Col::S(vec![Some(config.row.clone())]),
            Col::S(vec![Some("Rest of world".into())]),
            Col::S(vec![Some(config.row.clone())]),
            Col::S(vec![Some("Rest of world".into())]),
            Col::U8(vec![0]),
        ],
    ))?;
    tables.push(("countries.arrow", kept_countries));
    tables.push(("cells.arrow", filter_by_province(t("cells.arrow")?)?));

    let nodes = t("nodes.arrow")?;
    let node_kept: Vec<bool> = nodes
        .u32s("province")?
        .iter()
        .map(|&p| p == NONE || pmap[p as usize] != NONE)
        .collect();
    let mut next = 0u32;
    let nmap: Vec<u32> = node_kept
        .iter()
        .map(|&k| {
            if k {
                next += 1;
                next - 1
            } else {
                NONE
            }
        })
        .collect();
    // The pseudo-province's node follows the kept provinces' (province nodes come first), its
    // port after every other node, joined to the sea node nearest its centre.
    let nmap: Vec<u32> = nmap
        .iter()
        .map(|&m| {
            if m != NONE && m >= row_province {
                m + 1
            } else {
                m
            }
        })
        .collect();
    let mut new_nodes = nodes.keep(&node_kept);
    new_nodes.remap("province", &pmap)?;
    let sea = {
        let (Col::U8(kind), Col::F(lon), Col::F(lat)) =
            (nodes.col("kind")?, nodes.col("lon")?, nodes.col("lat")?)
        else {
            return Err("nodes columns changed".into());
        };
        (0..kind.len())
            .filter(|&n| kind[n] == 4)
            .map(|n| (haversine_km(centre, (lon[n], lat[n])), n))
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
            .ok_or("no sea node for the rest of world")?
    };
    let node_row = |kind: u8, label: &str| {
        one_row(
            &["kind", "province", "lon", "lat", "label", "sea_zone"],
            vec![
                Col::U8(vec![kind]),
                Col::U32(vec![row_province]),
                Col::F(vec![centre.0]),
                Col::F(vec![centre.1]),
                Col::S(vec![Some(label.into())]),
                Col::U32(vec![NONE]),
            ],
        )
    };
    new_nodes.insert_row(n_provinces, &node_row(0, "ROW-0"), 0)?;
    let port = new_nodes.rows() as u32;
    new_nodes.append(&node_row(2, "ROW port"))?;
    tables.push(("nodes.arrow", new_nodes));
    let edges = t("edges.arrow")?;
    let mask: Vec<bool> = edges
        .u32s("a")?
        .iter()
        .zip(edges.u32s("b")?)
        .map(|(&a, &b)| nmap[a as usize] != NONE && nmap[b as usize] != NONE)
        .collect();
    let mut new_edges = edges.keep(&mask);
    new_edges.remap("a", &nmap)?;
    new_edges.remap("b", &nmap)?;
    let edge_row = |a: u32, b: u32, mode: u8, km: f64| {
        one_row(
            &["a", "b", "mode", "length_km", "tri_m", "chokepoint"],
            vec![
                Col::U32(vec![a]),
                Col::U32(vec![b]),
                Col::U8(vec![mode]),
                Col::F(vec![km]),
                Col::F(vec![0.0]),
                Col::U8(vec![0]),
            ],
        )
    };
    // port access (5) from the province, sea (2) from the nearest sea node, 1 km at the least
    new_edges.append(&edge_row(row_province, port, 5, 1.0))?;
    new_edges.append(&edge_row(nmap[sea.1], port, 2, sea.0.max(1.0)))?;
    tables.push(("edges.arrow", new_edges));

    for name in COPIED {
        tables.push((name, t(name)?));
    }
    let mut econ_provinces = econ_provinces_all.keep(&province_kept);
    econ_provinces.append(&row_of("econ_provinces", &econ_provinces_all)?)?;
    tables.push(("econ_provinces.arrow", econ_provinces));
    let pops = t("econ_pops.arrow")?;
    let mut kept_pops = filter_by_province(pops.clone())?;
    let dropped_pops: Vec<bool> = pops
        .u32s("province")?
        .iter()
        .map(|&p| p != NONE && !province_kept[p as usize])
        .collect();
    let row_pops = aggregate(
        config,
        "econ_pops",
        &pops.keep(&dropped_pops),
        &["province"],
        &to_row,
        row_province,
        &province_weight,
    )?;
    kept_pops.append(&row_pops)?;
    tables.push(("econ_pops.arrow", kept_pops));
    let cohorts = t(crate::econ::cohorts::TABLE)?;
    let mut kept_cohorts = filter_by_province(cohorts.clone())?;
    let dropped_cohorts: Vec<bool> = cohorts
        .u32s("province")?
        .iter()
        .map(|&p| !province_kept[p as usize])
        .collect();
    kept_cohorts.append(&aggregate(
        config,
        "econ_cohorts",
        &cohorts.keep(&dropped_cohorts),
        &["province"],
        &to_row,
        row_province,
        &province_weight,
    )?)?;
    tables.push((crate::econ::cohorts::TABLE, kept_cohorts));
    // the settlement classes, in a pack that has them (ADR 0995)
    let name = crate::econ::settlement::TABLE;
    if pack.join(name).exists() {
        let classes = t(name)?;
        let mut kept = filter_by_province(classes.clone())?;
        let dropped: Vec<bool> = classes
            .u32s("province")?
            .iter()
            .map(|&p| !province_kept[p as usize])
            .collect();
        kept.append(&aggregate(
            config,
            name.trim_end_matches(".arrow"),
            &classes.keep(&dropped),
            &["province"],
            &to_row,
            row_province,
            &province_weight,
        )?)?;
        tables.push((name, kept));
    }

    let rule_name = |n: &str| n.trim_end_matches(".arrow").to_owned();
    let agg = |n: &str, x: &Table, keys: &[&str]| {
        aggregate(config, &rule_name(n), x, keys, &map, row_index, &gdp)
    };
    merge_owner_columns(&mut econ_countries, &map, row_index as usize + 1)?;
    econ_countries.names.push("__country".into());
    econ_countries
        .cols
        .push(Col::U32((0..codes.len() as u32).collect()));
    let mut c = agg("econ_countries.arrow", &econ_countries, &["__country"])?;
    let last = c.names.len() - 1;
    c.names.truncate(last);
    c.cols.truncate(last);
    let ci = c.index("code")?;
    if let Col::S(v) = &mut c.cols[ci] {
        if v.len() != new_codes.len() + 1 {
            return Err("the rest-of-world row is missing: every country is kept".into());
        }
        v[new_codes.len()] = Some(config.row.clone());
    }
    tables.push(("econ_countries.arrow", c));
    tables.push((
        "econ_io.arrow",
        agg("econ_io.arrow", &t("econ_io.arrow")?, &["country"])?,
    ));
    tables.push((
        "econ_tariffs.arrow",
        agg(
            "econ_tariffs.arrow",
            &t("econ_tariffs.arrow")?,
            &["importer", "exporter"],
        )?,
    ));
    let (home_shares, origin_use) = (t(HOME_SHARES)?, t(USE_BY_ORIGIN)?);
    check_origin_use(&home_shares, &origin_use)?;
    // every merged pair of countries summed: the rest of world's rows with itself as the origin
    // are its members' use from its members
    let origin_use = agg(USE_BY_ORIGIN, &origin_use, &["country", "origin"])?;
    tables.push((
        HOME_SHARES,
        subset_home_shares(config, &home_shares, &origin_use, &map, row_index, &gdp)?,
    ));
    tables.push((USE_BY_ORIGIN, origin_use));
    // ADR 0897: the rest of world's mortality from its members' cohorts and national risks
    let index: BTreeMap<&str, usize> = codes
        .iter()
        .enumerate()
        .map(|(i, c)| (c.as_str(), i))
        .collect();
    let province_country: Vec<Option<usize>> = provinces
        .strings("country")?
        .iter()
        .map(|c| index.get(c.as_str()).copied())
        .collect();
    let (standard, country_mortality) = mortality::subset(
        &t(crate::econ::mortality::TABLE)?,
        &t(crate::econ::mortality::COUNTRY_TABLE)?,
        &cohorts,
        &province_country,
        &map,
        row_index,
    )?;
    tables.push((crate::econ::mortality::TABLE, standard));
    tables.push((crate::econ::mortality::COUNTRY_TABLE, country_mortality));
    // the other population rates by the people they act on, so that every member counts alike (RFC 0663)
    let persons = people::people(&cohorts, &province_country, codes.len())?;
    let alike = vec![1.0; codes.len()];
    type Weigh = fn(&Table, &people::People) -> Result<Table, String>;
    let rates: [(&str, Weigh); 3] = [
        (crate::econ::fertility::TABLE, people::fertility),
        (crate::econ::progression::TABLE, people::progression),
        (crate::econ::headship::TABLE, people::headship),
    ];
    for (name, weigh) in rates {
        let table = t(name)?;
        let weighed = weigh(&table, &persons)?;
        let of = rule_name(name);
        let row = aggregate(config, &of, &weighed, &["country"], &map, row_index, &alike)?;
        let added = weighed.names.len() - table.names.len();
        tables.push((name, people::without(row, added)));
    }

    // the public finances, in a pack that has them (ADR 0983)
    for name in crate::econ::fiscal::TABLES {
        if pack.join(name).exists() {
            tables.push((name, agg(name, &t(name)?, &["country"])?));
        }
    }
    // the fuel taxes, in a pack that has them (ADR 0999)
    let name = crate::econ::fuels::TABLE;
    if pack.join(name).exists() {
        tables.push((name, agg(name, &t(name)?, &["country"])?));
    }
    // the emissions, in a pack that has them (RFC 0680)
    let name = crate::econ::emissions::TABLE;
    if pack.join(name).exists() {
        tables.push((name, agg(name, &t(name)?, &["country"])?));
    }
    // what the catch-up starts from, in a pack that has it (RFC 0691)
    let name = crate::econ::catch_up::TABLE;
    if pack.join(name).exists() {
        tables.push((name, agg(name, &t(name)?, &["country"])?));
    }
    // how births changed before the origin, in a pack that has it (RFC 0722)
    let name = crate::econ::fertility_trend::TABLE;
    if pack.join(name).exists() {
        let weighed = people::fertility_trend(&t(name)?, &persons)?;
        let row = aggregate(
            config,
            &rule_name(name),
            &weighed,
            &["country"],
            &map,
            row_index,
            &alike,
        )?;
        tables.push((name, people::without(row, 1)));
    }
    // migrants, those from one member of the rest of world to another no longer abroad, nor its
    // members' own moves between one pseudo-province (ADRs 0988 and 0991)
    let name = crate::econ::migrants::TABLE;
    if pack.join(name).exists() {
        let x = agg(name, &t(name)?, &["origin", "destination"])?;
        let ends = x.u32s("origin")?.iter().zip(x.u32s("destination")?);
        let kept: Vec<bool> = ends.map(|(o, d)| o != d || *o != row_index).collect();
        tables.push((name, x.keep(&kept)));
    }

    let subset_currencies = currencies(&t(crate::econ::currencies::TABLE)?, config, &new_codes)?;
    tables.push((
        crate::econ::monetary::TABLE,
        monetary(
            &t(crate::econ::monetary::TABLE)?,
            &subset_currencies,
            crate::manifest::year(pack)?,
        )?,
    ));
    tables.push((crate::econ::currencies::TABLE, subset_currencies));

    // the countries the rest of world absorbed and their GDP, the weights of its distances and
    // flows in `epsilon::pack_data` (RFC 0357, ADR 0378)
    let members: Vec<usize> = (0..codes.len()).filter(|&i| map[i] == row_index).collect();
    tables.push((
        "row_members.arrow",
        one_row(&[], vec![]).with(&[
            (
                "code",
                Col::S(members.iter().map(|&i| Some(codes[i].clone())).collect()),
            ),
            ("gdp", Col::F(members.iter().map(|&i| gdp[i]).collect())),
        ]),
    ));

    // gateways of kept countries only; the rest of world's is added below
    let mut g = t("gateways.arrow")?;
    let mask: Vec<bool> = g
        .u32s("country")?
        .iter()
        .zip(g.u32s("node")?)
        .map(|(&c, &n)| map[c as usize] != row_index && nmap[n as usize] != NONE)
        .collect();
    g = g.keep(&mask);
    g.remap("country", &map)?;
    g.remap("node", &nmap)?;
    // the pseudo-province's one gateway, its port (kind 0), carries all its throughput
    g.append(&one_row(
        &["node", "country", "kind", "mass"],
        vec![
            Col::U32(vec![port]),
            Col::U32(vec![row_index]),
            Col::U8(vec![0]),
            Col::F(vec![1.0]),
        ],
    ))?;
    tables.push(("gateways.arrow", g));

    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut digests = BTreeMap::new();
    let mut bytes = 0;
    tables.sort_by_key(|(n, _)| *n);
    for (name, x) in &tables {
        digests.insert((*name).to_owned(), write(out, name, x)?);
        bytes += std::fs::metadata(out.join(name))
            .map_err(|e| e.to_string())?
            .len();
    }
    // a cut from before #1764 left the table in `out`
    match std::fs::remove_file(out.join(LEFT_OUT)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            return Err(format!("{}: {e}", out.join(LEFT_OUT).display()));
        }
        _ => {}
    }
    if bytes > config.cap_bytes {
        return Err(format!(
            "the subset is {bytes} bytes, over the {} byte cap (ADR 0370)",
            config.cap_bytes
        ));
    }
    write_manifest(pack, config, out, &digests)?;
    Ok(Report {
        tables: digests,
        bytes,
        provinces: n_provinces + 1,
        countries: new_codes.len() + 1,
    })
}

/// Use by (country, origin, good) of an `econ_use_by_origin` table; a repeated key is an error.
fn origin_use_rows(t: &Table) -> Result<BTreeMap<(u32, u32, u64), f64>, String> {
    let (country, origin, value) = (t.u32s("country")?, t.u32s("origin")?, t.f64s("use")?);
    let good = t.col("good")?;
    let mut rows = BTreeMap::new();
    for r in 0..t.rows() {
        let key = (country[r], origin[r], good.key(r)?);
        if rows.insert(key, value[r]).is_some() {
            return Err(format!("{USE_BY_ORIGIN}: two rows for {key:?}"));
        }
    }
    Ok(rows)
}

/// Relative slack of the checks between `econ_use_by_origin` and `econ_home_shares`: the two
/// tables are sums of the same ICIO cells in different orders.
const ORIGIN_USE_TOL: f64 = 1e-9;

/// The input pack's `econ_use_by_origin` against its `econ_home_shares` (RFC 0490 D2): only ICIO
/// countries have rows, as buyer or origin; a country's use of a good from itself over its
/// absorption is its home share; and its use from every origin listed is no more than its
/// absorption. A table that fails here was not built with the home shares beside it.
fn check_origin_use(home_shares: &Table, origin_use: &Table) -> Result<(), String> {
    let (country, good) = (home_shares.u32s("country")?, home_shares.col("good")?);
    let (share, absorption) = (
        home_shares.f64s("home_share")?,
        home_shares.f64s("absorption")?,
    );
    let Col::B(icio) = home_shares.col("icio")? else {
        return Err(format!("{HOME_SHARES}: icio is not bool"));
    };
    let flagged: BTreeSet<u32> = (0..country.len())
        .filter(|&r| icio[r])
        .map(|r| country[r])
        .collect();
    let rows = origin_use_rows(origin_use)?;
    let mut listed: BTreeMap<(u32, u64), f64> = BTreeMap::new();
    for (&(c, o, g), &v) in &rows {
        if !flagged.contains(&c) || !flagged.contains(&o) {
            return Err(format!(
                "{USE_BY_ORIGIN}: country {c} or origin {o} is no ICIO economy of {HOME_SHARES}"
            ));
        }
        if v.is_nan() || v < 0.0 {
            return Err(format!(
                "{USE_BY_ORIGIN}: use {v} of country {c}, origin {o}, good {g}"
            ));
        }
        *listed.entry((c, g)).or_insert(0.0) += v;
    }
    for r in (0..country.len()).filter(|&r| icio[r] && absorption[r] > 0.0) {
        let (c, g) = (country[r], good.key(r)?);
        let fail = |what: &str| {
            Err(format!(
                "{USE_BY_ORIGIN}: country {c}, good {g}: {what} ({HOME_SHARES} has home share {} \
                 of absorption {})",
                share[r], absorption[r]
            ))
        };
        let Some(home) = rows.get(&(c, c, g)) else {
            return fail("no row with the country as its own origin");
        };
        if (home / absorption[r] - share[r]).abs() > ORIGIN_USE_TOL {
            return fail(&format!("home use {home} is not the home share"));
        }
        if listed[&(c, g)] > absorption[r] * (1.0 + ORIGIN_USE_TOL) {
            return fail(&format!(
                "use {} from the origins listed exceeds the absorption",
                listed[&(c, g)]
            ));
        }
    }
    Ok(())
}

/// `econ_home_shares` of the subset. Kept countries keep their rows. The rest of world's row is
/// combined by the config's rules; where the rule of `home_share` is `consolidated` (RFC 0490
/// D2, ADR 0737) its share is the one of the rest of world as one country on the ICIO grid:
/// `origin_use`, the subset's `econ_use_by_origin`, holds its members' use from its members in
/// its rows with itself as the origin, and its `absorption` is its members' total use. Trade
/// among the members is home use there, as it is in the model. A good the members do not use
/// has a NaN share, as a country's has.
fn subset_home_shares(
    config: &Config,
    input: &Table,
    origin_use: &Table,
    map: &[u32],
    row_index: u32,
    weight: &[f64],
) -> Result<Table, String> {
    let name = "econ_home_shares";
    let aggregated =
        |config: &Config| aggregate(config, name, input, &["country"], map, row_index, weight);
    if config.rule(name, "home_share") != Some(&Rule::Consolidated) {
        return aggregated(config);
    }
    // the share is a ratio of the members' totals: a mean of either side is not one
    for (table, column) in [(name, "absorption"), ("econ_use_by_origin", "use")] {
        if config.rule(table, column) != Some(&Rule::Sum) {
            return Err(format!(
                "{table}.{column}: home_share = \"consolidated\" needs the rule \"sum\""
            ));
        }
    }
    // the other columns by their rules; the rest of world's share is replaced below
    let mut others = config.clone();
    if let Some(rules) = others.rules.get_mut(name) {
        rules.insert("home_share".into(), Rule::First);
    }
    let mut out = aggregated(&others)?;
    let own = origin_use_rows(origin_use)?;
    let country = out.u32s("country")?.clone();
    let good: Vec<u64> = (0..out.rows())
        .map(|r| out.col("good")?.key(r))
        .collect::<Result<_, _>>()?;
    let absorption = out.f64s("absorption")?.clone();
    let i = out.index("home_share")?;
    let Col::F(share) = &mut out.cols[i] else {
        return Err(format!("{HOME_SHARES}: home_share is not f64"));
    };
    for r in (0..country.len()).filter(|&r| country[r] == row_index) {
        share[r] = if absorption[r] > 0.0 {
            let home = own.get(&(row_index, row_index, good[r])).ok_or_else(|| {
                format!(
                    "{USE_BY_ORIGIN}: no use of good {} by the rest of world from its members",
                    good[r]
                )
            })?;
            home / absorption[r]
        } else {
            f64::NAN
        };
    }
    Ok(out)
}

/// `econ_currencies` of the subset (ADR 0525): the kept countries' periods in their order, then
/// the rest of world's one open period in the currency its `currency` rule names (`const:`); its
/// `from` and `to` rules are `const:` with no value, the open date (null).
fn currencies(input: &Table, config: &Config, kept: &[&str]) -> Result<Table, String> {
    let name = "econ_currencies";
    let constant = |column: &str| match config.rule(name, column) {
        Some(Rule::Const(v)) => Ok(v.clone()),
        _ => Err(format!(
            "{name}.{column}: the rest of world needs a const: rule"
        )),
    };
    let currency = constant("currency")?;
    if currency.is_empty() || !constant("from")?.is_empty() || !constant("to")?.is_empty() {
        return Err(format!(
            "{name}: the rest of world takes a currency and open dates (from and to const: empty)"
        ));
    }
    let country = input.strings("country")?;
    let mut by_country: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (r, c) in country.iter().enumerate() {
        by_country.entry(c.as_str()).or_default().push(r);
    }
    let mut rows = Vec::new();
    for c in kept {
        rows.extend(
            by_country
                .get(c)
                .ok_or_else(|| format!("{name}: kept country {c} has no row"))?,
        );
    }
    let mut out = input.take(&rows);
    out.append(&one_row(
        &["country", "currency", "from", "to"],
        vec![
            Col::S(vec![Some(config.row.clone())]),
            Col::S(vec![Some(currency)]),
            Col::S(vec![None]),
            Col::S(vec![None]),
        ],
    ))?;
    Ok(out)
}

/// `econ_monetary` of the subset (ADR 0682): the rows of the currencies the subset's countries
/// hold on 1 January of the origin `year` in the input's order, the rest of world's last, which
/// floats on Taylor (1993) with pi* 2% from the start the input gives a bank HLW do not cover (ADRs
/// 0678 to 0680). A kept currency pegged to one the subset drops is refused.
fn monetary(input: &Table, currencies: &Table, year: i64) -> Result<Table, String> {
    use crate::econ::monetary::{Curated, Regime};
    let name = "econ_monetary";
    let (country, currency) = (
        currencies.strings("country")?,
        currencies.strings("currency")?,
    );
    let date = |c: &str| -> Result<Vec<Option<String>>, String> {
        match currencies.col(c)? {
            Col::S(v) => Ok(v.clone()),
            _ => Err(format!("econ_currencies.{c} is not text")),
        }
    };
    let (from, to) = (date("from")?, date("to")?);
    let start = crate::econ::currencies::start(year);
    let start = start.as_str();
    let mut held: Vec<&str> = Vec::new();
    for r in 0..country.len() {
        let in_use = from[r].as_deref().is_none_or(|f| f <= start)
            && to[r].as_deref().is_none_or(|t| start < t);
        if in_use && !held.contains(&currency[r].as_str()) {
            held.push(&currency[r]);
        }
    }
    let row_currency = currency.last().ok_or("econ_currencies: no rows")?.as_str();
    let codes = input.strings("currency")?;
    let rows: Vec<usize> = (0..codes.len())
        .filter(|&r| held.contains(&codes[r].as_str()))
        .collect();
    let mut out = input.take(&rows);
    let anchors = match out.col("anchor")? {
        Col::S(v) => v.clone(),
        _ => return Err(format!("{name}.anchor is not text")),
    };
    if let Some((c, a)) = out
        .strings("currency")?
        .iter()
        .zip(&anchors)
        .find_map(|(c, a)| {
            a.as_deref()
                .filter(|a| !held.contains(a))
                .map(|a| (c.clone(), a.to_owned()))
        })
    {
        return Err(format!(
            "{name}: kept currency {c} pegs to {a}, which the subset drops"
        ));
    }
    let uncovered = (0..codes.len())
        .find(|&r| !["USD", "CAD", "EUR"].contains(&codes[r].as_str()))
        .ok_or_else(|| format!("{name}: no bank outside HLW's coverage to take the start from"))?;
    let num = |c: &str| -> Result<f64, String> {
        match input.col(c)? {
            Col::F(v) => Ok(v[uncovered]),
            _ => Err(format!("{name}.{c} is not f64")),
        }
    };
    let text = |c: &str| -> Result<String, String> { Ok(input.strings(c)?[uncovered].clone()) };
    let (pi_star, pi_src) = Curated::default().pi_star(year);
    let (a_pi, a_y, slope_src) = Curated::default().slopes();
    let s = |v: &str| Col::S(vec![Some(v.to_owned())]);
    let mut names = vec![
        "currency",
        "regime",
        "anchor",
        "irr_class",
        "regime_source",
        "r_star",
        "g",
        "r_star_source",
        "pi_star",
        "pi_star_source",
        "a_pi",
        "a_y",
        "slopes_source",
    ];
    let mut row = vec![
        s(row_currency),
        s(Regime::Float.name()),
        Col::S(vec![None]),
        Col::U8(vec![Regime::Float.irr_class()]),
        s("rest of world of the subset: floats"),
        Col::F(vec![num("r_star")?]),
        Col::F(vec![num("g")?]),
        s(&text("r_star_source")?),
        Col::F(vec![pi_star]),
        s(&pi_src),
        Col::F(vec![a_pi]),
        Col::F(vec![a_y]),
        s(&slope_src),
    ];
    // a pack from before RFC 0622 has no inflation of the year before
    if input.col("inflation").is_ok() {
        names.push("inflation");
        row.push(Col::F(vec![pi_star]));
    }
    // nor one from before RFC 0651 the reserves
    if input.col("reserves").is_ok() {
        names.extend(["reserves", "reserves_source"]);
        row.extend([Col::F(vec![0.0]), Col::S(vec![None])]);
    }
    out.append(&one_row(&names, row))?;
    Ok(out)
}

/// `manifest.json`: the sources of the input pack less the excluded ones (ADR 0374), the
/// subset's own configuration, the table digests, and, when the input pack records them, each
/// table's lineage less the excluded sources (ADR 0213) and the tools that built it (ADR 0861);
/// the imputation counts are the subset's own tables' (ADR 0862).
fn write_manifest(
    pack: &Path,
    config: &Config,
    out: &Path,
    digests: &BTreeMap<String, String>,
) -> Result<(), String> {
    let path = pack.join("manifest.json");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let m: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let excluded = |id: &str| {
        config
            .exclude_sources
            .iter()
            .any(|p| p.strip_suffix('*').map_or(id == p, |p| id.starts_with(p)))
    };
    let sources = m["sources"].as_array().ok_or("manifest: no sources")?;
    let (drop, keep): (Vec<_>, Vec<_>) = sources
        .iter()
        .cloned()
        .partition(|s| s["source"].as_str().is_some_and(excluded));
    let mut out_manifest = serde_json::json!({
        "pack_format": m["pack_format"],
        "year": m["year"],
        "subset": {
            "countries": config.countries,
            "row": config.row,
            "config_sha256": hex(Sha256::digest(config.text.as_bytes())),
            "source_manifest_sha256": hex(Sha256::digest(text.as_bytes())),
        },
        "sources": keep,
        "excluded_sources": drop
            .iter()
            .filter_map(|s| s["source"].as_str())
            .collect::<BTreeSet<_>>(),
        "tables": digests,
    });
    if let Some(lineage) = m["lineage"].as_object() {
        let of = |ids: Vec<&str>| -> Vec<String> {
            let set: std::collections::BTreeSet<&str> =
                ids.into_iter().filter(|id| !excluded(id)).collect();
            set.into_iter().map(str::to_owned).collect()
        };
        let all: Vec<&str> = lineage
            .values()
            .filter_map(serde_json::Value::as_array)
            .flatten()
            .filter_map(serde_json::Value::as_str)
            .collect();
        // `row_members.arrow`, which the subset adds, is two columns of the input's
        // `econ_countries.arrow`; any other added table takes the whole input pack's.
        let pruned: BTreeMap<&String, Vec<String>> = digests
            .keys()
            .map(|t| {
                let from = if t == "row_members.arrow" {
                    "econ_countries.arrow"
                } else {
                    t.as_str()
                };
                let ids = match lineage.get(from).and_then(serde_json::Value::as_array) {
                    Some(ids) => ids.iter().filter_map(serde_json::Value::as_str).collect(),
                    None => all.clone(),
                };
                (t, of(ids))
            })
            .collect();
        out_manifest["lineage"] = serde_json::json!(pruned);
    }
    if !m["tools"].is_null() {
        out_manifest["tools"] = m["tools"].clone();
    }
    let imputation = crate::manifest::imputation(out, digests.keys())?.text();
    out_manifest["imputation"] = serde_json::from_str(&imputation).map_err(|e| e.to_string())?;
    let body = serde_json::to_string_pretty(&out_manifest).map_err(|e| e.to_string())? + "\n";
    std::fs::write(out.join("manifest.json"), body).map_err(|e| e.to_string())
}
