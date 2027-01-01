//! `econ_fertility_trend` (RFC 0722): births per woman of each country [`BEFORE`] years before the origin and at it, from the World
//! Population Prospects, which tell how fast they were falling.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use arrow_array::{ArrayRef, BooleanArray, Float64Array, UInt32Array};

use crate::read::wpp::{BySexBand, read_rates};

/// The written table.
pub const TABLE: &str = "econ_fertility_trend.arrow";

/// Years from the first figure of a country to the origin.
pub const BEFORE: i64 = 10;

type ByEconomy = BTreeMap<String, f64>;

/// Births per woman of every economy, [`BEFORE`] years before `year` and in it, in the indicators file at `path`.
pub fn load(path: &Path, year: i64) -> Result<[ByEconomy; 2], String> {
    Ok([
        read_rates(path, year - BEFORE, "TFR")?,
        read_rates(path, year, "TFR")?,
    ])
}

/// A row of each of `countries`, given by its source economies: their mean by the `people` of the origin, so that it does not move
/// when one of them outgrows another; `None` for a country that the figures lack.
pub fn rows(
    countries: &[Vec<String>],
    figures: &[ByEconomy; 2],
    people: &BTreeMap<String, BySexBand>,
) -> Vec<Option<[f64; 2]>> {
    let of = |parts: &Vec<String>| -> Option<[f64; 2]> {
        let (mut sum, mut all) = ([0.0; 2], 0.0);
        for p in parts {
            let persons = match parts.len() {
                1 => 1.0,
                _ => people.get(p).map_or(0.0, |n| n.iter().flatten().sum()),
            };
            if let [Some(a), Some(b)] = [0, 1].map(|y| figures[y].get(p)) {
                sum = [sum[0] + persons * a, sum[1] + persons * b];
                all += persons;
            }
        }
        (all > 0.0).then(|| sum.map(|x| x / all))
    };
    countries.iter().map(of).collect()
}

/// The columns of [`TABLE`]: a country without figures has zeros and `known` false.
pub fn columns(rows: &[Option<[f64; 2]>]) -> Vec<(String, ArrayRef)> {
    let births = |y: usize| {
        let of = |r: &Option<[f64; 2]>| r.map_or(0.0, |r| r[y]);
        Arc::new(Float64Array::from_iter_values(rows.iter().map(of))) as ArrayRef
    };
    let known: Vec<bool> = rows.iter().map(Option::is_some).collect();
    let country = UInt32Array::from_iter_values(0..rows.len() as u32);
    vec![
        ("country".into(), Arc::new(country) as ArrayRef),
        ("before".into(), births(0)),
        ("now".into(), births(1)),
        ("known".into(), Arc::new(BooleanArray::from(known))),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A country of two economies has their mean by the people of the origin in both years, and one without figures is not known.
    #[test]
    fn the_parts_count_by_their_people() {
        let of = |a: f64, b: f64| ByEconomy::from([("AAA".into(), a), ("BBB".into(), b)]);
        let persons = |n: f64| {
            let mut x = BySexBand::default();
            x[0][0] = n;
            x
        };
        let people = BTreeMap::from([("AAA".into(), persons(1.0)), ("BBB".into(), persons(3.0))]);
        let parts = |x: &[&str]| x.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>();
        let countries = [parts(&["AAA"]), parts(&["AAA", "BBB"]), parts(&["CCC"])];
        let rows = rows(&countries, &[of(6.0, 2.0), of(5.0, 1.0)], &people);
        assert_eq!(rows, [Some([6.0, 5.0]), Some([3.0, 2.0]), None]);
        let table = columns(&rows);
        assert!(table.len() == 4 && table.iter().all(|(_, c)| c.len() == 3));
    }
}
