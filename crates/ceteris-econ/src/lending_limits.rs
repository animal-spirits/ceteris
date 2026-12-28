//! Governments limit mortgages by themselves (RFC 0660). With `section.lending_limits` on, each country takes points off
//! what its banks may lend on a home, or gives them back, at the rates at which countries did from 2000 to 2014 (Cerutti,
//! Correa, Fiorentino and Segalla 2017): more often off as credit grows faster than output, more often back as it shrinks.

use ceteris_core::entity::Kind;
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

/// Opens the section of a snapshot, which follows what households have heard.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F4C;

/// The random stream of the draws, one uniform per country and month.
pub const KIND: Kind = Kind(0x5205);

/// P297, how often in a year a country with ordinary credit growth tightens its limit.
pub const TIGHTEN: f64 = 0.075;

/// P298, how often in a year a country with a limit and ordinary credit growth loosens it.
pub const LOOSEN: f64 = 0.077;

/// P299, the rise of the log of [`TIGHTEN`], and the fall of that of [`LOOSEN`], per unit of what credit gained over
/// yearly GDP in three years: 15 points on 17% for a standard deviation (Aikman, Bridges, Kashyap and Siegert 2021), which is
/// 16 points of GDP (Mian, Sufi and Verner 2017).
pub const RESPONSE: f64 = 3.95;

/// P300, what a tightening takes off the part of a home's value that may be lent on it (Richter, Schularick and Shim 2018).
pub const TIGHTER: f64 = 0.071;

/// P301, what a loosening gives back (the same).
pub const LOOSER: f64 = 0.079;

/// The months over which credit's growth is measured.
const WINDOW: usize = 36;

/// The months of a yearly GDP.
const YEAR: usize = 12;

/// What the rule remembers (`EconWorld::lending_limits`).
#[derive(Clone, Debug, PartialEq)]
pub struct LendingLimits {
    /// Per country, its banks' loans and mortgages over its yearly GDP in each of the last 48 months, the oldest first.
    pub past: Vec<Vec<f64>>,
    /// The countries whose limit an edit has set, which the rule then leaves alone.
    pub held: Vec<bool>,
}

impl LendingLimits {
    /// `held` says of each country whether an edit has set its limit.
    pub fn new(held: Vec<bool>) -> Self {
        Self {
            past: vec![Vec::new(); held.len()],
            held,
        }
    }

    /// A month in which country `c`'s banks had lent `credit` times its yearly GDP in all.
    pub fn record(&mut self, c: usize, credit: f64) {
        let past = &mut self.past[c];
        past.push(credit);
        if past.len() > WINDOW + YEAR {
            past.remove(0);
        }
    }

    /// What country `c`'s credit gained over its yearly GDP in three years, between yearly means; 0 until it has four years of records.
    pub fn growth(&self, c: usize) -> f64 {
        let past = &self.past[c];
        if past.len() < WINDOW + YEAR {
            return 0.0;
        }
        let mean = |year: &[f64]| year.iter().sum::<f64>() / YEAR as f64;
        mean(&past[WINDOW..]) - mean(&past[..YEAR])
    }

    /// The limit of country `c` after a month with the draw `u`, from `limit`, never past `most`.
    pub fn step(&self, c: usize, limit: f64, u: f64, most: f64) -> f64 {
        if self.held[c] {
            return limit;
        }
        let pull = RESPONSE * self.growth(c);
        let month = |yearly: f64| 1.0 - libm::exp(-yearly / 12.0);
        if u < month(TIGHTEN * libm::exp(pull)) {
            (limit + TIGHTER).min(most)
        } else if u >= 1.0 - month(LOOSEN * libm::exp(-pull)) {
            (limit - LOOSER).max(0.0)
        } else {
            limit
        }
    }

    /// Writes the snapshot section.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        e.bools(&self.held);
        for past in &self.past {
            e.f64s(past);
        }
    }

    /// Reads the section `encode` writes, for `n` countries.
    pub fn decode(d: &mut Decoder, n: usize) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("lending limits tag".into()));
        }
        let held = d.bools()?;
        let past = (0..n).map(|_| d.f64s()).collect::<Result<Vec<_>, _>>()?;
        if held.len() != n || past.iter().any(|p| p.len() > WINDOW + YEAR) {
            return Err(DecodeError("lending limits length".into()));
        }
        Ok(Self { past, held })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(rise: f64) -> LendingLimits {
        let mut l = LendingLimits::new(vec![false]);
        for m in 0..WINDOW + YEAR {
            l.record(0, if m < YEAR { 0.5 } else { 0.5 + rise });
        }
        l
    }

    /// The part of evenly spread draws that move the limit to `to`, over a year.
    fn rate(l: &LendingLimits, limit: f64, to: f64) -> f64 {
        let n = 1_000_000;
        let hits = (0..n)
            .filter(|&k| {
                (l.step(0, limit, (f64::from(k) + 0.5) / f64::from(n), 0.25) - to).abs() < 1e-12
            })
            .count();
        12.0 * hits as f64 / f64::from(n)
    }

    /// Credit up by 16 points of GDP in three years nearly doubles how often a limit tightens, and halves how often it loosens.
    #[test]
    fn limits_follow_credit() {
        let (flat, boom) = (after(0.0), after(0.16));
        assert_eq!(flat.growth(0), 0.0);
        assert!((boom.growth(0) - 0.16).abs() < 1e-12);
        let up = |l| rate(l, 0.0, TIGHTER);
        let down = |l| rate(l, 0.1, 0.1 - LOOSER);
        assert!((up(&flat) - TIGHTEN).abs() < 0.001, "{}", up(&flat));
        assert!((down(&flat) - LOOSEN).abs() < 0.001);
        assert!((up(&boom) / up(&flat) - 32.0 / 17.0).abs() < 0.02);
        assert!((down(&flat) / down(&boom) - 32.0 / 17.0).abs() < 0.02);
    }

    #[test]
    fn a_limit_stays_in_its_range_and_where_an_edit_put_it() {
        let mut l = after(0.0);
        assert_eq!(l.step(0, 0.2, 0.0, 0.25), 0.25);
        assert_eq!(l.step(0, 0.05, 1.0 - 1e-9, 0.25), 0.0);
        l.held[0] = true;
        assert_eq!(l.step(0, 0.1, 0.0, 0.25), 0.1);
    }

    /// Only four years of records say how credit grew.
    #[test]
    fn a_short_record_says_nothing() {
        let mut l = LendingLimits::new(vec![false]);
        for m in 0..WINDOW + YEAR - 1 {
            l.record(0, m as f64);
        }
        assert_eq!(l.growth(0), 0.0);
        l.record(0, 60.0);
        assert!(l.growth(0) > 0.0);
        l.record(0, 60.0);
        assert_eq!(l.past[0].len(), WINDOW + YEAR);
    }
}
