# RFC 0471. System 231 is the exchange-rate rule

Status: accepted
Date: 2026-12-12
Design sections: 9 (`specs/money/SPEC.md`, system order); amends ADR 0383
Release: 1.0, P5a (#1241)
Research: none; follows the spec audit of 2026-12-11 (#1241)

## Summary

ADR 0383 (RFC 0359) made the code's numbering the record and left 231 "unassigned, never
reused", because the spec had once listed the r* filter there and the filter runs inside 230.
The exchange-rate rule was then built as system 231 (`def(231, "fx", ...)`, #691, RFC 0366), so
the code reuses the ID ADR 0383 retired, and the money SPEC still lists 231 as unassigned. A
system ID is an RNG stream address and a hash domain (ADR 0383), so the record has to name one
numbering.

## Decisions

### D1. Which ID does the exchange-rate rule keep?

Options:

- A. 231, as built. Nothing ever ran under 231 before the rule: the r* filter was only listed
  there and has always run inside 230. ADR 0383's "never reused" guards an ID that has run,
  and none had. No hash, stream or golden moves.
- B. A fresh ID in money's block (243), 231 left retired. Every fx run's stream addresses and
  hash domain change, and checkpoints and goldens taken with the rule on are invalidated, to
  protect an ID that nothing used.

Recommendation: A, because it moves nothing that runs and the reason ADR 0383 gave for retiring
231 does not apply: no system ever drew or hashed under it before the rule.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-12.
Row: ADR 0669

## Spec changes

- `specs/money/SPEC.md`, System order: 231 is the exchange-rate rule, after 230 (ADR 0669).

## Pass criteria

`ceteris-rows check` passes, and no golden moves (no code path changes).
