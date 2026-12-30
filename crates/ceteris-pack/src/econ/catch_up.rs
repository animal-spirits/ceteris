//! `econ_catch_up` (RFC 0691): where each country stands against the United States at the origin, in logs of total factor
//! productivity and of human capital per worker. Both are PWT 11's `ctfp` and `hc`; productivity that PWT has none of follows
//! from GDP per person, as it does across the economies that it has ([`by_income`]).

use std::collections::BTreeMap;
use std::sync::Arc;

use arrow_array::{ArrayRef, BooleanArray, Float64Array, UInt32Array};

use super::people::country_donor;
use crate::read::ByYear;
use crate::read::people::{Observed, parts};
use crate::read::wdi::Names;

/// The written table.
pub const TABLE: &str = "econ_catch_up.arrow";

/// The country that the others stand against.
pub const LEADER: &str = "USA";

type ByEconomy = BTreeMap<String, f64>;

/// One country against the leader, in logs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    /// Total factor productivity.
    pub gap: f64,
    /// Human capital per worker.
    pub schooling: f64,
    /// Whether it is the leader.
    pub leader: bool,
    /// Productivity follows from GDP per person or is a donor's.
    pub gap_imputed: bool,
    /// Human capital is a donor's.
    pub schooling_imputed: bool,
}

/// PWT's figures of one year.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Levels {
    /// Log of productivity over the leader's.
    pub gap: ByEconomy,
    /// Log of human capital over the leader's.
    pub schooling: ByEconomy,
    /// Log of GDP per person over the leader's.
    pub income: ByEconomy,
    /// GDP at constant prices, the weight of an economy that is part of a country.
    pub gdp: ByEconomy,
}

/// The levels of `year` in PWT's series; `None` where the leader lacks one.
pub fn levels(pwt: &BTreeMap<&str, BTreeMap<String, ByYear>>, year: i64) -> Option<Levels> {
    let at = |name: &str| -> ByEconomy {
        let of = pwt.get(name).into_iter().flatten();
        of.filter_map(|(e, s)| Some((e.clone(), *s.get(&year).filter(|x| **x > 0.0)?)))
            .collect()
    };
    let over_leader = |x: ByEconomy| -> Option<ByEconomy> {
        let leader = *x.get(LEADER)?;
        let log = |(e, v): (String, f64)| (e, libm::log(v / leader));
        Some(x.into_iter().map(log).collect())
    };
    let (gdp, people) = (at("rgdpna"), at("pop"));
    let income = gdp
        .iter()
        .filter_map(|(e, y)| Some((e.clone(), y / people.get(e)?)))
        .collect();
    Some(Levels {
        gap: over_leader(at("ctfp"))?,
        schooling: over_leader(at("hc"))?,
        income: over_leader(income)?,
        gdp,
    })
}

/// Intercept and slope of the log of productivity on that of GDP per person, by least squares over the economies that have both
/// but `without`.
pub fn by_income(l: &Levels, without: &str) -> Option<[f64; 2]> {
    let points: Vec<(f64, f64)> = l
        .gap
        .iter()
        .filter(|(e, _)| *e != without)
        .filter_map(|(e, y)| Some((*l.income.get(e)?, *y)))
        .collect();
    let n = points.len() as f64;
    let mean = |f: fn(&(f64, f64)) -> f64| points.iter().map(f).sum::<f64>() / n;
    let (mx, my) = (mean(|p| p.0), mean(|p| p.1));
    let sxx: f64 = points.iter().map(|p| (p.0 - mx).powi(2)).sum();
    let sxy: f64 = points.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    (sxx > 0.0).then(|| [my - sxy / sxx * mx, sxy / sxx])
}

/// Rows by index into `countries` (code, sovereign), and a summary; `None` where PWT lacks the leader. A country that is
/// several economies of PWT takes their mean by GDP.
///
/// # Errors
///
/// A country without data of its own and without a donor.
pub fn rows(
    countries: &[(String, String)],
    iso: &Names,
    obs: &Observed,
    year: i64,
) -> Result<Option<(Vec<Row>, String)>, String> {
    let Some(l) = levels(&obs.drift_pwt, year) else {
        return Ok(None);
    };
    let Some([level, slope]) = by_income(&l, "") else {
        return Ok(None);
    };
    let mut gap = l.gap.clone();
    for (e, y) in &l.income {
        gap.entry(e.clone()).or_insert(level + slope * y);
    }
    let own = |of: &[String], x: &ByEconomy| -> Option<f64> {
        let found: Vec<(f64, f64)> = of
            .iter()
            .filter_map(|p| Some((*x.get(p)?, l.gdp.get(p).copied().unwrap_or(1.0))))
            .collect();
        let gdp: f64 = found.iter().map(|p| p.1).sum();
        (gdp > 0.0).then(|| found.iter().map(|p| p.0 * p.1).sum::<f64>() / gdp)
    };
    let mut out = Vec::with_capacity(countries.len());
    for (code, sovereign) in countries {
        let of = parts(code, iso);
        let or_donor = |x: &ByEconomy| -> Result<f64, String> {
            if let Some(v) = own(&of, x) {
                return Ok(v);
            }
            let donor = country_donor(code, sovereign, x, obs, iso)
                .map_err(|e| format!("catch-up: {code}: {e}"))?;
            Ok(x[&donor])
        };
        out.push(Row {
            gap: or_donor(&gap)?,
            schooling: or_donor(&l.schooling)?,
            leader: code == LEADER,
            gap_imputed: own(&of, &l.gap).is_none(),
            schooling_imputed: own(&of, &l.schooling).is_none(),
        });
    }
    if out.iter().filter(|r| r.leader).count() != 1 {
        return Ok(None);
    }
    let count = |f: fn(&Row) -> bool| out.iter().filter(|r| f(r)).count();
    let report = format!(
        "catch-up: productivity over the United States' of {} countries, {} by income (log {level:.3} + {slope:.3} log GDP per person) or a donor's; human capital, {} a donor's",
        out.len(),
        count(|r| r.gap_imputed),
        count(|r| r.schooling_imputed),
    );
    Ok(Some((out, report)))
}

/// The columns of [`TABLE`].
pub fn columns(rows: &[Row]) -> Vec<(String, ArrayRef)> {
    let number = |f: fn(&Row) -> f64| {
        Arc::new(Float64Array::from_iter_values(rows.iter().map(f))) as ArrayRef
    };
    let flag = |f: fn(&Row) -> bool| {
        Arc::new(BooleanArray::from(rows.iter().map(f).collect::<Vec<_>>())) as ArrayRef
    };
    let country = Arc::new(UInt32Array::from_iter_values(0..rows.len() as u32));
    vec![
        ("country".into(), country as ArrayRef),
        ("gap".into(), number(|r| r.gap)),
        ("schooling".into(), number(|r| r.schooling)),
        ("leader".into(), flag(|r| r.leader)),
        ("gap_imputed".into(), flag(|r| r.gap_imputed)),
        ("schooling_imputed".into(), flag(|r| r.schooling_imputed)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pwt() -> BTreeMap<&'static str, BTreeMap<String, ByYear>> {
        let of = |x: &[(&str, f64)]| {
            let year = |v: f64| ByYear::from([(2000, v)]);
            x.iter().map(|(e, v)| ((*e).to_owned(), year(*v))).collect()
        };
        BTreeMap::from([
            // productivity is the square root of GDP per person over the leader's
            ("ctfp", of(&[("USA", 1.0), ("AAA", 0.5), ("BBB", 0.25)])),
            ("hc", of(&[("USA", 3.0), ("AAA", 1.5), ("CCC", 2.0)])),
            (
                "rgdpna",
                of(&[("USA", 160.0), ("AAA", 5.0), ("BBB", 1.0), ("CCC", 18.0)]),
            ),
            (
                "pop",
                of(&[("USA", 10.0), ("AAA", 1.25), ("BBB", 1.0), ("CCC", 18.0)]),
            ),
        ])
    }

    /// An economy without a productivity of its own takes that of its income.
    #[test]
    fn productivity_follows_from_income() {
        let l = levels(&pwt(), 2000).unwrap();
        assert_eq!(l.gap["USA"], 0.0);
        assert!((l.schooling["CCC"] - libm::log(2.0 / 3.0)).abs() < 1e-12);
        let [level, slope] = by_income(&l, "").unwrap();
        assert!(level.abs() < 1e-12 && (slope - 0.5).abs() < 1e-12);
        assert!(!l.gap.contains_key("CCC"));
        assert_eq!(levels(&pwt(), 1999), None);
    }
}
