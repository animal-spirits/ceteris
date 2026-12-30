//! `econ_migrants` (RFC 0579): for each pair of pack countries, the persons of the origin living
//! in the destination and the persons moving each year in the five years to the origin year. A
//! destination's diaspora shares are its rows' stocks. Rows with one country at both ends hold its
//! moves between provinces ([`super::internal_moves`]).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use arrow_array::{ArrayRef, BooleanArray, Float64Array, UInt32Array};

use super::moves::{Moves, People, moves};
use super::people::country_donor;
use crate::cache::Cache;
use crate::read::migrants::{Pairs, STEP, STOCKS, Stocks, read_stocks};
use crate::read::people::{Observed, parts};
use crate::read::wdi::Names;
use crate::read::wpp::{INDICATORS, read_rates};

/// The written table.
pub const TABLE: &str = "econ_migrants.arrow";

/// A pair of pack countries.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Row {
    /// Persons of the origin living in the destination.
    pub stock: f64,
    /// Persons moving from the origin to the destination in a year.
    pub flow: f64,
    /// The flow is a donor's rate of admission over the destination's own migrants.
    pub imputed: bool,
}

/// Rows by (origin, destination) pack country index.
pub type Rows = BTreeMap<(u32, u32), Row>;

/// Both sources for the origin year.
#[derive(Debug, Default, PartialEq)]
pub struct Inputs {
    /// Migrants by origin and destination.
    pub stocks: Stocks,
    /// Those who moved in the five years before.
    pub moves: Moves,
}

/// The stock of the last fifth year up to the origin `year` and the moves of the five years before that, from the UN's stocks at
/// both ends and its population prospects. `None` where the stocks are not cached (ADR 0983's rule for a table without its files).
///
/// # Errors
///
/// A file that can't be read, and stocks that don't fit the countries' persons.
pub fn load(
    cache: &Cache,
    iso: &BTreeMap<i64, String>,
    year: i64,
) -> Result<Option<Inputs>, String> {
    let Some(paths) = cache.open_together(&[STOCKS, INDICATORS])? else {
        return Ok(None);
    };
    let at = year - year.rem_euclid(STEP);
    let before = read_stocks(&paths[0], iso, at - STEP)?;
    let stocks = read_stocks(&paths[0], iso, at)?;
    let read = |column: &str, year: i64| -> Result<BTreeMap<String, f64>, String> {
        let thousands = read_rates(&paths[1], year, column)?;
        Ok(thousands
            .into_iter()
            .map(|(c, x)| (c, 1000.0 * x))
            .collect())
    };
    // from the middle of one year to the middle of the other
    let sum = |column: &str| -> Result<BTreeMap<String, f64>, String> {
        let mut sum: BTreeMap<String, f64> = BTreeMap::new();
        for y in at - STEP..=at {
            let part = if y == at || y == at - STEP { 0.5 } else { 1.0 };
            for (code, x) in read(column, y)? {
                *sum.entry(code).or_default() += part * x;
            }
        }
        Ok(sum)
    };
    let people = People {
        persons: [read(PERSONS, at - STEP)?, read(PERSONS, at)?],
        births: sum("Births")?,
        deaths: sum("Deaths")?,
    };
    let moves = moves([&before, &stocks], &people)?;
    Ok(Some(Inputs { stocks, moves }))
}

/// Persons on 1 July, in thousands.
const PERSONS: &str = "TPopulation1July";

/// What the moves of five years come to, and the ten largest.
pub fn counts(m: &Moves) -> String {
    let all: f64 = m.all.values().sum();
    let mut most: Vec<_> = m.all.iter().collect();
    most.sort_by(|a, b| b.1.total_cmp(a.1).then(a.0.cmp(b.0)));
    let most: Vec<String> = (most.iter().take(10))
        .map(|((o, d), v)| format!("{o} to {d} {:.2}", **v / 1e6))
        .collect();
    format!(
        "moves of five years, million: {:.1}, {:.1} at the least; {:.0}% back to where they were born, {:.0}% between other \
         countries; the most: {}",
        all / 1e6,
        m.least / 1e6,
        100.0 * m.back / all,
        100.0 * m.between / all,
        most.join(", ")
    )
}

/// The rows by (origin, destination) index into `countries` (code, sovereign), and a summary.
///
/// A pack country takes every source area it holds, and pairs inside one country are no
/// migration. A destination that the UN's stocks leave out admits at its
/// donor's rate per resident, from its own migrants' origins, else from the donor's.
///
/// # Errors
///
/// A destination without flows and without a donor.
pub fn rows(
    inputs: &Inputs,
    countries: &[(String, String)],
    iso: &Names,
    obs: &Observed,
    persons: &BTreeMap<String, f64>,
) -> Result<(Rows, String), String> {
    let mut index: BTreeMap<String, u32> = BTreeMap::new();
    for (i, (code, _)) in countries.iter().enumerate() {
        for part in parts(code, iso) {
            index.entry(part).or_insert(i as u32);
        }
    }
    let mut out = Rows::new();
    let mut outside = BTreeSet::new();
    let mut place = |pairs: &Pairs, add: fn(&mut Row, f64)| {
        for ((o, d), &v) in pairs {
            match (index.get(o), index.get(d)) {
                (Some(&o), Some(&d)) if o != d && v > 0.0 => {
                    add(out.entry((o, d)).or_default(), v);
                }
                (Some(_), Some(_)) => {}
                (o_at, _) => {
                    outside.insert(if o_at.is_none() { o.clone() } else { d.clone() });
                }
            }
        }
    };
    place(&inputs.stocks.persons, |r, v| r.stock += v);
    place(&inputs.moves.all, |r, v| r.flow += v / STEP as f64);

    // yearly admissions per resident of the destinations with moves, by source code
    let received: BTreeSet<u32> = inputs
        .moves
        .all
        .keys()
        .filter_map(|(_, d)| index.get(d).copied())
        .collect();
    let mut rate: BTreeMap<String, (u32, f64)> = BTreeMap::new();
    for &d in &received {
        let code = &countries[d as usize].0;
        let Some(&n) = persons.get(code).filter(|n| **n > 0.0) else {
            continue;
        };
        let into: f64 = column(&out, d).map(|(_, r)| r.flow).sum();
        for part in parts(code, iso) {
            rate.insert(part, (d, into / n));
        }
    }
    let mut imputed = Vec::new();
    for (i, (code, sovereign)) in countries.iter().enumerate() {
        let d = i as u32;
        if received.contains(&d) {
            continue;
        }
        let donor = country_donor(code, sovereign, &rate, obs, iso)
            .map_err(|e| format!("migrants: {code}: {e}"))?;
        let (from, per_head) = rate[&donor];
        let admitted = per_head * persons.get(code).copied().unwrap_or(0.0);
        let own: Vec<(u32, f64)> = column(&out, d).map(|(o, r)| (o, r.stock)).collect();
        let shares = if own.iter().any(|x| x.1 > 0.0) {
            own
        } else {
            let flows = column(&out, from).filter(|(o, _)| *o != d);
            flows.map(|(o, r)| (o, r.flow)).collect()
        };
        let whole: f64 = shares.iter().map(|x| x.1).sum();
        for (o, share) in shares {
            if admitted > 0.0 && share > 0.0 {
                let row = out.entry((o, d)).or_default();
                (row.flow, row.imputed) = (admitted * share / whole, true);
            }
        }
        imputed.push(code.as_str());
    }
    let total = |f: fn(&Row) -> f64| out.values().map(f).sum::<f64>();
    let unknown: f64 = inputs.stocks.unknown.values().sum();
    let report = format!(
        "{}\nmigrants: {} pairs, {:.1} million abroad ({:.1} million of unknown origin left out), {:.2} \
         million moving a year; admissions of donors: {}; codes of no pack country: {}; areas \
         without a code: {}",
        counts(&inputs.moves),
        out.len(),
        total(|r| r.stock) / 1e6,
        unknown / 1e6,
        total(|r| r.flow) / 1e6,
        imputed.join(" "),
        outside.into_iter().collect::<Vec<_>>().join(" "),
        inputs
            .stocks
            .unmatched
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join(", "),
    );
    Ok((out, report))
}

/// The rows into destination `d`, by origin.
fn column(rows: &Rows, d: u32) -> impl Iterator<Item = (u32, Row)> + '_ {
    rows.iter()
        .filter(move |((_, to), _)| *to == d)
        .map(|((o, _), r)| (*o, *r))
}

/// The table's columns, by origin and then destination.
pub fn columns(rows: &Rows) -> Vec<(String, ArrayRef)> {
    let key = |f: fn(&(u32, u32)) -> u32| -> ArrayRef {
        Arc::new(UInt32Array::from_iter_values(rows.keys().map(f)))
    };
    let value = |f: fn(&Row) -> f64| -> ArrayRef {
        Arc::new(Float64Array::from_iter_values(rows.values().map(f)))
    };
    let imputed: Vec<bool> = rows.values().map(|r| r.imputed).collect();
    vec![
        ("origin".into(), key(|k| k.0)),
        ("destination".into(), key(|k| k.1)),
        ("stock".into(), value(|r| r.stock)),
        ("flow".into(), value(|r| r.flow)),
        ("flow_imputed".into(), Arc::new(BooleanArray::from(imputed))),
    ]
}
