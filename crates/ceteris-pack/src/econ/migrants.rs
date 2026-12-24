//! `econ_migrants` (RFC 0579): for each pair of pack countries, the persons of the origin living
//! in the destination and the persons moving each year in the five years to the origin year. A
//! destination's diaspora shares are its rows' stocks. Rows with one country at both ends hold its
//! moves between provinces ([`super::internal_moves`]).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use arrow_array::{ArrayRef, BooleanArray, Float64Array, UInt32Array};

use super::people::country_donor;
use crate::cache::Cache;
use crate::read::migrants::{FLOWS, Pairs, STEP, STOCKS, Stocks, read_flows, read_stocks};
use crate::read::people::{Observed, parts};
use crate::read::wdi::Names;

/// The written table.
pub const TABLE: &str = "econ_migrants.arrow";

/// The flow file's codes for states that split later, by the part that carries their rows here.
const FORMER: [(&str, &str); 3] = [("SCG", "SRB"), ("SUD", "SDN"), ("ANT", "CUW")];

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
    /// Movers a year by origin and destination.
    pub flows: Pairs,
}

/// The sources from the cache for the origin `year`: the stock of the last fifth year up to it and
/// the flow of the five years before that. `None` where either file is not cached (ADR 0983's
/// rule for a table without its files).
pub fn load(
    cache: &Cache,
    iso: &BTreeMap<i64, String>,
    year: i64,
) -> Result<Option<Inputs>, String> {
    let Some(paths) = cache.open_together(&[STOCKS, FLOWS])? else {
        return Ok(None);
    };
    let at = year - year.rem_euclid(STEP);
    Ok(Some(Inputs {
        stocks: read_stocks(&paths[0], iso, at)?,
        flows: read_flows(&paths[1], at - STEP)?,
    }))
}

/// The rows by (origin, destination) index into `countries` (code, sovereign), and a summary.
///
/// A pack country takes every source area it holds, and pairs inside one country are no
/// migration. A destination the flow estimates leave out (areas under 100,000 persons) admits at its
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
    for (former, part) in FORMER {
        if let Some(&i) = index.get(part) {
            index.entry(former.to_owned()).or_insert(i);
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
    place(&inputs.flows, |r, v| r.flow += v);

    // yearly admissions per resident of the destinations with flows, by source code
    let received: BTreeSet<u32> = inputs
        .flows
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
        "migrants: {} pairs, {:.1} million abroad ({:.1} million of unknown origin left out), {:.2} \
         million moving a year; admissions of donors: {}; codes of no pack country: {}; areas \
         without a code: {}",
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
