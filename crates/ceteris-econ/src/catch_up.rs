//! Poorer countries catch up (RFC 0691, `section.catch_up`): a country's productivity gains on the United States' by P328 a
//! year for each log unit that it is behind, and by P329 for each log unit that its people's schooling is ahead of theirs. The
//! drift of ADR 0103, the trend of the years before the origin, says less than this rule and gives way to it.

use ceteris_core::real::Real;
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

use crate::inputs::N_EDU;
use crate::world::EconWorld;

/// P328, productivity gained on the United States' a year per log unit of the gap: least squares on the changes over 20 years
/// from 1960, 1965, ..., 1980 of the economies of PWT 11 (`catch_up_backtest.rs`).
pub const SPEED: f64 = 0.0126;

/// P329, the same per log unit of human capital over the United States'.
pub const SCHOOLING: f64 = 0.0182;

/// Log pay of the pack's levels of education over no schooling: 4.5, 12 and 15.5 years at the returns of Caselli (2005), 13.4% a
/// year to the fourth, 10.1% to the eighth and 6.8% after, as in PWT's index of human capital.
const PAY: [f64; N_EDU] = [0.587, 1.212, 1.45];

/// Marks the section in a snapshot.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F54;

/// Where the countries stand against the United States at the origin, in logs: the pack's `econ_catch_up`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Start {
    /// Total factor productivity.
    pub gap: Vec<f64>,
    /// Human capital per person.
    pub schooling: Vec<f64>,
    /// The United States.
    pub leader: usize,
}

/// How far each country has caught up.
#[derive(Clone, Debug, PartialEq)]
pub struct CatchUp {
    /// Productivity over the United States', in logs.
    pub gap: Vec<f64>,
    /// Human capital over the United States' less what [`human_capital`] makes of it, in logs.
    schooling: Vec<f64>,
    leader: usize,
    /// The part of labour in what the country makes.
    labour: Vec<f64>,
    /// Log of what a worker makes over what they would without catching up, once capital has kept pace.
    pub level: Vec<f64>,
    /// Whether the first month, which is the opening's, has gone by.
    begun: bool,
}

impl CatchUp {
    /// Catching up from `start` on, the part of labour being `labour` and the people's schooling `people` ([`human_capital`]).
    pub fn new(start: &Start, labour: Vec<f64>, people: &[f64]) -> Self {
        let left = |(s, h): (&f64, &f64)| s - (h - people[start.leader]);
        Self {
            gap: start.gap.clone(),
            schooling: start.schooling.iter().zip(people).map(left).collect(),
            leader: start.leader,
            level: vec![0.0; labour.len()],
            labour,
            begun: false,
        }
    }

    /// What country `c` gains a year in what a worker makes, its people's schooling being `people`: its gain in productivity over
    /// the part of labour, as capital keeps pace (Solow 1956).
    pub fn yearly(&self, c: usize, people: &[f64]) -> f64 {
        let schooling = self.schooling[c] + people[c] - people[self.leader];
        (SCHOOLING * schooling - SPEED * self.gap[c]) / self.labour[c]
    }

    /// A month on. Returns the factors by which what a worker makes grew, 1 in the first.
    pub fn step(&mut self, people: &[f64]) -> Vec<f64> {
        if !self.begun {
            self.begun = true;
            return vec![1.0; self.gap.len()];
        }
        (0..self.gap.len())
            .map(|c| {
                let gained = self.yearly(c, people) / 12.0;
                self.gap[c] += gained * self.labour[c];
                self.level[c] += gained;
                libm::exp(gained)
            })
            .collect()
    }

    /// Writes the snapshot section.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        for v in [&self.gap, &self.schooling, &self.labour, &self.level] {
            e.f64s(v);
        }
        e.u32(self.leader as u32);
        e.bools(&[self.begun]);
    }

    /// Reads the section `encode` writes, of `n` countries.
    pub fn decode(d: &mut Decoder, n: usize) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("catch-up tag".into()));
        }
        let (gap, schooling, labour, level) = (d.f64s()?, d.f64s()?, d.f64s()?, d.f64s()?);
        let (leader, begun) = (d.u32()? as usize, d.bools()?);
        let fits = |v: &[f64]| v.len() == n && v.iter().all(|x| x.is_finite());
        let all = [&gap, &schooling, &labour, &level];
        match begun[..] {
            [begun]
                if leader < n && all.iter().all(|v| fits(v)) && labour.iter().all(|&s| s > 0.0) =>
            {
                Ok(Self {
                    gap,
                    schooling,
                    leader,
                    labour,
                    level,
                    begun,
                })
            }
            _ => Err(DecodeError("catch-up does not fit".into())),
        }
    }
}

/// Each country's human capital per person, in logs, from its people by level of education.
pub fn human_capital(people: &[[f64; N_EDU]]) -> Vec<f64> {
    people
        .iter()
        .map(|n| {
            let paid: f64 = n.iter().zip(PAY).map(|(n, w)| n * libm::exp(w)).sum();
            libm::log(paid / n.iter().sum::<f64>())
        })
        .collect()
}

impl<T: Real> EconWorld<T> {
    /// Each country's people by level of education.
    pub(crate) fn schooling(&self) -> Vec<[f64; N_EDU]> {
        let inp = &*self.inputs;
        let mut out = vec![[0.0; N_EDU]; inp.n_countries()];
        for ((&i, &edu), n) in
            (inp.pops.province.iter().zip(&inp.pops.edu)).zip(&self.people.population)
        {
            out[inp.country_of(i as usize)][usize::from(edu)] += n;
        }
        out
    }

    /// Log of what a worker makes in country `c` over what they made at the opening, by the world's growth, the country's
    /// catching up and the sectors it works in.
    pub(crate) fn grown(&self, c: usize) -> f64 {
        self.growth.map_or(0.0, |g| g.level)
            + self.catch_up.as_ref().map_or(0.0, |x| x.level[c])
            + self.sector_growth.as_ref().map_or(0.0, |x| x.mix[c])
    }

    /// The same in what it buys of the people's basket (ADR 1301).
    pub(crate) fn grown_in_goods(&self, c: usize) -> f64 {
        self.grown(c) - self.sector_growth.as_ref().map_or(0.0, |x| x.dearer[c])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Twenty years on, a country at a third of the leader's productivity with schooling at 60% has gained what the rule says,
    /// and in the long run it stops where the two terms meet.
    #[test]
    fn a_country_gains_by_its_gap_and_its_schooling() {
        let start = Start {
            gap: vec![0.0, libm::log(0.3)],
            schooling: vec![0.0, libm::log(0.6)],
            leader: 0,
        };
        let people = [0.9, 0.7];
        let mut c = CatchUp::new(&start, vec![0.6, 0.5], &people);
        assert_eq!(c.step(&people), [1.0, 1.0]);
        for _ in 0..240 {
            c.step(&people);
        }
        let end = SCHOOLING * start.schooling[1] / SPEED;
        let after = |years: f64| end + (start.gap[1] - end) * libm::exp(-SPEED * years);
        assert!((c.gap[1] - after(20.0)).abs() < 1e-4, "{}", c.gap[1]);
        assert!((c.level[1] - (c.gap[1] - start.gap[1]) / 0.5).abs() < 1e-12);
        assert_eq!((c.gap[0], c.level[0]), (0.0, 0.0));
        // better schooled people gain more
        let slow = c.yearly(1, &people);
        assert!((c.yearly(1, &[0.9, 0.8]) - slow - 0.1 * SCHOOLING / 0.5).abs() < 1e-12);
    }

    #[test]
    fn schooling_pays() {
        let h = human_capital(&[[1.0, 0.0, 0.0], [0.0, 0.0, 2.0], [1.0, 1.0, 1.0]]);
        assert!((h[0] - PAY[0]).abs() < 1e-12 && (h[1] - PAY[2]).abs() < 1e-12);
        assert!(h[0] < h[2] && h[2] < h[1]);
    }
}
