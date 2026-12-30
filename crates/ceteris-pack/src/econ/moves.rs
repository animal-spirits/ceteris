//! Persons who move between countries, worked out from who lives where at the start and at the end of five years (RFC 0689): the
//! pseudo-Bayesian demographic accounting in a closed world of Abel and Cohen (2019), on the UN's migrant stocks and population
//! prospects.
//!
//! People born in one country are in some country at the start and in some country at the end. Births and deaths aside, those who
//! are elsewhere at the end have moved. The least number of moves that does it ([`least`]) leaves out who comes as others go; at the
//! other end everybody could have moved ([`free`]). Azose and Raftery (2019) mix the two by [`LEAST`], fitted to recorded flows.

use std::collections::BTreeMap;

use crate::read::migrants::{Pairs, Stocks};

/// The weight of the least moves, 0.870 (Azose and Raftery 2019, fitted to the harmonised flows between European countries of 2002
/// to 2008).
pub const LEAST: f64 = 0.87;

/// The largest difference of a country's persons, relative, that ends the fit of the stocks to them.
const FIT: f64 = 1e-10;

/// Every country's persons, births and deaths, by ISO alpha-3.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct People {
    /// Persons at the start and at the end.
    pub persons: [BTreeMap<String, f64>; 2],
    /// Live births between the two.
    pub births: BTreeMap<String, f64>,
    /// Deaths between the two.
    pub deaths: BTreeMap<String, f64>,
}

/// Moves of a period by (origin, destination).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moves {
    /// Everybody's.
    pub all: Pairs,
    /// Those of people who go back to the country they were born in.
    pub back: f64,
    /// Those of people who go from one country to another and were born in neither.
    pub between: f64,
    /// All of them if nobody moved who didn't have to.
    pub least: f64,
}

/// Persons `[birthplace][residence]`.
type Table = Vec<Vec<f64>>;

/// The moves between the stocks `at` the start and at the end. A country is in where the stocks name it and `people` counts it; the
/// persons of a country who are not known to be born abroad are its own.
///
/// # Errors
///
/// Stocks that can't be brought to the countries' persons.
pub fn moves(at: [&Stocks; 2], people: &People) -> Result<Moves, String> {
    let named = |s: &Stocks, c: &str| s.persons.keys().any(|(o, d)| o == c || d == c);
    let codes: Vec<&String> = (people.persons[0].keys())
        .filter(|c| people.persons[1].contains_key(*c))
        .filter(|c| people.births.contains_key(*c) && people.deaths.contains_key(*c))
        .filter(|c| named(at[0], c) && named(at[1], c))
        .collect();
    let index: BTreeMap<&String, usize> = codes.iter().enumerate().map(|(i, c)| (*c, i)).collect();
    let n = codes.len();
    let [mut start, mut end] = [0, 1].map(|k| -> Table {
        let mut table = vec![vec![0.0; n]; n];
        let mut own: Vec<f64> = codes.iter().map(|c| people.persons[k][*c]).collect();
        for ((o, d), &v) in &at[k].persons {
            let Some(&d) = index.get(d) else { continue };
            own[d] -= v;
            if let Some(&o) = index.get(o).filter(|o| **o != d) {
                table[o][d] += v;
            }
        }
        for (d, v) in &at[k].unknown {
            if let Some(&d) = index.get(d) {
                own[d] -= v;
            }
        }
        for (i, own) in own.into_iter().enumerate() {
            table[i][i] = own.max(0.0);
        }
        table
    });
    // of those at the start who live on, and of those at the end who were born by then
    for (j, c) in codes.iter().enumerate() {
        let living = 1.0 - people.deaths[*c] / people.persons[0][*c];
        start.iter_mut().for_each(|row| row[j] *= living);
        end[j][j] = (end[j][j] - people.births[*c]).max(0.0);
    }
    close(&mut start, &mut end)?;
    let mut out = Moves::default();
    for (b, (from, to)) in start.iter().zip(&end).enumerate() {
        let (stay, all) = (least(from, to), free(from, to));
        for i in 0..n {
            for j in (0..n).filter(|&j| j != i) {
                let v = LEAST * stay(i, j) + (1.0 - LEAST) * all(i, j);
                if v > 0.0 {
                    *(out.all)
                        .entry((codes[i].clone(), codes[j].clone()))
                        .or_default() += v;
                    out.least += stay(i, j);
                    out.back += if j == b { v } else { 0.0 };
                    out.between += if j != b && i != b { v } else { 0.0 };
                }
            }
        }
    }
    Ok(out)
}

/// Brings both tables to the same number of people born in each country, halfway between the two, and each to the persons it has in
/// every country, so that what a country gains by moves is what its births and deaths don't explain.
fn close(start: &mut Table, end: &mut Table) -> Result<(), String> {
    let n = start.len();
    let row = |t: &Table| -> Vec<f64> { t.iter().map(|r| r.iter().sum()).collect() };
    let column = |t: &Table| -> Vec<f64> { (0..n).map(|j| t.iter().map(|r| r[j]).sum()).collect() };
    let born: Vec<f64> = (row(start).iter().zip(row(end)))
        .map(|(a, b)| 0.5 * (a + b))
        .collect();
    let world: f64 = born.iter().sum();
    for table in [start, end] {
        let mut living = column(table);
        let sum: f64 = living.iter().sum();
        living.iter_mut().for_each(|x| *x *= world / sum);
        let (mut have, mut off) = (living.clone(), f64::INFINITY);
        for _ in 0..100_000 {
            // people last, so that every birthplace has as many at the start as at the end
            for (r, b) in table.iter_mut().zip(&born) {
                for (x, (h, l)) in r.iter_mut().zip(have.iter().zip(&living)) {
                    *x *= if *h > 0.0 { l / h } else { 0.0 };
                }
                let sum: f64 = r.iter().sum();
                if sum > 0.0 {
                    r.iter_mut().for_each(|x| *x *= b / sum);
                }
            }
            have = column(table);
            off = (have.iter().zip(&living))
                .map(|(h, l)| (h - l).abs() / l.max(1.0))
                .fold(0.0, f64::max);
            if off <= FIT {
                break;
            }
        }
        if off > 1e-6 {
            return Err(format!(
                "the migrant stocks don't fit the countries' persons: {off:e} off"
            ));
        }
    }
    Ok(())
}

/// The least moves of the people born in one country from `i` to `j`: as many as can stay do, and those who can't go where people
/// are missing, in proportion.
fn least<'a>(from: &'a [f64], to: &'a [f64]) -> impl Fn(usize, usize) -> f64 + 'a {
    let short = |have: f64, want: f64| (want - have).max(0.0);
    let missing: f64 = from.iter().zip(to).map(|(&f, &t)| short(f, t)).sum();
    move |i, j| {
        if missing > 0.0 {
            short(to[i], from[i]) * short(from[j], to[j]) / missing
        } else {
            0.0
        }
    }
}

/// The moves of the people born in one country from `i` to `j` if where they end has nothing to do with where they start.
fn free<'a>(from: &'a [f64], to: &'a [f64]) -> impl Fn(usize, usize) -> f64 + 'a {
    let people: f64 = to.iter().sum();
    move |i, j| {
        if people > 0.0 {
            from[i] * to[j] / people
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stocks(v: &[(&str, &str, f64)]) -> Stocks {
        let persons = v
            .iter()
            .map(|(o, d, n)| (((*o).to_owned(), (*d).to_owned()), *n));
        Stocks {
            persons: persons.collect(),
            ..Stocks::default()
        }
    }
    fn map(v: [f64; 3]) -> BTreeMap<String, f64> {
        ["A", "B", "C"]
            .map(str::to_owned)
            .into_iter()
            .zip(v)
            .collect()
    }

    /// Nobody is born or dies; 100 of A's go to B and 30 of B's come back from C.
    #[test]
    fn the_least_moves_are_the_change_of_the_stocks() {
        let at = [
            stocks(&[("A", "B", 50.0), ("B", "C", 40.0), ("C", "A", 10.0)]),
            stocks(&[("A", "B", 150.0), ("B", "C", 10.0), ("C", "A", 10.0)]),
        ];
        let people = People {
            persons: [map([1000.0, 2000.0, 500.0]), map([900.0, 2130.0, 470.0])],
            births: map([0.0; 3]),
            deaths: map([0.0; 3]),
        };
        let m = moves([&at[0], &at[1]], &people).unwrap();
        assert!((m.least - 130.0).abs() < 1e-6, "{}", m.least);
        let pair = |o: &str, d: &str| m.all[&(o.to_owned(), d.to_owned())];
        // of A's 1040 people 990 were at home, and 150 end in B; nobody born elsewhere goes from A to B
        let want = LEAST * 100.0 + (1.0 - LEAST) * 990.0 * 150.0 / 1040.0;
        assert!((pair("A", "B") - want).abs() < 1e-6, "{}", pair("A", "B"));
        assert!(m.back > 0.87 * 30.0 && m.between < 1e-6);
    }

    /// What a country gains is its persons at the end less those at the start, births and deaths aside.
    #[test]
    fn a_country_gains_what_births_and_deaths_leave() {
        let at = [
            stocks(&[
                ("A", "B", 50.0),
                ("B", "C", 40.0),
                ("C", "A", 10.0),
                ("A", "C", 5.0),
            ]),
            stocks(&[
                ("A", "B", 90.0),
                ("B", "C", 45.0),
                ("C", "A", 12.0),
                ("A", "C", 9.0),
            ]),
        ];
        let people = People {
            persons: [map([1000.0, 2000.0, 500.0]), map([1010.0, 2150.0, 540.0])],
            births: map([120.0, 200.0, 80.0]),
            deaths: map([60.0, 90.0, 50.0]),
        };
        let m = moves([&at[0], &at[1]], &people).unwrap();
        for (c, gain) in [("A", -50.0), ("B", 40.0), ("C", 10.0)] {
            let sum = |f: &dyn Fn(&(String, String)) -> bool| -> f64 {
                m.all.iter().filter(|(k, _)| f(k)).map(|(_, v)| v).sum()
            };
            let net = sum(&|k| k.1 == c) - sum(&|k| k.0 == c);
            assert!((net - gain).abs() < 1e-5, "{c}: {net}");
        }
        assert!(m.all.values().sum::<f64>() > m.least);
    }
}
