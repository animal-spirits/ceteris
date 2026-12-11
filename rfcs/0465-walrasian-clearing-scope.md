# RFC 0465. Walrasian clearing (S01) in or out of 1.0

Status: draft
Date: 2026-12-11
Design sections: 8.2, 14, 17.2 (S01), 22; `specs/trade/SPEC.md` (deviations table)
Release: 1.0, P3 (#207)
Research: [Walrasian clearing in 1.0, after the Branch E and L results](../docs/research/walrasian-clearing-scope-2026-12-11.md)

## Summary

Section 8.2 describes a Walrasian mode that solves clearing prices by Newton iteration each tick,
for equilibrium-nesting tests and as a robustness switch, and S01 lists it as the alternative to the
stock-flow rule. It was deferred to P3, and on 2026-11-06 Antonio chose to decide its place in 1.0
after the Branch E and L results (#207). Both are in: S12 stays off because the short-run fit has no
root on the full pack (ADR 0637), and ensemble members run as lone worlds because lanes did not pay
(owner, 2026-11-08). Meanwhile the GE reference model (ADR 0023) solves the same Walrasian equations
and is the benchmark of V1 and C4, and its full-pack baseline converges since ADR 0599 in 75
Newton steps. This RFC puts the scope question to Antonio, as #207 names it his.

## Decisions

### D1. Does the per-tick Walrasian price mode (S01) belong in 1.0?

Options:

- A. Out of 1.0, kept as a post-1.0 option of S01: equilibrium nesting is tested against the GE
  reference model (V1, C4), as the trade SPEC already says; Sections 8.2, 14 and 22 and the trade
  SPEC say so and mark the per-tick mode post-1.0; a Post-1.0 issue holds it. Nothing is built in
  1.0.
- B. In 1.0, built in P3: per-tick Newton clearing of node prices behind S01, warm-started from the
  previous tick, with a nesting test against the reference, determinism tests, and a cost line in
  19.2. It counts against the wire-or-park cap (ADR 0353) until a gate uses it, and is reviewed at
  each phase gate (ADR 0354).
- C. In 1.0, built in P9 as a model-uncertainty switch next to the other 17.2 alternatives: as B,
  scheduled with the robustness work instead of P3.

Recommendation: A, because the benchmark the mode was meant to provide already exists and is tested
at the full pack's scale; on present evidence a per-tick solve over every node price and wage costs
seconds against a 160 ms tick that is already at its budget (19.2, #202), an estimate, not a
measurement; the mode would sit off by default against ADRs 0353 and 0354; and where it fails to
find a clearing price it falls back to the rule it replaces. Rationing and gradual price adjustment,
which the mode removes, are the mechanism Section 8.2 takes from Pichler et al. (2022).

Decision: pending, Antonio's question (#207).
Row: none yet.

## Spec changes

Under A (taken with row numbers once decided):
- 8.2: the Walrasian mode sentence says equilibrium nesting is tested against the GE reference
  model (V1, C4) and the per-tick mode is post-1.0.
- 14: the module-switch example "Walrasian vs inventory pricing" is marked post-1.0.
- 17.2: S01's Walrasian option is marked post-1.0.
- 22: the price-oscillation row's mitigations drop the Walrasian fallback switch for 1.0 and keep
  clipped adjustments and the stability caps (ADRs 0263, 0506).
- `specs/trade/SPEC.md`: the S01 deviation row says post-1.0 instead of "Deferred to P3".

Under B or C: 8.2 and S01 unchanged; the P3 or P9 plan gets the task, and 19.2 a cost line once
measured.
