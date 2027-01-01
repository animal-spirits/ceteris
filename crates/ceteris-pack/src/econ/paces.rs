//! `econ_paces` (RFC 0722): births per woman and life expectancy of each country [`BEFORE`] years before the origin and at it, from
//! the World Population Prospects, which tell how fast the country was going.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use arrow_array::{ArrayRef, BooleanArray, Float64Array, UInt32Array};

use crate::read::wpp::{BySexBand, read_rates};

/// The written table.
pub const TABLE: &str = "econ_paces.arrow";

/// Years from the first figure of a country to the origin.
pub const BEFORE: i64 = 10;

/// The indicators: births per woman and life expectancy at birth of both sexes.
const COLUMNS: [&str; 2] = ["TFR", "LEx"];

type ByEconomy = BTreeMap<String, f64>;

/// The figures of every economy, [`COLUMNS`] by [`BEFORE`] years before the origin and at it.
pub type Figures = [[ByEconomy; 2]; 2];

/// One country: births per woman and life expectancy, before and at the origin.
pub type Row = [[f64; 2]; 2];

/// The figures of `year` and of [`BEFORE`] years before in the indicators file at `path`.
pub fn load(path: &Path, year: i64) -> Result<Figures, String> {
    let of = |column: &str| -> Result<[ByEconomy; 2], String> {
        Ok([
            read_rates(path, year - BEFORE, column)?,
            read_rates(path, year, column)?,
        ])
    };
    Ok([of(COLUMNS[0])?, of(COLUMNS[1])?])
}

/// A row of each of `countries`, given by its source economies: their mean by the `people` of the origin, so that it does not move
/// when one of them outgrows another; `None` for a country that the figures lack.
pub fn rows(
    countries: &[Vec<String>],
    figures: &Figures,
    people: &BTreeMap<String, BySexBand>,
) -> Vec<Option<Row>> {
    let persons = |p: &String| people.get(p).map(|n| n.iter().flatten().sum::<f64>());
    let of = |parts: &Vec<String>| -> Option<Row> {
        let mut sum = [[0.0; 2]; 2];
        let mut all = 0.0;
        for p in parts {
            let n = if parts.len() == 1 {
                Some(1.0)
            } else {
                persons(p)
            };
            let Some(n) = n else { continue };
            let at = |k: usize, y: usize| figures[k][y].get(p).copied();
            let [Some(a), Some(b), Some(c), Some(d)] = [at(0, 0), at(0, 1), at(1, 0), at(1, 1)]
            else {
                continue;
            };
            for (s, x) in sum.iter_mut().flatten().zip([a, b, c, d]) {
                *s += n * x;
            }
            all += n;
        }
        (all > 0.0).then(|| sum.map(|k| k.map(|x| x / all)))
    };
    countries.iter().map(of).collect()
}

/// The columns of [`TABLE`]: a country without figures has zeros and `known` false.
pub fn columns(rows: &[Option<Row>]) -> Vec<(String, ArrayRef)> {
    let number = |k: usize, y: usize| {
        let of = |r: &Option<Row>| r.map_or(0.0, |r| r[k][y]);
        Arc::new(Float64Array::from_iter_values(rows.iter().map(of))) as ArrayRef
    };
    let known: Vec<bool> = rows.iter().map(Option::is_some).collect();
    vec![
        (
            "country".into(),
            Arc::new(UInt32Array::from_iter_values(0..rows.len() as u32)) as ArrayRef,
        ),
        ("births_before".into(), number(0, 0)),
        ("births".into(), number(0, 1)),
        ("life_before".into(), number(1, 0)),
        ("life".into(), number(1, 1)),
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
        let figures = [
            [of(6.0, 2.0), of(5.0, 1.0)],
            [of(50.0, 70.0), of(52.0, 74.0)],
        ];
        let persons = |n: f64| {
            let mut x = BySexBand::default();
            x[0][0] = n;
            x
        };
        let people = BTreeMap::from([("AAA".into(), persons(1.0)), ("BBB".into(), persons(3.0))]);
        let parts = |x: &[&str]| x.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>();
        let countries = [parts(&["AAA"]), parts(&["AAA", "BBB"]), parts(&["CCC"])];
        let rows = rows(&countries, &figures, &people);
        assert_eq!(rows[0], Some([[6.0, 5.0], [50.0, 52.0]]));
        assert_eq!(rows[1], Some([[3.0, 2.0], [65.0, 68.5]]));
        assert_eq!(rows[2], None);
        let table = columns(&rows);
        assert_eq!(table.len(), 6);
        assert!(table.iter().all(|(_, c)| c.len() == 3));
    }
}
