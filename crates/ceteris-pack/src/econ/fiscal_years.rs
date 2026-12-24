//! Fiscal years on calendar years (RFC 0552, ADRs 0907 and 0980): `config/fiscal_years.toml` says
//! which twelve months each source's year holds for the countries that report a fiscal year, and
//! a value for calendar year t weights the two fiscal years that overlap it by their months in t.

use std::collections::BTreeMap;

use crate::read::{ByYear, WINDOW};

/// The table of fiscal years.
pub const CONFIG: &str = include_str!("../../config/fiscal_years.toml");

/// The kinds of source the table has, each with a labelling rule of its own.
pub const SOURCES: [&str; 5] = ["revenue", "accounts", "gfs", "fiscal_space", "health"];

/// How a source names a country's fiscal years.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FiscalYear {
    /// First month, 2 to 12.
    pub month: u32,
    /// Named by the year in which it begins, else by the one in which it ends.
    pub begins: bool,
    /// The last year named so; later years are calendar years.
    pub through: Option<i64>,
}

/// One source's fiscal years by economy; an economy not in it reports calendar years.
pub type Rules = BTreeMap<String, FiscalYear>;

/// A value of a calendar year.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dated {
    /// The value, in the series' own unit.
    pub value: f64,
    /// Its calendar year.
    pub year: i64,
    /// Only one of the two overlapping fiscal years has a value.
    pub single: bool,
}

/// The table by source, from `text` (the format of [`CONFIG`]).
pub fn parse(text: &str) -> Result<BTreeMap<String, Rules>, String> {
    let table: toml::Table = text.parse().map_err(|e| format!("fiscal years: {e}"))?;
    if let Some(s) = table.keys().find(|s| !SOURCES.contains(&s.as_str())) {
        return Err(format!("fiscal years: unknown source {s}"));
    }
    SOURCES
        .iter()
        .map(|source| {
            let rows = table
                .get(*source)
                .and_then(toml::Value::as_table)
                .ok_or_else(|| format!("fiscal years: no table {source}"))?;
            let rules = rows
                .iter()
                .map(|(code, row)| {
                    let fail = |m: &str| format!("fiscal years: {source}.{code}: {m}");
                    let row = row.as_table().ok_or_else(|| fail("not a table"))?;
                    if let Some(k) = row
                        .keys()
                        .find(|k| !["month", "label", "through"].contains(&k.as_str()))
                    {
                        return Err(fail(&format!("unknown key {k}")));
                    }
                    let month = row
                        .get("month")
                        .and_then(toml::Value::as_integer)
                        .and_then(|m| u32::try_from(m).ok())
                        .filter(|m| (2..=12).contains(m))
                        .ok_or_else(|| fail("month is not 2 to 12"))?;
                    let begins = match row.get("label").and_then(toml::Value::as_str) {
                        Some("begins") => true,
                        Some("ends") => false,
                        _ => return Err(fail("label is neither begins nor ends")),
                    };
                    let through = match row.get("through") {
                        None => None,
                        Some(y) => Some(
                            y.as_integer()
                                .ok_or_else(|| fail("through is not a year"))?,
                        ),
                    };
                    Ok((
                        code.clone(),
                        FiscalYear {
                            month,
                            begins,
                            through,
                        },
                    ))
                })
                .collect::<Result<_, String>>()?;
            Ok(((*source).to_owned(), rules))
        })
        .collect()
}

/// The value of calendar year `t`: with a fiscal year from month m, m - 1 twelfths of the fiscal
/// year that ends in t and the rest of the one that begins in t, or either alone. The same weights
/// put a stock at the ends of two fiscal years on 31 December t by a straight line in time.
pub fn at(rule: Option<&FiscalYear>, series: &ByYear, t: i64) -> Option<Dated> {
    let dated = |value, single| Dated {
        value,
        year: t,
        single,
    };
    let Some(f) = rule.filter(|f| f.through.is_none_or(|y| t <= y)) else {
        return series.get(&t).map(|&v| dated(v, false));
    };
    let (ends, starts) = if f.begins { (t - 1, t) } else { (t, t + 1) };
    let before = f64::from(f.month - 1) / 12.0;
    match (series.get(&ends), series.get(&starts)) {
        (Some(a), Some(b)) => Some(dated(before * a + (1.0 - before) * b, false)),
        (Some(&v), None) | (None, Some(&v)) => Some(dated(v, true)),
        (None, None) => None,
    }
}

/// The value of `year`, else of the latest year up to [`WINDOW`] before it (ADR 0892).
pub fn latest(rule: Option<&FiscalYear>, series: &ByYear, year: i64) -> Option<Dated> {
    (year - WINDOW..=year)
        .rev()
        .find_map(|t| at(rule, series, t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_parses() {
        let t = parse(CONFIG).unwrap();
        assert_eq!(
            t["revenue"]["AUS"],
            FiscalYear {
                month: 7,
                begins: true,
                through: None
            }
        );
        assert!(!t["gfs"]["AUS"].begins);
        assert_eq!(t["revenue"]["CAN"].through, Some(2000));
        let e = parse("[revenue]\nAUS = { month = 1, label = \"ends\" }\n").unwrap_err();
        assert!(e.contains("revenue.AUS: month"), "{e}");
        assert!(parse("[other]\n").unwrap_err().contains("unknown source"));
    }

    /// Australia's 2000: half of July 1999 to June 2000 and half of the next, whatever a source
    /// calls them; Canada's 2000 is a quarter of the year from April 1999.
    #[test]
    fn a_calendar_year_weights_the_fiscal_years_by_their_months() {
        let t = parse(CONFIG).unwrap();
        let begins = ByYear::from([(1999, 30.0), (2000, 32.0), (2001, 40.0)]);
        let ends = ByYear::from([(2000, 30.0), (2001, 32.0), (2002, 40.0)]);
        let value = |source: &str, code: &str, s| at(t[source].get(code), s, 2000).unwrap().value;
        assert_eq!(value("revenue", "AUS", &begins), 31.0);
        assert_eq!(value("gfs", "AUS", &ends), 31.0);
        assert_eq!(value("revenue", "CAN", &begins), 31.5);
        assert_eq!(value("revenue", "FRA", &begins), 32.0);
        // from 2001 Canada's years are calendar years
        assert_eq!(
            at(t["revenue"].get("CAN"), &begins, 2001).unwrap().value,
            40.0
        );
    }

    #[test]
    fn a_gap_takes_one_year_alone_then_an_earlier_one_never_a_later() {
        let t = parse(CONFIG).unwrap();
        let rule = t["revenue"].get("AUS");
        let one = ByYear::from([(1999, 30.0)]);
        let d = latest(rule, &one, 2000).unwrap();
        assert_eq!((d.value, d.year, d.single), (30.0, 2000, true));
        let old = ByYear::from([(1996, 28.0), (2002, 40.0)]);
        let d = latest(None, &old, 2000).unwrap();
        assert_eq!((d.value, d.year, d.single), (28.0, 1996, false));
        assert_eq!(latest(None, &ByYear::from([(1994, 1.0)]), 2000), None);
    }
}
