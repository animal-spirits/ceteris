//! Households buy less while money is dear (RFC 0653). With `section.dear_money` on, what the consumption rule would spend
//! falls by [`SUBSTITUTION`] of what their bank's stance is expected to earn ([`crate::fx::pull`]), as far as they have heard
//! of it (Carroll, Crawley, Slacalek, Tokuoka and White 2020). What they do not spend stays with them.

use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

/// Opens the section of a snapshot, which follows the payouts'.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F49;

/// P281, the elasticity of intertemporal substitution: the mean of micro estimates corrected for selective reporting (Havranek
/// 2015).
pub const SUBSTITUTION: f64 = 0.2;

/// P282, the part of households that hear in a quarter of what the bank does.
pub const NEWS: f64 = 0.25;

/// What each country's households have heard (`EconWorld::dear_money`).
#[derive(Clone, Debug, PartialEq)]
pub struct DearMoney {
    /// Per country, what they have heard that the stance of its bank will earn, a log.
    pub heard: Vec<f64>,
}

impl DearMoney {
    /// `n` countries whose households have heard nothing.
    pub fn new(n: usize) -> Self {
        Self {
            heard: vec![0.0; n],
        }
    }

    /// A month in which country `c`'s bank has a stance expected to earn `pull`: the part of the consumption rule's spending
    /// that its households spend.
    pub fn step(&mut self, c: usize, pull: f64) -> f64 {
        self.heard[c] += (1.0 - libm::cbrt(1.0 - NEWS)) * (pull - self.heard[c]);
        libm::exp(-SUBSTITUTION * self.heard[c])
    }

    /// Writes the snapshot section.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        e.f64s(&self.heard);
    }

    /// Reads the section `encode` writes, for `n` countries.
    pub fn decode(d: &mut Decoder, n: usize) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("dear money tag".into()));
        }
        let heard = d.f64s()?;
        if heard.len() != n {
            return Err(DecodeError("dear money length".into()));
        }
        Ok(Self { heard })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With a stance expected to earn 2%, a quarter of it is heard after three months and 68% after a year, and spending
    /// falls by a fifth of what is heard. At a neutral stance nothing changes.
    #[test]
    fn a_quarter_hears_in_a_quarter() {
        let mut d = DearMoney::new(2);
        let part: Vec<f64> = (0..12).map(|_| d.step(0, 0.02)).collect();
        assert!((libm::log(part[2]) + 0.2 * 0.02 * 0.25).abs() < 1e-12);
        let year = 1.0 - libm::pow(0.75, 4.0);
        assert!((libm::log(part[11]) + 0.2 * 0.02 * year).abs() < 1e-12);
        assert_eq!(d.step(1, 0.0), 1.0);
    }
}
