use std::fmt;

/// A broken accounting or state invariant. Any violation halts the run (Section 4.6).
#[derive(Debug, Clone, PartialEq)]
pub struct Violation {
    pub tick: u32,
    pub invariant: &'static str,
    pub detail: String,
}

impl Violation {
    pub fn new(tick: u32, invariant: &'static str, detail: String) -> Self {
        Self {
            tick,
            invariant,
            detail,
        }
    }
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "tick {}: {} invariant violated: {}",
            self.tick, self.invariant, self.detail
        )
    }
}

impl std::error::Error for Violation {}

/// A value that left its exact range: a payment beyond the ledger's `i64`, a tally or balance
/// past its width, a non-finite amount. [`overflow`] raises it as a panic payload, which unwinds
/// to `Sim::step`, and the step returns it as a [`Violation`] of kind `overflow` (ADR 0214), so
/// the run halts with a repro bundle where it used to abort. Every other panic stays one.
#[derive(Debug, Clone, PartialEq)]
pub struct Overflow(pub String);

/// Halts the tick with an [`Overflow`].
pub fn overflow(detail: String) -> ! {
    std::panic::panic_any(Overflow(detail))
}
