use super::*;
use crate::chokepoint::{KIND, monthly};
use ceteris_core::event::Event;

/// System 245: the canals and straits that close this month, and those that open again (RFC 0679). Goods take the ways that are left from
/// the next month on. A no-op with the section off.
pub fn chokepoints(w: &mut EconWorld, ctx: &Ctx) {
    let Some(state) = &w.chokepoints else {
        return;
    };
    let before = state.closed.clone();
    let mut after = before.clone();
    for (p, closed) in after.iter_mut().enumerate() {
        let subject = EntityId(p as u32);
        if ctx.stream(KIND, subject).uniform() < monthly(*closed) {
            *closed = !*closed;
            w.events.push(Event {
                tick: ctx.tick,
                system: ctx.system,
                kind: crate::events::CHOKEPOINT,
                subject,
                value: f64::from(u8::from(*closed)),
            });
        }
    }
    if after != before {
        w.close_chokepoints(after);
    }
}
