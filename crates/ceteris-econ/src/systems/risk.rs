//! System 238, risk appetite (DESIGN 9.12, RFC 0620).

use super::*;

/// System 238 (`specs/money/SPEC.md`, Risk appetite): the month's premium that lenders everywhere ask
/// ([`crate::risk::Risk::step`]), right after the policy rates, on the shock to the centre's rate and the premium its banks
/// asked last month. Each surprise goes to the event log. The cost of capital and mortgage rates of the month read
/// it. A no-op with the section off.
pub fn risk_appetite(w: &mut EconWorld, ctx: &Ctx) {
    let Some(mut risk) = w.risk else {
        return;
    };
    let shock = (w.monetary.as_ref()).map_or(0.0, |m| m.surprise(risk.centre));
    let short = bank_premium(w, risk.centre);
    let mut draws = ctx.stream(crate::risk::KIND, EntityId(0));
    let surprise = risk.step(&mut draws, shock, short);
    w.risk = Some(risk);
    w.events.push(Event {
        tick: ctx.tick,
        system: ctx.system,
        kind: crate::events::RISK_SURPRISE,
        subject: EntityId(risk.centre as u32),
        value: surprise,
    });
}
