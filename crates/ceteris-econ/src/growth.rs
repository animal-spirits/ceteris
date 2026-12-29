//! The growth of the whole world (RFC 0681, `section.growth`): what a worker can make rises everywhere by P323 a year. The drift
//! of ADR 0103 has countries grow faster or slower than that. Each country's money grows with it, so that a
//! growing world needs no falling prices.

use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

/// P323, growth of output per person a year that all countries share: the median of Muller, Stock and Watson (2022), 113
/// economies over 118 years; their 67% band is 0.77 to 2.79%.
pub const YEARLY: f64 = 0.0185;

/// Marks the section in a snapshot.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F51;

/// The world's growth so far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Growth {
    /// Log growth a year.
    pub rate: f64,
    /// Log of what a worker can make over what they could at the opening.
    pub level: f64,
    /// Whether the first month, which is the opening's, has gone by.
    begun: bool,
}

impl Growth {
    /// Growth of `rate` a year from the first month on.
    pub fn new(rate: f64) -> Self {
        Self {
            rate,
            level: 0.0,
            begun: false,
        }
    }

    /// A month on. Returns the factor by which it grew, 1 in the first.
    pub fn step(&mut self) -> f64 {
        if !self.begun {
            self.begun = true;
            return 1.0;
        }
        self.level += self.rate / 12.0;
        libm::exp(self.rate / 12.0)
    }

    /// What productivity is multiplied by for a worker to make as much more, in an enterprise of labour share `s_l`: with
    /// capital, which grows alike, the labour share of it (Uzawa 1961); without, all of it.
    pub fn productivity(&self, s_l: f64, capital: bool) -> f64 {
        libm::exp(self.level * if capital { s_l } else { 1.0 })
    }

    /// Writes the snapshot section.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        e.f64(self.rate);
        e.f64(self.level);
        e.bools(&[self.begun]);
    }

    /// Reads the section `encode` writes.
    pub fn decode(d: &mut Decoder) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("growth tag".into()));
        }
        let (rate, level) = (d.f64()?, d.f64()?);
        match d.bools()?[..] {
            [begun] if rate.is_finite() && level.is_finite() => Ok(Self { rate, level, begun }),
            _ => Err(DecodeError("growth does not fit".into())),
        }
    }
}
