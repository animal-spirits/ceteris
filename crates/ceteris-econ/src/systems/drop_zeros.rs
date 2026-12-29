use super::*;
use ceteris_core::event::Event;

/// System 246: logs each currency that drops zeros before the next month (RFC 0686), so that a run whose prices ran away can be told
/// from a calm one. The new units come between the months, as every flow of a month is in one unit ([`State::begin_tick`]).
///
/// [`State::begin_tick`]: ceteris_core::sim::State::begin_tick
pub fn log(w: &mut EconWorld, ctx: &Ctx) {
    for a in w.due_to_drop_zeros() {
        w.events.push(Event {
            tick: ctx.tick,
            system: ctx.system,
            kind: crate::events::ZEROS_DROPPED,
            subject: EntityId(a as u32),
            value: crate::redenominate::ZEROS,
        });
    }
}
