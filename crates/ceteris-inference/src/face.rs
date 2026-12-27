//! The V5 face-validity review (spec 15.3, `specs/inference/V5.md`, #782): a run's annual country
//! series in the reviewers' units, and the blinded set that pairs them with observed series
//! (Schruben 1980).

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use crate::inference::design::{FACE, stream};
use crate::speed_series::{Annual, Month};

/// The reviewed years: growth and inflation need 2000, so the run covers 2000 to 2010.
pub const YEARS: RangeInclusive<i32> = 2001..=2010;

/// The reviewed series, in file order.
pub const SERIES: [&str; 3] = ["gdp_growth", "inflation", "unemployment"];

#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub country: String,
    pub series: String,
    pub year: i32,
    pub value: f64,
}

/// Annual points of `months` (month 0 is January of `first_year`) for the countries `codes`, in
/// pack order: GDP growth and inflation are 100 ln of consecutive annual output and price
/// levels, so they start in the second year; unemployment is the annual mean rate.
pub fn panel(months: &[Month], codes: &[String], first_year: i32) -> Vec<Point> {
    let mut out = Vec::new();
    for (c, code) in codes.iter().enumerate() {
        let a = Annual::of(months, c);
        let growth = |v: &[f64]| -> Vec<f64> {
            v.windows(2)
                .map(|w| 100.0 * libm::log(w[1] / w[0]))
                .collect()
        };
        let columns = [
            (SERIES[0], 1, growth(&a.output)),
            (SERIES[1], 1, growth(&a.price)),
            (SERIES[2], 0, a.unemployment.clone()),
        ];
        for (series, offset, values) in columns {
            for (k, &value) in values.iter().enumerate() {
                out.push(Point {
                    country: code.clone(),
                    series: series.to_string(),
                    year: first_year + offset + k as i32,
                    value,
                });
            }
        }
    }
    out
}

const HEADER: &str = "country,series,year,value";

pub fn to_csv(points: &[Point]) -> String {
    let mut s = format!("{HEADER}\n");
    for p in points {
        s += &format!("{},{},{},{}\n", p.country, p.series, p.year, p.value);
    }
    s
}

/// Reads `country,series,year,value` rows; a value that is not a finite number is an error.
pub fn parse_csv(text: &str) -> Result<Vec<Point>, String> {
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some(HEADER) {
        return Err(format!("expected the header {HEADER}"));
    }
    lines
        .filter(|l| !l.trim().is_empty())
        .enumerate()
        .map(|(i, l)| {
            let f: Vec<&str> = l.split(',').map(str::trim).collect();
            let bad = || format!("row {}: {l}", i + 2);
            let [country, series, year, value] = f[..] else {
                return Err(bad());
            };
            let value: f64 = value.parse().map_err(|_| bad())?;
            if !value.is_finite() {
                return Err(bad());
            }
            Ok(Point {
                country: country.to_string(),
                series: series.to_string(),
                year: year.parse().map_err(|_| bad())?,
                value,
            })
        })
        .collect()
}

/// The reviewers' file and the key, both CSV.
#[derive(Clone, Debug, PartialEq)]
pub struct Blinded {
    /// `case,series,year,a,b`: one row per case and year, country names withheld.
    pub review: String,
    /// `case,country,series,real`: which of a and b is observed.
    pub key: String,
    pub cases: usize,
}

/// Pairs every (country, series) that `model` and `observed` both cover in each of `years`,
/// shuffles the pairs with `seed`, keeps the first `per_series` of each series, and puts the
/// observed path at a or b by a fair draw per case. Errors when no pair is complete.
pub fn blind(
    model: &[Point],
    observed: &[Point],
    years: RangeInclusive<i32>,
    per_series: usize,
    seed: u64,
) -> Result<Blinded, String> {
    type Paths = BTreeMap<(String, String), BTreeMap<i32, f64>>;
    let index = |points: &[Point]| -> Paths {
        let mut m = Paths::new();
        for p in points.iter().filter(|p| years.contains(&p.year)) {
            m.entry((p.country.clone(), p.series.clone()))
                .or_default()
                .insert(p.year, p.value);
        }
        m
    };
    let (model, observed) = (index(model), index(observed));
    let n_years = years.clone().count();
    let mut pairs: Vec<&(String, String)> = model
        .iter()
        .filter(|(k, v)| v.len() == n_years && observed.get(*k).is_some_and(|o| o.len() == n_years))
        .map(|(k, _)| k)
        .collect();
    if pairs.is_empty() {
        return Err(format!(
            "no country and series is complete in both files over {years:?}"
        ));
    }
    for i in (1..pairs.len()).rev() {
        let j = (stream(seed, FACE, 0, i as u32).uniform() * (i + 1) as f64) as usize;
        pairs.swap(i, j.min(i));
    }
    let mut taken: BTreeMap<&str, usize> = BTreeMap::new();
    pairs.retain(|(_, s)| {
        let n = taken.entry(s.as_str()).or_default();
        *n += 1;
        *n <= per_series
    });
    let mut review = String::from("case,series,year,a,b\n");
    let mut key = String::from("case,country,series,real\n");
    for (case, pair) in pairs.iter().enumerate() {
        let case = case + 1;
        let real_a = stream(seed, FACE, 1, case as u32).uniform() < 0.5;
        let (m, o) = (&model[*pair], &observed[*pair]);
        for year in years.clone() {
            let (a, b) = if real_a {
                (o[&year], m[&year])
            } else {
                (m[&year], o[&year])
            };
            review += &format!("{case},{},{year},{a:.2},{b:.2}\n", pair.1);
        }
        key += &format!(
            "{case},{},{},{}\n",
            pair.0,
            pair.1,
            if real_a { "a" } else { "b" }
        );
    }
    Ok(Blinded {
        review,
        key,
        cases: pairs.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(country: &str, series: &str, years: RangeInclusive<i32>, base: f64) -> Vec<Point> {
        years
            .map(|y| Point {
                country: country.into(),
                series: series.into(),
                year: y,
                value: base + f64::from(y - 2000),
            })
            .collect()
    }

    #[test]
    fn csv_round_trips() {
        let p = points("FRA", "inflation", 2001..=2003, 1.5);
        assert_eq!(parse_csv(&to_csv(&p)).unwrap(), p);
        assert!(parse_csv("country,series,year,value\nFRA,inflation,2001,NaN\n").is_err());
    }

    #[test]
    fn panel_starts_growth_in_the_second_year() {
        let months: Vec<Month> = (0..36)
            .map(|t| Month {
                price: vec![1.0 + (t / 12) as f64],
                unemployment: vec![5.0],
                output: vec![1.0],
                expected: 0.0,
                wage: vec![],
            })
            .collect();
        let p = panel(&months, &["X".into()], 2000);
        let years = |s: &str| {
            p.iter()
                .filter(|q| q.series == s)
                .map(|q| q.year)
                .collect::<Vec<_>>()
        };
        assert_eq!(years("gdp_growth"), [2001, 2002]);
        assert_eq!(years("unemployment"), [2000, 2001, 2002]);
        let infl: Vec<f64> = p
            .iter()
            .filter(|q| q.series == "inflation")
            .map(|q| q.value)
            .collect();
        assert!((infl[0] - 100.0 * libm::log(2f64)).abs() < 1e-12);
    }
}
