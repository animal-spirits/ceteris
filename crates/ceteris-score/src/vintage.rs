//! Real-time vintages (ADR 0052, as amended by RFC 0390): every release of a series, so a run from
//! an origin reads only what was published by then, and outcomes are scored against the first
//! release, with the latest reported beside it.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::Path;

use crate::sealed::{SealedGate, admit};

/// A calendar date; orders by year, month, day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub y: i32,
    pub m: u8,
    pub d: u8,
}

impl Date {
    pub const fn new(y: i32, m: u8, d: u8) -> Self {
        Self { y, m, d }
    }

    /// Tick 0 of a run from origin year `y`: 1 January.
    pub const fn origin(y: i32) -> Self {
        Self::new(y, 1, 1)
    }

    /// Parses `YYYY-MM-DD`.
    pub fn parse(s: &str) -> Result<Self, String> {
        let bad = || format!("date '{s}' is not YYYY-MM-DD");
        let mut it = s.split('-');
        let (Some(y), Some(m), Some(d), None) = (it.next(), it.next(), it.next(), it.next()) else {
            return Err(bad());
        };
        if y.len() != 4 || m.len() != 2 || d.len() != 2 {
            return Err(bad());
        }
        let date = Self::new(
            y.parse().map_err(|_| bad())?,
            m.parse().map_err(|_| bad())?,
            d.parse().map_err(|_| bad())?,
        );
        let leap = date.y % 4 == 0 && (date.y % 100 != 0 || date.y % 400 == 0);
        let days = match date.m {
            2 if leap => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        if !(1..=12).contains(&date.m) || !(1..=days).contains(&date.d) {
            return Err(bad());
        }
        Ok(date)
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.y, self.m, self.d)
    }
}

/// One published value of one period of a series.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Release {
    pub released: Date,
    pub value: f64,
}

/// Every release of every period of one series (a country and variable), periods by year.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vintages {
    periods: BTreeMap<i32, Vec<Release>>,
}

/// What a forecast of one period is scored against (RFC 0390): the first release, with the latest
/// reported beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outcome {
    pub first: Release,
    pub latest: Release,
}

impl Vintages {
    /// Reads one series from a CSV with header `period,released,value`, `released` as
    /// `YYYY-MM-DD`.
    pub fn read_csv(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut lines = text.lines();
        if lines.next().map(str::trim) != Some("period,released,value") {
            return Err(format!(
                "{}: header must be period,released,value",
                path.display()
            ));
        }
        // releases by period and date, each kept once; the vectors are built in date order at
        // the end rather than by inserting into a sorted vector line by line
        let mut read: BTreeMap<i32, BTreeMap<Date, f64>> = BTreeMap::new();
        for (n, line) in lines.enumerate().filter(|(_, l)| !l.trim().is_empty()) {
            let at = |e: String| format!("{} line {}: {e}", path.display(), n + 2);
            let f: Vec<&str> = line.split(',').map(str::trim).collect();
            let [period, released, value] = f[..] else {
                return Err(at(format!("expected 3 fields, got {}", f.len())));
            };
            let period = period.parse().map_err(|e| at(format!("period: {e}")))?;
            let released = Date::parse(released).map_err(at)?;
            let value: f64 = value.parse().map_err(|e| at(format!("value: {e}")))?;
            if !value.is_finite() {
                return Err(at("value is not finite".into()));
            }
            if read
                .entry(period)
                .or_default()
                .insert(released, value)
                .is_some()
            {
                return Err(at(format!("period {period}: two releases on {released}")));
            }
        }
        let periods = read
            .into_iter()
            .map(|(p, list)| {
                let list = list
                    .into_iter()
                    .map(|(released, value)| Release { released, value })
                    .collect();
                (p, list)
            })
            .collect();
        Ok(Self { periods })
    }

    /// Records a release; releases of a period are kept in release order. Two releases of one
    /// period on one date are refused: the source would be ambiguous.
    pub fn insert(&mut self, period: i32, release: Release) -> Result<(), String> {
        let list = self.periods.entry(period).or_default();
        match list.binary_search_by(|r| r.released.cmp(&release.released)) {
            Ok(_) => Err(format!(
                "period {period}: two releases on {}",
                release.released
            )),
            Err(i) => {
                list.insert(i, release);
                Ok(())
            }
        }
    }

    /// The data a run from `origin` may read: each period's last release on or before `origin`;
    /// a period not yet published is absent. A sealed period is refused without the gate.
    pub fn as_of(
        &self,
        origin: Date,
        gate: Option<&SealedGate>,
    ) -> Result<BTreeMap<i32, Release>, String> {
        let mut out = BTreeMap::new();
        for (p, list) in &self.periods {
            if let Some(r) = list.iter().rev().find(|r| r.released <= origin) {
                admit(*p, gate)?;
                out.insert(*p, *r);
            }
        }
        Ok(out)
    }

    /// The outcome of `period`; `None` if never released. A sealed period is refused without the
    /// gate.
    pub fn outcome(
        &self,
        period: i32,
        gate: Option<&SealedGate>,
    ) -> Result<Option<Outcome>, String> {
        admit(period, gate)?;
        Ok(self.periods.get(&period).and_then(|l| {
            Some(Outcome {
                first: *l.first()?,
                latest: *l.last()?,
            })
        }))
    }
}
