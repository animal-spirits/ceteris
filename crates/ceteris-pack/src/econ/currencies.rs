//! `econ_currencies.arrow` (RFC 0413, ADR 0525): each pack country's currency periods from the
//! curated `config/currencies.toml`, dated ISO 4217 codes. One row per (country, currency
//! period): country code, currency code, from (inclusive) and to (exclusive) as ISO 8601
//! calendar dates, null where open. A country's periods are contiguous, cover [`start`] and end
//! open; the build refuses a pack country the file does not list.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use arrow_array::{ArrayRef, StringArray};

/// The curated map, compiled in so the build and its tests read the same text.
pub const CONFIG: &str = include_str!("../../config/currencies.toml");
/// The date the currency layer reads (ADR 0526): the run's start, 1 January of the origin `year`,
/// four digits like the periods' dates so the two compare as strings ([`parse`] refuses a year
/// outside 0 to 9999).
pub fn start(year: i64) -> String {
    format!("{year:04}-01-01")
}
/// The `sources.toml` id of the map's facts.
pub const SOURCE: &str = "iso-4217";
/// The table's file name.
pub const TABLE: &str = "econ_currencies.arrow";

/// One currency period of a country: `from` inclusive, `to` exclusive, `None` open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Period {
    /// ISO 4217 alphabetic code.
    pub currency: String,
    /// First day in use, ISO 8601; `None` when it started before 2000 and is not recorded.
    pub from: Option<String>,
    /// First day no longer in use, ISO 8601; `None` while in use.
    pub to: Option<String>,
}

/// Every country's periods in time order, from `text` (the format of `currencies.toml`), each
/// covering the [`start`] of the origin `year`.
pub fn parse(text: &str, year: i64) -> Result<BTreeMap<String, Vec<Period>>, String> {
    if !(0..=9999).contains(&year) {
        return Err(format!(
            "currencies: origin year {year} is outside 0 to 9999"
        ));
    }
    let start = start(year);
    let table: toml::Table = text.parse().map_err(|e| format!("currencies.toml: {e}"))?;
    let countries = table
        .get("country")
        .and_then(toml::Value::as_table)
        .ok_or("currencies.toml: no [country] table")?;
    let mut out = BTreeMap::new();
    for (country, rows) in countries {
        let fail = |m: String| format!("currencies.toml: {country}: {m}");
        if !is_code(country) {
            return Err(fail("not a three-letter upper-case code".into()));
        }
        let rows = rows
            .as_array()
            .ok_or_else(|| fail("not an array of codes".into()))?;
        let rows = rows
            .iter()
            .map(|r| Row::read(r).map_err(fail))
            .collect::<Result<Vec<_>, _>>()?;
        out.insert(country.clone(), periods(&rows, &start).map_err(fail)?);
    }
    Ok(out)
}

/// The currency of `periods` in use on `date` (an ISO 8601 calendar date), if any.
pub fn in_use<'a>(periods: &'a [Period], date: &str) -> Option<&'a str> {
    periods
        .iter()
        .find(|p| {
            p.from.as_deref().is_none_or(|f| f <= date) && p.to.as_deref().is_none_or(|t| date < t)
        })
        .map(|p| p.currency.as_str())
}

/// The table's columns for the pack's `codes`, in their order, each country's periods in time
/// order; a code `map` does not list is refused (ADR 0525).
pub fn columns(
    codes: &[String],
    map: &BTreeMap<String, Vec<Period>>,
) -> Result<Vec<(String, ArrayRef)>, String> {
    let (mut country, mut currency, mut from, mut to) = (vec![], vec![], vec![], vec![]);
    for code in codes {
        let periods = map.get(code).ok_or_else(|| {
            format!("pack country {code} is not in currencies.toml (ADR 0525): add its currencies")
        })?;
        for p in periods {
            country.push(code.clone());
            currency.push(p.currency.clone());
            from.push(p.from.clone());
            to.push(p.to.clone());
        }
    }
    let strings = |v: Vec<Option<String>>| -> ArrayRef { Arc::new(StringArray::from(v)) };
    Ok(vec![
        (
            "country".into(),
            strings(country.into_iter().map(Some).collect()),
        ),
        (
            "currency".into(),
            strings(currency.into_iter().map(Some).collect()),
        ),
        ("from".into(), strings(from)),
        ("to".into(), strings(to)),
    ])
}

/// One entry of a country's array.
struct Row {
    code: String,
    /// First day in use.
    from: Option<String>,
    /// First day no longer in use.
    to: Option<String>,
    replaced_by: Option<String>,
}

impl Row {
    fn read(v: &toml::Value) -> Result<Row, String> {
        let t = v.as_table().ok_or("an entry is not a table")?;
        for key in t.keys() {
            if !["code", "from", "to", "replaced_by", "note"].contains(&key.as_str()) {
                return Err(format!("unknown key {key}"));
            }
        }
        let text = |key: &str| -> Result<Option<&str>, String> {
            t.get(key)
                .map(|v| v.as_str().ok_or_else(|| format!("{key} is not a string")))
                .transpose()
        };
        let code = text("code")?.ok_or("an entry has no code")?;
        let replaced_by = text("replaced_by")?;
        if !is_code(code) || replaced_by.is_some_and(|c| !is_code(c)) {
            return Err(format!("{code}: not an ISO 4217 alphabetic code"));
        }
        let from = text("from")?
            .map(|d| first_day(d).ok_or_else(|| format!("{code}: from {d} is not a date")))
            .transpose()?;
        let to = text("to")?
            .map(|d| day_after(d).ok_or_else(|| format!("{code}: to {d} is not a date")))
            .transpose()?;
        if let (Some(f), Some(t)) = (&from, &to)
            && f >= t
        {
            return Err(format!("{code}: ends before it starts"));
        }
        Ok(Row {
            code: code.to_owned(),
            from,
            to,
            replaced_by: replaced_by.map(str::to_owned),
        })
    }
}

/// The periods of one country's rows: each row runs from its start to the earlier of its own
/// end and its successor's start; empty periods (a code that was a denomination from its first
/// day) are dropped. The rest must be contiguous, cover `start` and end open.
fn periods(rows: &[Row], start: &str) -> Result<Vec<Period>, String> {
    let mut seen = BTreeSet::new();
    if let Some(r) = rows.iter().find(|r| !seen.insert(r.code.as_str())) {
        return Err(format!("{} listed twice", r.code));
    }
    let mut out = Vec::new();
    for r in rows {
        let mut to = r.to.clone();
        if let Some(next) = &r.replaced_by {
            let start = rows
                .iter()
                .find(|s| &s.code == next)
                .and_then(|s| s.from.clone())
                .ok_or_else(|| format!("{}: replaced_by {next} names no dated row", r.code))?;
            if to.as_ref().is_none_or(|t| start < *t) {
                to = Some(start);
            } else if to.as_ref() != Some(&start) {
                return Err(format!("{}: ends before {next} starts", r.code));
            }
        }
        if !matches!((&r.from, &to), (Some(f), Some(t)) if f >= t) {
            out.push(Period {
                currency: r.code.clone(),
                from: r.from.clone(),
                to,
            });
        }
    }
    out.sort_by(|a, b| a.from.cmp(&b.from));
    if out.is_empty() {
        return Err("no currency".into());
    }
    if out.iter().filter(|p| p.from.is_none()).count() > 1 {
        return Err("two codes with no recorded start".into());
    }
    for w in out.windows(2) {
        if w[0].to != w[1].from {
            return Err(format!(
                "{} and {} are not contiguous: a gap or an overlap",
                w[0].currency, w[1].currency
            ));
        }
    }
    if out.last().is_some_and(|p| p.to.is_some()) {
        return Err("the last currency ends: name its successor".into());
    }
    if out[0].from.as_deref().is_some_and(|f| f > start) {
        return Err(format!("no currency on {start}"));
    }
    Ok(out)
}

fn is_code(c: &str) -> bool {
    c.len() == 3 && c.bytes().all(|b| b.is_ascii_uppercase())
}

/// A calendar date `YYYY-MM-DD` or month `YYYY-MM`, parsed and checked.
fn parse_date(d: &str) -> Option<(u32, u32, Option<u32>)> {
    let mut parts = d.split('-');
    let y = parts.next().filter(|p| p.len() == 4)?.parse().ok()?;
    let m: u32 = parts.next().filter(|p| p.len() == 2)?.parse().ok()?;
    let day = match parts.next() {
        Some(p) if p.len() == 2 => Some(p.parse().ok()?),
        Some(_) => return None,
        None => None,
    };
    if parts.next().is_some() || !(1..=12).contains(&m) {
        return None;
    }
    if day.is_some_and(|x| x < 1 || x > days_in(y, m)) {
        return None;
    }
    Some((y, m, day))
}

fn days_in(y: u32, m: u32) -> u32 {
    match m {
        4 | 6 | 9 | 11 => 30,
        2 if y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400)) => 29,
        2 => 28,
        _ => 31,
    }
}

fn date(y: u32, m: u32, d: u32) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

/// The first day of a date or month.
fn first_day(d: &str) -> Option<String> {
    let (y, m, day) = parse_date(d)?;
    Some(date(y, m, day.unwrap_or(1)))
}

/// The day after a date, or after the last day of a month: an inclusive end made exclusive.
fn day_after(d: &str) -> Option<String> {
    let (y, m, day) = parse_date(d)?;
    let day = day.unwrap_or_else(|| days_in(y, m));
    Some(if day < days_in(y, m) {
        date(y, m, day + 1)
    } else if m < 12 {
        date(y, m + 1, 1)
    } else {
        date(y + 1, 1, 1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGIN: i64 = 2000;

    fn period(currency: &str, from: Option<&str>, to: Option<&str>) -> Period {
        Period {
            currency: currency.into(),
            from: from.map(Into::into),
            to: to.map(Into::into),
        }
    }

    #[test]
    fn the_start_date_has_four_digits_and_parse_refuses_a_year_beyond_them() {
        assert_eq!(start(ORIGIN), "2000-01-01");
        assert_eq!(start(999), "0999-01-01");
        assert!(start(999).as_str() < "1000-01-01");
        assert!(parse(CONFIG, 10_000).is_err());
        assert!(parse(CONFIG, -1).is_err());
    }

    #[test]
    fn dates_take_the_first_day_and_the_day_after() {
        assert_eq!(first_day("2000-03").as_deref(), Some("2000-03-01"));
        assert_eq!(day_after("2002-03").as_deref(), Some("2002-04-01"));
        assert_eq!(day_after("2000-02").as_deref(), Some("2000-03-01"));
        assert_eq!(day_after("2000-02-28").as_deref(), Some("2000-02-29"));
        assert_eq!(day_after("1900-02-28").as_deref(), Some("1900-03-01"));
        assert_eq!(day_after("2005-12").as_deref(), Some("2006-01-01"));
        for bad in [
            "2000",
            "2000-13",
            "2001-02-29",
            "2000-1-01",
            "2000-01-01-01",
        ] {
            assert_eq!(first_day(bad), None, "{bad}");
        }
    }

    /// A legacy code ends where its successor starts, however late it was withdrawn, and a
    /// code that was a denomination from its first day leaves no period.
    #[test]
    fn a_successor_ends_its_predecessor() {
        let map = parse(
            r#"[country]
FRA = [
  { code = "FRF", to = "2002-03", replaced_by = "EUR" },
  { code = "EUR", from = "1999-01-01" },
]
KOS = [
  { code = "DEM", from = "1999-09", to = "2002-03", replaced_by = "EUR" },
  { code = "EUR", from = "1999-09" },
]
ROU = [
  { code = "ROL", to = "2005-06", replaced_by = "RON" },
  { code = "RON", from = "2005-07-01" },
]
"#,
            ORIGIN,
        )
        .unwrap();
        assert_eq!(
            map["FRA"],
            [
                period("FRF", None, Some("1999-01-01")),
                period("EUR", Some("1999-01-01"), None)
            ]
        );
        assert_eq!(map["KOS"], [period("EUR", Some("1999-09-01"), None)]);
        assert_eq!(in_use(&map["ROU"], &start(ORIGIN)), Some("ROL"));
        assert_eq!(in_use(&map["ROU"], "2005-07-01"), Some("RON"));
        assert_eq!(in_use(&map["FRA"], &start(ORIGIN)), Some("EUR"));
    }

    #[test]
    fn gaps_overlaps_and_open_ends_are_refused() {
        let refused =
            |body: &str| parse(&format!("[country]\nXXX = [{body}]\n"), ORIGIN).unwrap_err();
        assert!(refused(r#"{ code = "AAA", to = "2001-01" }"#).contains("last currency ends"));
        assert!(
            refused(r#"{ code = "AAA", to = "2001-01" }, { code = "BBB", from = "2001-03-01" }"#)
                .contains("not contiguous")
        );
        assert!(refused(r#"{ code = "AAA" }, { code = "BBB" }"#).contains("no recorded start"));
        assert!(refused(r#"{ code = "AAA", from = "2001-01" }"#).contains("no currency on"));
        assert!(
            refused(r#"{ code = "AAA", replaced_by = "BBB" }, { code = "BBB" }"#)
                .contains("names no dated row")
        );
        assert!(refused(r#"{ code = "AAA" }, { code = "AAA" }"#).contains("twice"));
        assert!(refused(r#"{ code = "aaa" }"#).contains("ISO 4217"));
        assert!(refused(r#"{ code = "AAA", sign = "A" }"#).contains("unknown key"));
    }

    /// The curated file parses, and each listed country has one currency on the start date.
    #[test]
    fn the_curated_map_holds_one_currency_per_country_on_the_start_date() {
        let map = parse(CONFIG, ORIGIN).unwrap();
        assert!(map.len() > 240);
        for (country, periods) in &map {
            assert!(in_use(periods, &start(ORIGIN)).is_some(), "{country}");
        }
        let at = |c: &str| in_use(&map[c], &start(ORIGIN)).unwrap();
        // the euro area of 1999, before Greece; the CFA zones; the redenominations of 2000
        for c in [
            "AUT", "BEL", "DEU", "ESP", "FIN", "FRA", "IRL", "ITA", "LUX", "NLD", "PRT",
        ] {
            assert_eq!(at(c), "EUR", "{c}");
        }
        assert_eq!(at("GRC"), "GRD");
        assert_eq!(at("CIV"), "XOF");
        assert_eq!(at("CMR"), "XAF");
        assert_eq!(at("BLR"), "BYR");
        assert_eq!(at("AGO"), "AOA");
        assert_eq!(at("RUS"), "RUB");
        assert_eq!(at("ECU"), "ECS");
        assert_eq!(at("TLS"), "IDR");
        assert_eq!(at("YUG"), "YUM");
        assert_eq!(at("PAN"), "USD");
        assert_eq!(in_use(&map["ECU"], "2000-03-01"), Some("USD"));
        assert_eq!(in_use(&map["GRC"], "2001-01-01"), Some("EUR"));
    }

    /// The map covers the 2005, 2010, 2019 and 2022 origins: Serbia and Montenegro's dinar in YUG
    /// at 2005, Serbia's and Montenegro's own currencies at 2010 (ADR 0816), and South Sudan's,
    /// Curacao's and Sint Maarten's at 2019 (ADR 0848).
    #[test]
    fn the_curated_map_covers_the_later_origins() {
        for year in [2005, 2010, 2019, 2022] {
            let map = parse(CONFIG, year).unwrap();
            for (country, periods) in &map {
                assert!(in_use(periods, &start(year)).is_some(), "{country} {year}");
            }
        }
        let map = parse(CONFIG, 2010).unwrap();
        assert_eq!(in_use(&map["YUG"], &start(2005)), Some("CSD"));
        assert_eq!(in_use(&map["SRB"], &start(2010)), Some("RSD"));
        assert_eq!(in_use(&map["MNE"], &start(2010)), Some("EUR"));
        assert_eq!(in_use(&map["TLS"], &start(2005)), Some("USD"));
        let map = parse(CONFIG, 2019).unwrap();
        assert_eq!(in_use(&map["SDS"], &start(2019)), Some("SSP"));
        assert_eq!(in_use(&map["SDS"], &start(2010)), Some("SDG"));
        assert_eq!(in_use(&map["CUW"], &start(2019)), Some("ANG"));
        assert_eq!(in_use(&map["SXM"], &start(2022)), Some("ANG"));
    }

    #[test]
    fn columns_refuse_an_unlisted_country() {
        let map = parse(CONFIG, ORIGIN).unwrap();
        let err = columns(&["USA".into(), "ZZZ".into()], &map).unwrap_err();
        assert!(err.contains("ZZZ"), "{err}");
        let cols = columns(&["USA".into(), "FRA".into()], &map).unwrap();
        assert_eq!(cols.len(), 4);
        assert_eq!(cols[0].1.len(), 3);
    }
}
