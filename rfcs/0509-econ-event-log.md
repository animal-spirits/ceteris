# RFC 0509. The econ world's event log, written first by the regime hazards

Status: accepted
Date: 2026-12-17
Design sections: 4.1, 9.2, 14.3, 21.2; specs/core and money SPECs; ADRs 0002, 0241, 0242, 0354,
0781
Release: 1.0, P5a (#1484)
Research: none new; the evidence is the code at cde837a (`ceteris_core::event`, system 230,
`regime_hazard`), spec 4.1 and the money SPEC's system order

## Summary

Spec 4.1 writes every discrete decision to an event log that is part of the snapshot, and the
money SPEC has hazards "log to the event log". Core's `EventLog` exists, but only the P0 toy writes
one: ADR 0781 parked it with this issue as its wiring. The monetary section already draws regime
switches by thinning (system 230, ADR 0242), so a hard peg that breaks leaves no event. This RFC
puts one event log in the econ world, has system 230 write each regime switch to it, and fixes its
snapshot bytes so that a run with no logging section on keeps the bytes, and so the goldens, it had
before.

## Decisions

### D1. Where does the econ world's event log live?

Options:

- A. One log, core's `EventLog`, as state of `EconWorld`, appended to by each system in the order
  it decides; read through `EconWorld::events`.
- B. A log inside each section that logs (the monetary policy's hazard subsection first): each
  reader of the chronology (spec 23.8's chronicle, ADR 0241's edit of a run's event) merges several
  logs and their orders, and every new section writes its own codec.
- C. Outside the snapshot, a run-side journal like the export: a restore or a branch loses the
  events before it, against spec 4.1 ("part of the snapshot") and core's replay guarantee.

Recommendation: A. Spec 4.1's layer 4 is one log of every discrete decision, core's type already
carries the system that decided, and its encoding is tested by the toy. One world-level log gives
the chronology in the order taken with no merge, and the next writers named in the money SPEC (risk
appetite, run thresholds, defaults) add events, not logs. `EventLog` leaves ADR 0781's parked core
services; it is not a kernel, so ADR 0353's count is unchanged.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-17 (#1484).
Row: ADR 0786

### D2. What does a regime switch write, and how are event kinds numbered?

Options:

- A. One event per switch a bank makes: the tick being computed, system 230, kind 1 (regime
  switch), the country as subject and, as value, the index in `regime_hazard::CLASSES` of the class
  it switched to (0 hard peg, 3 free float). A drawn class the bank has no regime for, or a peg to
  an anchor that does not float, changes nothing and is not an event. A kind is numbered from 1
  within its system, so `(system, kind)` names an event type.
- B. As A, with kinds in one world-wide registry: a central table every section edits, and a
  second statement of what the event's system already says.
- C. An event for every hazard draw, switch or not: one per bank a month, a copy of the random
  stream rather than of the decisions, which the seed already reproduces (ADR 0241's common random
  numbers).

Recommendation: A. Scoping by system mirrors core's stream address, `system << 16 | kind`, so a
section numbers its kinds without a shared table and the system ID (a frozen hash domain, ADR 0383)
keeps them apart. The class switched from is the bank's class before the event: the previous
event's value, or the pack's regime at t0. Core's `Event` and its bytes stay as they are, so the
toy's snapshot does not change (ADR 0781). Events of a tick are in schedule order, then country
order, with no map or float reduction involved.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-17 (#1484).
Row: ADR 0787

### D3. Which bytes carry the log, when, and what does the state hash cover?

Options:

- A. Always: every snapshot ends with the log, an empty one with every logging section off, which
  moves every golden for no event.
- B. A tagged section closing the snapshot after the household-weights one: the tag 0x3A6E_6F08,
  then core's encoding (a `u32` count, then per event `u32` tick, `u16` system, `u16` kind, `u32`
  subject and the value's `f64` bits, 20 bytes). It is written while a logging section is on
  (`EconWorld::logging`, today the monetary section with its hazards) or the log holds an event, so
  no event is ever dropped and a run with every logging section off has the bytes it had before.
  Restore reads it when tagged and refuses a world with a logging section on and no log section.
  The state hash is BLAKE3 over the canonical bytes, so it covers the log; the tag and the kind
  numbers are new frozen names that change only by RFC, and nothing else is a new hash domain.
- C. Written only while the log holds an event: the layout then depends on the draws, and a
  hazard run's snapshot before its first switch cannot be told from one whose log was lost, so
  restore cannot refuse the loss.

Recommendation: B. It follows the tagged optional sections of the snapshot (ADRs 0002 and 0422):
off adds nothing and the goldens stay; on is fixed by the configuration, not by the draws, so a
lost log is a decode error rather than a silent empty history. Bound: system 230 writes at most
one event per country a month, 195 countries over the 1,812 months from 2000 to 2150 at 20 bytes,
about 7 MB in the worst case; the snapshot holds the whole log, and ADR 0212's retention bounds
the history store, not the state.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-17 (#1484).
Row: ADR 0788

### D4. Does the log have a switch of its own?

Options:

- A. No: it is on with the sections that log and with nothing else, so it adds no row to
  `specs/SWITCHES.md`. The hazards are set by `Policy::with_hazards`, from tests, until the P9
  IRR fit supplies coefficients (ADR 0242); `section.monetary` builds banks without them.
- B. A `section.events` switch, off by default: a hazard run without it would decide switches and
  keep no record of them, against spec 4.1, and ADR 0354 would need a dated issue for a switch with
  no reason to be off.

Recommendation: A. Logging is part of the sections that decide, as the ledger is part of the
sections that move money; a separate switch would only make losing events possible.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-17 (#1484).
Row: ADR 0789

## Spec changes

- 4.1: a paragraph on the econ world's log as built (D1 to D4).
- specs/core/SPEC.md: the event log row is wired, no longer parked (D1); event kinds are numbered
  within their system (D2).
- specs/money/SPEC.md: the event log as a state component (D1, D3), each regime switch logged
  (D2), and the invariant rows for the log (D2, D3).

## Tests

- `regime_switches_are_logged_one_event_each`: with the hazards on, the log holds one event per
  regime change observed tick by tick, at its tick with its country and class, system 230 and
  kind 1; it survives a snapshot and replays from one.
- `no_hazards_log_no_events`: hazards at zero log nothing and the snapshot ends with the empty
  section, whose loss restore refuses; monetary policy without hazards, and every section off,
  log nothing and write no section.
- `a_new_peg_freezes_its_filter`: `switch_regimes` returns the switch it applied.
- The goldens of core and econ are unchanged.
