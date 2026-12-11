# RFC 0457. The workbench steps at most 1,800 ticks per request

Status: accepted
Date: 2026-12-11
Design sections: 14.3; workbench SPEC Bounds at 2150
Release: 1.0 (#1180)
Research: [The workbench's replay and fork: how many ticks one request may step](../docs/research/workbench-replay-budget-2026-12-11.md)

## Summary

`Workbench::at` steps a branch from its nearest snapshot to the tick asked for, with no bound on
how far. A scenario file can name a fork tick in the billions, and switching to that branch then
runs for years. This RFC bounds one request at 1,800 ticks, the length of the design's reference
run to 2150, and keeps the run open-ended: the snapshots a stopped request took stay, so asking
again goes on from there.

## Decisions

### D1. What bounds one replay or fork request?

Options:

- A. Nothing (now). A far tick runs until the app is quit.
- B. A calendar cap: `validate` and `at` refuse ticks past 2150 (tick 1,800). Bounded, but it
  ends an open-ended run (spec 1; ADR 0241) at the date ADR 0236 uses only as a reference.
- C. A step budget per request: `at` steps at most 1,800 ticks in one call, across the branch
  and the ancestors it replays through, and errors past it, naming the branch, the tick reached
  and the tick asked for; snapshots taken on the way stay, so asking again goes on.
- D. Cancellation only: the caller sets a stop flag. Leaves a headless caller and a scenario
  opened by script unbounded.

Recommendation: C, because it bounds every request (CWE-834) without a calendar end, and the
budget is the design's own reference run, so no planned request hits it. Because 1,800 is above
the widest snapshot interval (960 ticks after a 16 times thinning), every repeated request moves
at least 840 ticks forward. B contradicts the open-ended design; D leaves the bound to each
caller.

Decision: C, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0632

## Pass criteria

- A request for a tick more than 1,800 ticks past its start errors with the budget, and a branch
  whose fork tick is past the budget errors the same way, after its ancestors' steps count.
- Asking again after the error reaches the tick, with the same state hash as one continuous run.
- Every existing workbench and app test passes unchanged; no golden or hash moves.

## Spec changes

- workbench SPEC, Bounds at 2150: a row for replay and fork, 1,800 ticks stepped per request
  (`MAX_REPLAY_TICKS`, `RunError::ReplayBudget`), snapshots kept (ADR 0632).
- 14.3: one request steps at most the budget; asking again continues (ADR 0632).
