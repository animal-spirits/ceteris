//! Ensemble forecasts of an external model, run outside the workspace (RFC 0525 D2; #1502):
//! annual values on spec 15.4's definitions, one row per member, in a long CSV with header
//! `origin,country,variable,year,member,value`. They are scored by the model's own ensemble
//! estimators in [`crate::metrics`] (RFC 0525 D3).

use std::collections::BTreeMap;

/// The header every file starts with.
pub const HEADER: &str = "origin,country,variable,year,member,value";
/// The scorecard's origin years (spec 15.4): the rolling origins, then the sealed window's
/// (RFC 0533, ADRs 0845, 0846).
pub const ORIGINS: [u16; 6] = [2000, 2005, 2010, 2015, 2019, 2022];

/// A headline variable, in percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Variable {
    /// Growth of the calendar-year sum of real output.
    GdpGrowth,
    /// Change of the calendar-year mean price level.
    Inflation,
    /// The calendar-year mean unemployment rate.
    Unemployment,
}

impl Variable {
    /// Every variable, in key order.
    pub const ALL: [Self; 3] = [Self::GdpGrowth, Self::Inflation, Self::Unemployment];

    /// The name a file writes.
    pub fn name(self) -> &'static str {
        match self {
            Self::GdpGrowth => "gdp_growth",
            Self::Inflation => "inflation",
            Self::Unemployment => "unemployment",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s {
            "gdp_growth" => Some(Self::GdpGrowth),
            "inflation" => Some(Self::Inflation),
            "unemployment" => Some(Self::Unemployment),
            _ => None,
        }
    }
}

/// One forecast: an origin, a country by ISO3 code, a variable and a calendar year.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key {
    /// The origin year; the run starts at its first quarter.
    pub origin: u16,
    /// ISO3 code.
    pub country: String,
    /// The variable forecast.
    pub variable: Variable,
    /// The calendar year forecast.
    pub year: u16,
}

/// A parsed file: every forecast with the same number of members.
#[derive(Clone, Debug, PartialEq)]
pub struct Ensembles {
    k: usize,
    forecasts: BTreeMap<Key, Vec<f64>>,
}

impl Ensembles {
    /// Members per forecast.
    pub fn k(&self) -> usize {
        self.k
    }

    /// The members of `key` in member order, which is seed order for batch means.
    pub fn members(&self, key: &Key) -> Option<&[f64]> {
        self.forecasts.get(key).map(Vec::as_slice)
    }

    /// Every forecast, in key order.
    pub fn keys(&self) -> impl Iterator<Item = &Key> {
        self.forecasts.keys()
    }
}

fn field<T: std::str::FromStr>(s: &str, what: &str, line: usize) -> Result<T, String> {
    s.parse()
        .map_err(|_| format!("line {line}: {what} {s:?} is not valid"))
}

/// Parses a file, refusing a wrong header, an origin outside [`ORIGINS`], a country that is not
/// three capital letters, a year before its origin, a non-finite value, a repeated row, members
/// other than 1 to K with K at least 2 and the same in every forecast, and years of one origin,
/// country and variable that do not run from the origin without a gap.
pub fn parse(text: &str) -> Result<Ensembles, String> {
    let mut lines = text.lines().enumerate();
    match lines.next() {
        Some((_, h)) if h.trim_end_matches('\r') == HEADER => {}
        _ => return Err(format!("header is not {HEADER:?}")),
    }
    let mut rows: BTreeMap<Key, BTreeMap<usize, f64>> = BTreeMap::new();
    for (i, raw) in lines {
        let line = i + 1;
        let raw = raw.trim_end_matches('\r');
        if raw.is_empty() {
            continue;
        }
        let f: Vec<&str> = raw.split(',').collect();
        let [origin, country, variable, year, member, value] = f[..] else {
            return Err(format!("line {line}: {} fields, not 6", f.len()));
        };
        let origin: u16 = field(origin, "origin", line)?;
        if !ORIGINS.contains(&origin) {
            return Err(format!(
                "line {line}: origin {origin} is not a scorecard origin"
            ));
        }
        if country.len() != 3 || !country.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err(format!(
                "line {line}: country {country:?} is not an ISO3 code"
            ));
        }
        let variable = Variable::parse(variable)
            .ok_or_else(|| format!("line {line}: unknown variable {variable:?}"))?;
        let year: u16 = field(year, "year", line)?;
        if year < origin {
            return Err(format!(
                "line {line}: year {year} is before origin {origin}"
            ));
        }
        let member: usize = field(member, "member", line)?;
        if member == 0 {
            return Err(format!("line {line}: members start at 1"));
        }
        let value: f64 = field(value, "value", line)?;
        if !value.is_finite() {
            return Err(format!("line {line}: value {value} is not finite"));
        }
        let key = Key {
            origin,
            country: country.to_owned(),
            variable,
            year,
        };
        if rows.entry(key).or_default().insert(member, value).is_some() {
            return Err(format!(
                "line {line}: repeats member {member} of its forecast"
            ));
        }
    }
    let k = rows.values().next().map_or(0, BTreeMap::len);
    if k < 2 {
        return Err("a forecast needs at least two members".to_owned());
    }
    let mut forecasts = BTreeMap::new();
    let mut next_year: BTreeMap<(u16, String, Variable), u16> = BTreeMap::new();
    for (key, members) in rows {
        if members.len() != k || members.keys().last() != Some(&k) {
            return Err(format!("{key:?}: members are not 1 to {k}"));
        }
        let expected = next_year
            .entry((key.origin, key.country.clone(), key.variable))
            .or_insert(key.origin);
        if key.year != *expected {
            return Err(format!("{key:?}: expected year {expected}"));
        }
        *expected += 1;
        forecasts.insert(key, members.into_values().collect());
    }
    Ok(Ensembles { k, forecasts })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(rows: &[&str]) -> String {
        std::iter::once(HEADER)
            .chain(rows.iter().copied())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn key(year: u16) -> Key {
        Key {
            origin: 2010,
            country: "AUT".to_owned(),
            variable: Variable::GdpGrowth,
            year,
        }
    }

    #[test]
    fn members_come_back_in_member_order() {
        let e = parse(&file(&[
            "2010,AUT,gdp_growth,2010,2,1.5",
            "2010,AUT,gdp_growth,2010,1,2.5",
            "2010,AUT,gdp_growth,2011,1,0.5",
            "2010,AUT,gdp_growth,2011,2,-0.5",
            "2010,ITA,inflation,2010,1,1.0",
            "2010,ITA,inflation,2010,2,2.0",
        ]))
        .unwrap();
        assert_eq!(e.k(), 2);
        assert_eq!(e.members(&key(2010)), Some(&[2.5, 1.5][..]));
        assert_eq!(e.members(&key(2011)), Some(&[0.5, -0.5][..]));
        assert_eq!(e.keys().count(), 3);
    }

    #[test]
    fn the_sealed_window_origins_are_scorecard_origins() {
        let rows = |o: u16| {
            file(&[
                &format!("{o},AUT,gdp_growth,{o},1,1.0"),
                &format!("{o},AUT,gdp_growth,{o},2,2.0"),
            ])
        };
        assert!(parse(&rows(2019)).is_ok());
        assert!(parse(&rows(2022)).is_ok());
        assert!(parse(&rows(2020)).is_err());
    }

    #[test]
    fn refuses_bad_files() {
        let bad = [
            file(&[]).replace("value", "v"),
            file(&["2010,AUT,gdp_growth,2010,1,1.0"]),
            file(&[
                "2011,AUT,gdp_growth,2011,1,1.0",
                "2011,AUT,gdp_growth,2011,2,1.0",
            ]),
            file(&[
                "2010,aut,gdp_growth,2010,1,1.0",
                "2010,aut,gdp_growth,2010,2,1.0",
            ]),
            file(&["2010,AUT,gdp,2010,1,1.0", "2010,AUT,gdp,2010,2,1.0"]),
            file(&[
                "2010,AUT,gdp_growth,2009,1,1.0",
                "2010,AUT,gdp_growth,2009,2,1.0",
            ]),
            file(&[
                "2010,AUT,gdp_growth,2010,0,1.0",
                "2010,AUT,gdp_growth,2010,1,1.0",
            ]),
            file(&[
                "2010,AUT,gdp_growth,2010,1,NaN",
                "2010,AUT,gdp_growth,2010,2,1.0",
            ]),
            file(&[
                "2010,AUT,gdp_growth,2010,1,1.0",
                "2010,AUT,gdp_growth,2010,1,2.0",
            ]),
            file(&[
                "2010,AUT,gdp_growth,2010,1,1.0",
                "2010,AUT,gdp_growth,2010,3,1.0",
            ]),
            file(&[
                "2010,AUT,gdp_growth,2010,1,1.0",
                "2010,AUT,gdp_growth,2010,2,1.0",
                "2010,AUT,gdp_growth,2011,1,1.0",
            ]),
            file(&[
                "2010,AUT,gdp_growth,2011,1,1.0",
                "2010,AUT,gdp_growth,2011,2,1.0",
            ]),
            file(&[
                "2010,AUT,gdp_growth,2010,1,1.0,x",
                "2010,AUT,gdp_growth,2010,2,1.0",
            ]),
        ];
        for (i, f) in bad.iter().enumerate() {
            assert!(parse(f).is_err(), "case {i} parsed");
        }
    }
}
