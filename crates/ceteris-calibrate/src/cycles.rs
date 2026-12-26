//! Cycles of real credit and house prices by country against the data (RFC 0616, DESIGN 9.14): how often, how long and how
//! far they fall. The record is Claessens, Kose and Terrones's (2011) for 21 rich countries from 1960 to 2007.

use ceteris_econ::systems::price_levels;
use ceteris_econ::world::EconWorld;

use crate::crises::{house_prices, loans};

/// Quarters on each side that a turning point stands out from.
const WINDOW: usize = 2;
/// The least quarters from a peak to a trough or back.
const PHASE: usize = 2;
/// The least quarters from a peak to the next.
const CYCLE: usize = 5;

/// The downturns of a series over many countries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Downturns {
    /// Part of the time spent in one.
    pub time: f64,
    /// Mean quarters from peak to trough.
    pub quarters: f64,
    /// Median fall from peak to trough, a part of the peak.
    pub fall: f64,
}

/// Real bank credit to the private sector (Claessens, Kose and Terrones 2011, Tables 1 and 4; 114 downturns).
pub const CREDIT: Downturns = Downturns {
    time: 0.30,
    quarters: 5.50,
    fall: 0.0403,
};

/// Real house prices (the same; 114 downturns).
pub const HOMES: Downturns = Downturns {
    time: 0.41,
    quarters: 8.47,
    fall: 0.0599,
};

/// Reads a run quarter by quarter.
#[derive(Clone, Debug, Default)]
pub struct Paths {
    months: usize,
    /// Per country, each quarter: log real credit.
    pub credit: Vec<Vec<f64>>,
    /// Per country, each quarter: log real house price.
    pub homes: Vec<Vec<f64>>,
}

impl Paths {
    /// Reads the month that `w` has just finished, where it ends a quarter.
    pub fn month(&mut self, w: &EconWorld) {
        self.months += 1;
        if !self.months.is_multiple_of(3) {
            return;
        }
        let (level, loans, price) = (price_levels(w), loans(w), house_prices(w));
        self.credit.resize(level.len(), Vec::new());
        self.homes.resize(level.len(), Vec::new());
        for (c, level) in level.iter().enumerate() {
            self.credit[c].push(libm::log(loans[c][0] / level));
            self.homes[c].push(libm::log(price[c]));
        }
    }
}

/// The peaks and troughs of `y`, logs by quarter, as Harding and Pagan (2002) date them: a peak is the highest of the
/// [`WINDOW`] quarters on each side, peaks and troughs alternate, a phase lasts at least [`PHASE`] quarters and a cycle
/// [`CYCLE`]. `true` marks a peak.
fn turns(y: &[f64]) -> Vec<(usize, bool)> {
    let mut out: Vec<(usize, bool)> = Vec::new();
    for t in WINDOW..y.len().saturating_sub(WINDOW) {
        let near = || (t - WINDOW..=t + WINDOW).filter(|&s| s != t);
        let peak = near().all(|s| y[s] < y[t]);
        if !peak && !near().all(|s| y[s] > y[t]) {
            continue;
        }
        match out.last().copied() {
            // of two peaks in a row the higher stands, of two troughs the lower
            Some((s, was)) if was == peak => {
                if (y[t] > y[s]) == peak {
                    *out.last_mut().expect("one") = (t, peak);
                }
            }
            _ => out.push((t, peak)),
        }
    }
    // the shallowest phase of what is too short goes first
    while let Some(k) = shortest(&out, y) {
        out.drain(k..k + 2);
    }
    out
}

/// Of the phases that are too short, or lie in a cycle that is, the start of the shallowest.
fn shortest(turns: &[(usize, bool)], y: &[f64]) -> Option<usize> {
    let short = |k: usize| {
        let length = |j: usize| turns[k + j].0 - turns[k].0;
        length(1) < PHASE || (k + 2 < turns.len() && length(2) < CYCLE)
    };
    let depth = |k: usize| (y[turns[k + 1].0] - y[turns[k].0]).abs();
    (0..turns.len().saturating_sub(1))
        .filter(|&k| short(k))
        .flat_map(|k| [k, k + 1])
        .filter(|&k| k + 1 < turns.len())
        .min_by(|&a, &b| depth(a).total_cmp(&depth(b)))
}

/// The downturns in `series`, one for each country, logs by quarter; `None` without one. A downturn that has not ended
/// counts for the time alone.
pub fn downturns(series: &[Vec<f64>]) -> Option<Downturns> {
    let (mut time, mut all, mut lengths, mut falls) = (0, 0, Vec::new(), Vec::new());
    for y in series {
        all += y.len();
        let turns = turns(y);
        for (k, &(peak, _)) in turns.iter().enumerate().filter(|(_, t)| t.1) {
            let Some(&(trough, _)) = turns.get(k + 1) else {
                time += y.len() - 1 - peak;
                continue;
            };
            time += trough - peak;
            lengths.push((trough - peak) as f64);
            falls.push(1.0 - libm::exp(y[trough] - y[peak]));
        }
    }
    falls.sort_by(f64::total_cmp);
    let n = falls.len();
    (n > 0).then(|| Downturns {
        time: time as f64 / all as f64,
        quarters: lengths.iter().sum::<f64>() / n as f64,
        fall: (falls[(n - 1) / 2] + falls[n / 2]) / 2.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two cycles with one quarter of noise in the first upturn, which is no turning point.
    #[test]
    fn turning_points_are_dated_as_by_harding_and_pagan() {
        let y: Vec<f64> = [
            0.0, 1.0, 2.0, 3.0, 2.0, 1.0, 0.0, 1.0, 2.0, 1.9, 3.0, 4.0, 5.0, 4.0, 3.0, 2.0, 1.0,
            2.0, 3.0, 4.0,
        ]
        .iter()
        .map(|x| x / 100.0)
        .collect();
        let dated: Vec<usize> = turns(&y).iter().map(|t| t.0).collect();
        assert_eq!(dated, [3, 6, 12, 16]);
        let d = downturns(&[y]).unwrap();
        assert!((d.quarters - 3.5).abs() < 1e-12);
        assert!((d.time - 7.0 / 20.0).abs() < 1e-12);
        assert!((d.fall - (0.03 + 0.04) / 2.0).abs() < 1e-3);
    }

    /// Of two peaks three quarters apart one counts.
    #[test]
    fn a_cycle_that_is_too_short_does_not_count() {
        let y = [0.0, 1.0, 2.0, 3.0, 2.9, 2.8, 3.5, 3.4, 3.3, 4.5, 5.0, 6.0];
        assert_eq!(turns(&y), [(6, true), (8, false)]);
        assert_eq!(downturns(&[vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]]), None);
    }
}
