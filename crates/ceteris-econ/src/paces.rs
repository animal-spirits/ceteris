//! Each country's own pace (RFC 0722): how much faster births and lives changed there over the ten years before the origin than
//! the rules of [`crate::births`] and [`crate::health`] have for everyone. A part of it goes on, less every year.

use crate::births::slow;
use crate::health::HALF_LIFE;
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

/// Years from the first figure of the pack's `econ_paces` to the origin.
pub const BEFORE: f64 = 10.0;

/// The part of a country's own pace of births that is left after a year.
pub const KEPT_BIRTHS: f64 = 0.9;

/// The part of a country's own pace of lives that is left after a year.
pub const KEPT_LIVES: f64 = 0.9;

/// Births per woman and life expectancy of a country, [`BEFORE`] years before the origin and at it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Before {
    /// Births per woman.
    pub births: [f64; 2],
    /// Life expectancy at birth of both sexes, years.
    pub life: [f64; 2],
}

/// Each country's own pace.
#[derive(Clone, Debug, PartialEq)]
pub struct Paces {
    /// Births per woman a year that it falls by beyond [`crate::births::PACE`].
    pub births: Vec<f64>,
    /// The log a year by which it gains on the longest-lived country beyond what closes by itself.
    pub lives: Vec<f64>,
    /// What `lives` has come to since the origin.
    pub gained: Vec<f64>,
}

/// The middle of `x`; `None` where there is none.
fn median(mut x: Vec<f64>) -> Option<f64> {
    x.sort_by(f64::total_cmp);
    (!x.is_empty()).then(|| 0.5 * (x[(x.len() - 1) / 2] + x[x.len() / 2]))
}

/// `x` over its median, 0 where there is none.
fn over_median(x: Vec<Option<f64>>) -> Vec<f64> {
    let middle = median(x.iter().flatten().copied().collect()).unwrap_or(0.0);
    x.iter().map(|x| x.map_or(0.0, |x| x - middle)).collect()
}

impl Paces {
    /// From what the pack knows of each country, `leader` the longest-lived one. A country without figures, and in births one whose
    /// families are small already, goes at the pace of all.
    pub fn open(known: &[Option<Before>], leader: usize) -> Self {
        let births = |x: &Before| {
            let part = 0.5 * (slow(x.births[0]) + slow(x.births[1]));
            (part >= 0.5).then(|| (x.births[0] - x.births[1]) / BEFORE / part)
        };
        let left = libm::exp2(-BEFORE / HALF_LIFE);
        let first = known.get(leader).copied().flatten();
        let lives = |x: &Before| {
            let behind = |y: usize| first.map(|l| libm::log(x.life[y] / l.life[y]));
            Some((behind(1)? - behind(0)? * left) / BEFORE)
        };
        let of = |f: &dyn Fn(&Before) -> Option<f64>| {
            over_median(known.iter().map(|x| x.as_ref().and_then(f)).collect())
        };
        Self {
            births: of(&births),
            lives: of(&lives),
            gained: vec![0.0; known.len()],
        }
    }

    /// A year on: the lives gain what this year's pace brings while what they gained before closes as the rest of the distance
    /// does, and both paces slow down.
    pub fn year(&mut self) {
        let left = libm::exp2(-1.0 / HALF_LIFE);
        for (gained, pace) in self.gained.iter_mut().zip(&mut self.lives) {
            *pace *= KEPT_LIVES;
            *gained = *gained * left + *pace;
        }
        for pace in &mut self.births {
            *pace *= KEPT_BIRTHS;
        }
    }

    /// Writes the snapshot section.
    pub fn encode(&self, e: &mut Encoder) {
        for x in [&self.births, &self.lives, &self.gained] {
            e.f64s(x);
        }
    }

    /// Reads the section [`Paces::encode`] writes, for `n` countries.
    pub fn decode(d: &mut Decoder, n: usize) -> Result<Self, DecodeError> {
        let mut column = || {
            let x = d.f64s()?;
            if x.len() == n && x.iter().all(|x| x.is_finite()) {
                Ok(x)
            } else {
                Err(DecodeError("paces: a column does not fit".into()))
            }
        };
        Ok(Self {
            births: column()?,
            lives: column()?,
            gained: column()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(births: [f64; 2], life: [f64; 2]) -> Option<Before> {
        Some(Before { births, life })
    }

    /// The middle country goes at the pace of all, one that fell faster and one whose lives got shorter go on from that, and one
    /// with small families or without figures has no pace of births of its own.
    #[test]
    fn a_country_is_measured_against_the_middle_one() {
        let record = [76.0, 78.0];
        let paces = Paces::open(
            &[
                known([1.5, 1.4], record),
                known([6.0, 5.5], [50.0, 53.0]),
                known([5.0, 4.0], [60.0, 63.0]),
                known([6.0, 5.8], [55.0, 45.0]),
                None,
            ],
            0,
        );
        for (x, y) in paces.births.iter().zip([0.0, 0.0, 0.05, -0.03, 0.0]) {
            assert!((x - y).abs() < 1e-12, "{paces:?}");
        }
        assert!(paces.lives[3] < -0.01 && paces.lives[4] == 0.0, "{paces:?}");
        assert!(paces.gained.iter().all(|x| *x == 0.0));
    }

    /// The pace slows by the part that is not kept, and what it brought closes as every distance does.
    #[test]
    fn a_pace_of_its_own_ends() {
        let mut paces = Paces {
            births: vec![0.05],
            lives: vec![-0.01],
            gained: vec![0.0],
        };
        paces.year();
        assert!((paces.births[0] - 0.05 * KEPT_BIRTHS).abs() < 1e-15);
        assert!((paces.gained[0] + 0.01 * KEPT_LIVES).abs() < 1e-15);
        let most = -0.01 * KEPT_LIVES / (1.0 - KEPT_LIVES);
        for _ in 0..300 {
            paces.year();
            assert!(paces.gained[0] > most && paces.gained[0] <= 0.0);
        }
        assert!(
            paces.births[0] < 1e-12 && paces.gained[0] > -1e-2,
            "{paces:?}"
        );
    }

    #[test]
    fn the_snapshot_reads_back() {
        let paces = Paces {
            births: vec![0.05, 0.0],
            lives: vec![-0.01, 0.0],
            gained: vec![0.1, 0.0],
        };
        let mut e = Encoder::default();
        paces.encode(&mut e);
        let bytes = e.into_bytes();
        assert_eq!(Paces::decode(&mut Decoder::new(&bytes), 2).unwrap(), paces);
        assert!(Paces::decode(&mut Decoder::new(&bytes), 3).is_err());
    }
}
