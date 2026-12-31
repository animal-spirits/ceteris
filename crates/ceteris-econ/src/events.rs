//! The econ world's event log (spec 4.1, RFC 0509): core's append-only [`EventLog`] of discrete
//! decisions, held by [`crate::world::EconWorld`] and written by the systems that decide them.
//! An event's kind is numbered within its system, so `(system, kind)` names it, as
//! `system << 16 | kind` addresses a random stream (core SPEC).
//!
//! The log is a tagged section that closes the snapshot. It is written when a section that logs
//! is on ([`crate::world::EconWorld::logging`]) or when the log holds an event, so a run with
//! every logging section off has the bytes it had before the log existed.

use ceteris_core::event::{EventKind, EventLog};
use ceteris_core::snapshot::{Decode, DecodeError, Decoder, Encode, Encoder};

/// Tag that opens the event-log section of the snapshot.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F08;

/// System 230: a central bank's regime switched, drawn by the regime hazards (ADR 0242). The
/// subject is the country; the value is the index in [`crate::regime_hazard::CLASSES`] of the
/// class the bank switched to (0 hard peg, 3 free float).
pub const REGIME_SWITCH: EventKind = EventKind(1);

/// System 234: depositors ran on a bank (RFC 0608). The subject is the country; the value is the archetype.
pub const BANK_RUN: EventKind = EventKind(1);

/// System 238: the month's surprise in what lenders ask (RFC 0620). The subject is the centre; the value is a yearly rate.
pub const RISK_SURPRISE: EventKind = EventKind(1);

/// System 232: a government defaulted (RFC 0654). The subject is the country; the value is the part of its debt that its lenders lost.
pub const SOVEREIGN_DEFAULT: EventKind = EventKind(1);

/// System 236: a government moved its limit on mortgages (RFC 0660). The subject is the country; the value is the change of the part of a
/// home's value that the limit takes off.
pub const LENDING_LIMIT: EventKind = EventKind(1);

/// System 226: a new disease broke out (RFC 0669). The subject is the country it came from; the value is the deaths it will bring, per
/// thousand people of the world and year.
pub const OUTBREAK: EventKind = EventKind(1);

/// System 226: disease killed people this month (RFC 0708). The value is the dead per thousand people of the world.
pub const DISEASE_DEATHS: EventKind = EventKind(2);

/// System 245: a chokepoint closed or opened again (RFC 0679). The subject is its place in the graph's order; the value is 1 where it closed.
pub const CHOKEPOINT: EventKind = EventKind(1);

/// System 246: a currency drops zeros before the next month (RFC 0686). The subject is the currency; the value is the old units that make
/// a new one.
pub const ZEROS_DROPPED: EventKind = EventKind(1);

/// Writes the tagged section.
pub fn encode(log: &EventLog, e: &mut Encoder) {
    e.u32(SNAPSHOT_TAG);
    log.encode(e);
}

/// Whether the event-log section comes next.
pub fn next(d: &Decoder) -> bool {
    d.peek_count() == Ok(SNAPSHOT_TAG as usize)
}

/// Reads the tagged section that [`encode`] wrote.
pub fn decode(d: &mut Decoder) -> Result<EventLog, DecodeError> {
    if d.u32()? != SNAPSHOT_TAG {
        return Err(DecodeError("event log tag".into()));
    }
    EventLog::decode(d)
}
