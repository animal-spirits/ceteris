//! Canals and straits that close by chance (RFC 0679, ADRs 0051 and 0242). With `section.chokepoints` on, every chokepoint of the
//! transport graph closes as often as those of the world have since 1900, for as long, and goods go round it or pay to pass.

use std::fmt;
use std::panic::{RefUnwindSafe, UnwindSafe};
use std::sync::Arc;

use ceteris_core::entity::Kind;
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};
use ceteris_trade::Network;

use crate::inputs::EconInputs;

/// Opens the section of a snapshot, which follows the epidemics.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F50;

/// The random stream of a chokepoint and month: whether an open one closes, and a closed one opens.
pub const KIND: Kind = Kind(0x5207);

/// P320, the chance that a chokepoint closes in a year: five closures of more than a month in 1,256 years of passages (ADR 1219).
pub const YEARLY: f64 = 0.0040;

/// P321, the months that it stays closed on average: three of the five ended in the 154 months that they lasted (ADR 1220).
pub const MONTHS: f64 = 51.0;

/// The chance that an open chokepoint closes in a month, and that a closed one opens.
pub fn monthly(closed: bool) -> f64 {
    if closed {
        1.0 / MONTHS
    } else {
        1.0 - libm::pow(1.0 - YEARLY, 1.0 / 12.0)
    }
}

/// The network of a world's inputs with the chokepoints closed that the flags name.
type Build = dyn Fn(&EconInputs, &[bool]) -> Network + Send + Sync + UnwindSafe + RefUnwindSafe;

/// The chokepoints of a pack's transport graph, and the network without some of them.
#[derive(Clone)]
pub struct Chokepoints {
    /// Their names, in the graph's order.
    pub names: Vec<String>,
    build: Arc<Build>,
}

impl Chokepoints {
    /// The chokepoints `names`; with none closed, `build` gives the network of the inputs as they were loaded.
    pub fn new(
        names: Vec<String>,
        build: impl Fn(&EconInputs, &[bool]) -> Network
        + Send
        + Sync
        + UnwindSafe
        + RefUnwindSafe
        + 'static,
    ) -> Self {
        Self {
            names,
            build: Arc::new(build),
        }
    }

    /// The network of `inputs` with the chokepoints `closed`. Its dark distance cost (ADR 0272) is that of the inputs, whose
    /// distances are those of the places themselves.
    pub fn network(&self, inputs: &EconInputs, closed: &[bool]) -> Network {
        Network {
            pair_distance: inputs.network.pair_distance.clone(),
            ..(self.build)(inputs, closed)
        }
    }
}

impl fmt::Debug for Chokepoints {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Chokepoints").field(&self.names).finish()
    }
}

/// Which chokepoints are closed.
#[derive(Clone, Debug, PartialEq)]
pub struct Closures {
    /// Whether each is, in the order of [`Chokepoints::names`].
    pub closed: Vec<bool>,
}

impl Closures {
    /// Writes the snapshot section.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        e.bools(&self.closed);
    }

    /// Reads the section `encode` writes, for `n` chokepoints.
    pub fn decode(d: &mut Decoder, n: usize) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("chokepoints tag".into()));
        }
        let closed = d.bools()?;
        if closed.len() != n {
            return Err(DecodeError("chokepoints do not fit".into()));
        }
        Ok(Self { closed })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceteris_core::entity::EntityId;
    use ceteris_core::rng::Seed;
    use ceteris_core::schedule::SystemId;

    /// Over 100,000 months of ten passages, one closes as often and stays closed as long as those of the record.
    #[test]
    fn closures_follow_the_record() {
        let (mut open_months, mut closed_months, mut closures) = (0.0, 0.0, 0.0);
        for p in 0..10 {
            let mut closed = false;
            for t in 0..100_000 {
                let u = Seed(1)
                    .stream(t, SystemId(245), KIND, EntityId(p))
                    .uniform();
                *(if closed {
                    &mut closed_months
                } else {
                    &mut open_months
                }) += 1.0;
                if u < monthly(closed) {
                    closures += f64::from(u8::from(!closed));
                    closed = !closed;
                }
            }
        }
        let (yearly, months) = (closures / open_months * 12.0, closed_months / closures);
        assert!((yearly / YEARLY - 1.0).abs() < 0.05, "{yearly} a year");
        assert!((months / MONTHS - 1.0).abs() < 0.05, "{months} months");
    }
}
