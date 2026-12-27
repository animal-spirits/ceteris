//! The out-of-sample scorecard (spec 15.4; PREREGISTRATION.md sections 1, 2 and 4; #1486): the
//! model's ensemble forecasts of the headline variables against the first release of their
//! outcome, each country's and variable's outcome a held-out file opened through the register.
//! Report-only until P9 (RFC 0314 D3): a miss is a row.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::path::Path;

use crate::benchmark;
use crate::external::{Ensembles, Key, Variable};
use crate::heldout::{Class, Register, open};
use crate::metrics;
use crate::report::{Report, Row};
use crate::sealed::{SEALED, SealedGate};
use crate::vintage::{Date, Release, Vintages};

/// The selection window S, on which every pass rule of section 4 is judged.
pub const SELECTION: RangeInclusive<i32> = 2011..=2018;
/// Forecast horizons in years, the origin year being horizon 1.
pub const HORIZONS: RangeInclusive<u16> = 1..=3;
/// The central band whose coverage is scored.
pub const LEVEL: f64 = 0.9;
/// The pooled coverage pass band of section 4.
pub const COVERAGE: RangeInclusive<f64> = 0.80..=0.97;

/// The held-out file of a country's and variable's outcome.
pub fn target_name(country: &str, variable: Variable) -> String {
    format!("{country}_{}.csv", variable.name())
}

/// The forecast's horizon: the origin year is horizon 1.
pub fn horizon(key: &Key) -> u16 {
    key.year - key.origin + 1
}

/// One scored forecast.
struct Scored {
    covered: bool,
    crps_first: f64,
    crps_latest: f64,
    pit: f64,
    /// CRPS over the AR(1) benchmark's, at horizon 1.
    relative: Option<f64>,
}

#[derive(Default)]
struct Cell {
    scored: Vec<Scored>,
    class: Option<Class>,
}

/// Scores `ens` against the outcomes of `source` in `register`, opened from `cache`; Z only
/// under `gate`.
pub fn scorecard(
    ens: &Ensembles,
    register: &Register,
    cache: &Path,
    source: &str,
    gate: Option<&SealedGate>,
) -> Report {
    let mut misses = Vec::new();
    let mut cells: BTreeMap<(&'static str, Variable), Cell> = BTreeMap::new();
    let mut series: BTreeMap<(&str, Variable), Vec<&Key>> = BTreeMap::new();
    for key in ens.keys() {
        series
            .entry((key.country.as_str(), key.variable))
            .or_default()
            .push(key);
    }
    let miss = |metric: String, tolerance: &str, value: String, class| Row {
        source: source.to_owned(),
        class,
        metric,
        tolerance: tolerance.to_owned(),
        value,
        pass: false,
    };
    for ((country, variable), keys) in series {
        let name = target_name(country, variable);
        let opened = register
            .target(source, &name)
            .and_then(|t| Ok((open(&t, cache)?, t.class)))
            .map_err(|e| e.to_string())
            .and_then(|(path, class)| Ok((Vintages::read_csv(&path)?, class)));
        let (vintages, class) = match opened {
            Ok(v) => v,
            Err(e) => {
                misses.push(miss(
                    format!("{country} {}: target {name}", variable.name()),
                    "opens",
                    e,
                    None,
                ));
                continue;
            }
        };
        for key in keys {
            let year = i32::from(key.year);
            let window = if SELECTION.contains(&year) {
                "S"
            } else if SEALED.contains(&year) && gate.is_some() {
                "Z"
            } else {
                continue;
            };
            if !HORIZONS.contains(&horizon(key)) {
                continue;
            }
            let label = format!(
                "{country} {} {year} (origin {})",
                variable.name(),
                key.origin
            );
            let outcome = match vintages.outcome(year, gate) {
                Ok(Some(o)) => o,
                Ok(None) => {
                    misses.push(miss(label, "released", "no release".into(), class));
                    continue;
                }
                Err(e) => {
                    misses.push(miss(label, "released", e, class));
                    continue;
                }
            };
            let members = ens.members(key).expect("a listed key");
            let (y, latest) = (outcome.first.value, outcome.latest.value);
            let (lower, upper) = metrics::central_interval(members, LEVEL);
            let crps_first = metrics::crps(members, y);
            let relative = if horizon(key) == 1 {
                let fit = vintages
                    .as_of(Date::origin(i32::from(key.origin)), gate)
                    .and_then(|known| {
                        let (last, history) = annual_history(&known)?;
                        // from the last period the origin may read to the outcome year
                        let h = usize::try_from(year - last)
                            .ok()
                            .filter(|&h| h >= 1)
                            .ok_or_else(|| {
                                format!("the vintage of origin {} reads period {last}", key.origin)
                            })?;
                        benchmark::ar1(&history, h)
                    });
                match fit {
                    Ok(ar1) => Some(crps_first / ar1.crps(y)),
                    Err(e) => {
                        misses.push(miss(format!("{label}: AR(1) benchmark"), "fits", e, class));
                        None
                    }
                }
            } else {
                None
            };
            let cell = cells.entry((window, variable)).or_default();
            cell.class = class;
            cell.scored.push(Scored {
                covered: lower <= y && y <= upper,
                crps_first,
                crps_latest: metrics::crps(members, latest),
                pit: metrics::pit(members, y),
                relative,
            });
        }
    }
    let mut rows = Vec::new();
    for ((window, variable), cell) in &cells {
        rows.extend(summary(source, window, *variable, cell));
    }
    rows.extend(misses);
    Report { rows }
}

/// The run of consecutive periods that ends at the last period of `known`, with that period: an
/// AR(1) steps one year at a time, so a gap ends the history it is fitted on.
fn annual_history(known: &BTreeMap<i32, Release>) -> Result<(i32, Vec<f64>), String> {
    let (&last, _) = known
        .last_key_value()
        .ok_or("no period released by the origin")?;
    let mut history: Vec<f64> = known
        .range(..=last)
        .rev()
        .zip(0..)
        .take_while(|((p, _), k)| **p == last - k)
        .map(|((_, r), _)| r.value)
        .collect();
    history.reverse();
    Ok((last, history))
}

fn mean(xs: impl Iterator<Item = f64>) -> (f64, usize) {
    let (sum, n) = xs.fold((0.0, 0), |(s, n), x| (s + x, n + 1));
    (sum / n as f64, n)
}

fn median(mut xs: Vec<f64>) -> f64 {
    xs.sort_by(f64::total_cmp);
    let n = xs.len();
    if n % 2 == 1 {
        xs[n / 2]
    } else {
        0.5 * (xs[n / 2 - 1] + xs[n / 2])
    }
}

fn summary(source: &str, window: &str, variable: Variable, cell: &Cell) -> Vec<Row> {
    let row = |metric: &str, tolerance: &str, value: String, pass: bool| Row {
        source: source.to_owned(),
        class: cell.class,
        metric: format!("{window} {}: {metric}", variable.name()),
        tolerance: tolerance.to_owned(),
        value,
        pass,
    };
    let s = &cell.scored;
    let n = s.len();
    let p = s.iter().filter(|f| f.covered).count() as f64 / n as f64;
    let se = (p * (1.0 - p) / n as f64).sqrt();
    let mut rows = vec![row(
        "pooled coverage of the 90% band, horizons 1 to 3",
        "[0.80, 0.97]",
        format!("{p:.4} (se {se:.4}, n {n})"),
        COVERAGE.contains(&p),
    )];
    let relative: Vec<f64> = s.iter().filter_map(|f| f.relative).collect();
    if !relative.is_empty() {
        let k = relative.len();
        let m = median(relative);
        rows.push(row(
            "median CRPS over the AR(1) benchmark's, horizon 1",
            "below 1",
            format!("{m:.4} (n {k})"),
            m < 1.0,
        ));
    }
    for (metric, (v, k)) in [
        (
            "mean CRPS, first release",
            mean(s.iter().map(|f| f.crps_first)),
        ),
        (
            "mean CRPS, latest release",
            mean(s.iter().map(|f| f.crps_latest)),
        ),
        ("mean PIT", mean(s.iter().map(|f| f.pit))),
    ] {
        rows.push(row(metric, "reported", format!("{v:.4} (n {k})"), true));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(value: f64) -> Release {
        Release {
            released: Date::new(2020, 1, 1),
            value,
        }
    }

    /// A gap ends the history: only the consecutive periods before the last one are fitted on.
    #[test]
    fn annual_history_starts_after_the_last_gap() {
        let known: BTreeMap<i32, Release> = [(2005, 1.0), (2006, 2.0), (2008, 3.0), (2009, 4.0)]
            .into_iter()
            .map(|(p, v)| (p, release(v)))
            .collect();
        assert_eq!(annual_history(&known).unwrap(), (2009, vec![3.0, 4.0]));
        assert!(annual_history(&BTreeMap::new()).is_err());
    }
}
