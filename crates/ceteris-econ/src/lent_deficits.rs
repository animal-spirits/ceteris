//! Who pays for the deficits of a country that pegs its currency (`section.lent_deficits`, RFC 0704, #1981).
//!
//! Without the section the bank of a peg pays for all of them, so a lasting deficit ends the peg. With it the bank keeps its reserves at the
//! share of output that they had at the opening, and lenders abroad pay for the rest until the country owes them P347 of a year's
//! output. What they ask back beyond that comes out of the reserves again.

use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

/// P347, what a country can owe abroad over a year's output before lenders stop: where the risk of a crisis rises steeply in 70
/// countries, 1970 to 2011 (Catão and Milesi-Ferretti 2014, section IV.C and table 4: 0.49 and 0.53).
pub const LENT: f64 = 0.5;

/// Tag of the snapshot section.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F5C;

/// The reserves of each currency's bank over a year's output of its countries that it keeps; empty until the first month.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LentDeficits {
    /// The share, by currency.
    pub kept: Vec<f64>,
}

/// How much of `position`, what lenders hold of a pegged currency, its bank takes for reserves, all in the currency: what is over in its
/// `reserves` beside the `kept` ones, or missing if negative, and at least what lenders don't want, past P347 of `output`. It takes in all
/// that comes from abroad.
pub(crate) fn taken(position: f64, reserves: f64, kept: f64, output: f64) -> f64 {
    position.min(reserves - kept).max(position - LENT * output)
}

impl LentDeficits {
    /// Writes the snapshot section.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        e.f64s(&self.kept);
    }

    /// Reads the section `encode` writes, for `n` currencies.
    pub fn decode(d: &mut Decoder, n: usize) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("lent deficits tag".into()));
        }
        let kept = d.f64s()?;
        if !kept.is_empty() && kept.len() != n || kept.iter().any(|x| !(x.is_finite() && *x >= 0.0))
        {
            return Err(DecodeError("lent deficits do not fit".into()));
        }
        Ok(Self { kept })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lenders_pay_for_what_the_reserves_do_not() {
        // a deficit: first what is over in the reserves, then lenders
        assert_eq!(taken(3.0, 12.0, 10.0, 100.0), 2.0);
        assert_eq!(taken(1.0, 12.0, 10.0, 100.0), 1.0);
        // the economy grew: the bank buys reserves, and lenders hold its money
        assert_eq!(taken(3.0, 9.0, 10.0, 100.0), -1.0);
        // money from abroad goes into the reserves
        assert_eq!(taken(-3.0, 12.0, 10.0, 100.0), -3.0);
        // past P347 of output the reserves pay again
        assert_eq!(taken(53.0, 9.0, 10.0, 100.0), 3.0);
    }
}
