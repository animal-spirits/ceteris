//! Risk appetite (P5 Branch G3; DESIGN 9.12; RFC 0620): what lenders everywhere ask on top of the losses they expect.
//! One number for the world, 0 on average. It drifts back to 0, its monthly surprises come in calm and in wild years, a
//! surprise rise of the policy rate at the centre raises it, and so do losses of the banks there.
//! Off by default; `section.risk_appetite` switches it on over the order rule of 7.4.

use ceteris_core::entity::Kind;
use ceteris_core::rng::Stream;
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

/// Opens the risk section of a snapshot, which follows the housing one.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F25;

/// RNG stream kind of the month's surprise, one for the world.
pub const KIND: Kind = Kind(0x5203);

/// P256, the part of the premium that a month carries into the next.
pub const PERSISTENCE: f64 = 0.90;

/// P257, the standard deviation of a month's surprise in an ordinary month, a yearly rate.
pub const SURPRISE: f64 = 0.0017;

/// P258, the part of the log size of surprises, over the ordinary, that a month carries into the next, and P259, the standard deviation of
/// its own monthly surprise.
pub const VOLATILITY_PERSISTENCE: f64 = 0.93;
/// P259, see [`VOLATILITY_PERSISTENCE`].
pub const VOLATILITY_SURPRISE: f64 = 0.21;

/// P260, the rise of the premium per unit of a surprise rise of the policy rate.
pub const POLICY: f64 = 0.52;

/// The world's risk appetite (`EconWorld::risk`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Risk {
    /// The centre of the world's finance: the country with the largest value added at the base.
    pub centre: usize,
    /// The part of the premium that no one in the model sets, a yearly rate.
    pub mood: f64,
    /// Log size of the month's surprises over the ordinary.
    pub turmoil: f64,
    /// What a policy surprise at the centre adds.
    pub policy: f64,
    /// What losses of the centre's banks add in every other country.
    pub losses: f64,
}

impl Risk {
    /// Appetite at its average, with the centre in country `centre`.
    pub fn new(centre: usize) -> Self {
        Self {
            centre,
            ..Self::default()
        }
    }

    /// One month: draws the size of the surprise and the surprise itself, which it returns, and takes over the policy
    /// `shock` in force at the centre and the premium `short` that the centre's banks ask for the capital they lack.
    pub fn step(&mut self, draws: &mut Stream, shock: f64, short: f64) -> f64 {
        self.turmoil = VOLATILITY_PERSISTENCE * self.turmoil + VOLATILITY_SURPRISE * draws.normal();
        let surprise = SURPRISE * libm::exp(self.turmoil) * draws.normal();
        self.mood = PERSISTENCE * self.mood + surprise;
        self.policy = POLICY * shock;
        self.losses = short;
        surprise
    }

    /// What lenders in `country` ask on top of the average, a yearly rate; less than 0 in good years.
    pub fn premium(&self, country: usize) -> f64 {
        let abroad = if country == self.centre {
            0.0
        } else {
            self.losses
        };
        self.mood + self.policy + abroad
    }

    /// Writes the snapshot section.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        e.u32(self.centre as u32);
        for x in [self.mood, self.turmoil, self.policy, self.losses] {
            e.f64(x);
        }
    }

    /// Reads the section `encode` writes.
    pub fn decode(d: &mut Decoder) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("risk tag".into()));
        }
        Ok(Self {
            centre: d.u32()? as usize,
            mood: d.f64()?,
            turmoil: d.f64()?,
            policy: d.f64()?,
            losses: d.f64()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceteris_core::entity::EntityId;
    use ceteris_core::rng::Seed;
    use ceteris_core::schedule::SystemId;

    /// A long run has the spread and the memory that the parameters imply, and more large surprises than a normal has.
    #[test]
    fn a_long_run_has_its_spread_and_memory() {
        let mut r = Risk::new(0);
        let n = 200_000;
        let (mut mood, mut surprise) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for t in 0..n {
            let mut draws = Seed(1).stream(t as u32, SystemId(238), KIND, EntityId(0));
            surprise.push(r.step(&mut draws, 0.0, 0.0));
            mood.push(r.mood);
        }
        let of = |x: &[f64], p: i32| x.iter().map(|v| v.powi(p)).sum::<f64>() / n as f64;
        let spread = VOLATILITY_SURPRISE.powi(2) / (1.0 - VOLATILITY_PERSISTENCE.powi(2));
        let variance = SURPRISE.powi(2) * libm::exp(2.0 * spread);
        let long = variance / (1.0 - PERSISTENCE.powi(2));
        assert!((of(&surprise, 2) / variance - 1.0).abs() < 0.1);
        assert!((of(&mood, 2) / long - 1.0).abs() < 0.1);
        let year: f64 = mood.iter().zip(&mood[12..]).map(|(a, b)| a * b).sum();
        let kept = year / n as f64 / of(&mood, 2);
        assert!((kept - PERSISTENCE.powi(12)).abs() < 0.05, "{kept}");
        assert!(of(&surprise, 4) / of(&surprise, 2).powi(2) > 4.0);
    }
}
