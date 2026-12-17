//! Append-only log of discrete decisions (Section 4.1). Part of the snapshot, so
//! replay reproduces it exactly.

use crate::entity::EntityId;
use crate::schedule::SystemId;
use crate::snapshot::{Decode, DecodeError, Decoder, Encode, Encoder};

/// What happened, numbered within the system that logs it: `(system, kind)` names an event
/// type, as `system << 16 | kind` addresses a random stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventKind(pub u16);

/// One discrete decision.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    /// The tick being computed when the decision was taken.
    pub tick: u32,
    /// The system that took it.
    pub system: SystemId,
    /// What it was, numbered within `system`.
    pub kind: EventKind,
    /// The entity it concerns, in the table the kind names.
    pub subject: EntityId,
    /// The decision's value, as the kind defines it.
    pub value: f64,
}

/// The events of a run in the order taken; append-only.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EventLog {
    events: Vec<Event>,
}

impl EventLog {
    /// Appends an event.
    pub fn push(&mut self, event: Event) {
        self.events.push(event);
    }

    /// Every event so far, oldest first.
    pub fn events(&self) -> &[Event] {
        &self.events
    }
}

impl Encode for EventLog {
    fn encode(&self, e: &mut Encoder) {
        e.count(self.events.len());
        for ev in &self.events {
            e.u32(ev.tick);
            e.u16(ev.system.0);
            e.u16(ev.kind.0);
            e.u32(ev.subject.0);
            e.f64(ev.value);
        }
    }
}

impl Decode for EventLog {
    fn decode(d: &mut Decoder) -> Result<Self, DecodeError> {
        let events = (0..d.count()?)
            .map(|_| {
                Ok(Event {
                    tick: d.u32()?,
                    system: SystemId(d.u16()?),
                    kind: EventKind(d.u16()?),
                    subject: EntityId(d.u32()?),
                    value: d.f64()?,
                })
            })
            .collect::<Result<_, DecodeError>>()?;
        Ok(Self { events })
    }
}
