# RFC 0410. The fill reference on flat provinces, and a fixed seed for its property

Status: accepted
Date: 2026-12-02
Design sections: 19.4; ADR 0093 (Amendment of 2026-10-29)
Release: 1.0, P4 (#925, a flaky required test that knocked PRs out of the merge queue)
Research: none in the repository; the diagnosis is in #925

## Summary

ADR 0093's amendment makes the local fills the limit of a stated iteration (passes from F = 1,
each step the largest fill at which the good fits) and has the tests compare the exact solve with
that iteration run by bisection, at 1e-12, on random small provinces, adding "That holds for the
proptest's family." It does not hold on every draw. Seed 12325097198255997980: every good fits
strictly at the exact fills, no step of the iteration moves them, and the bisection reference
stops on a lower fixed point 2.7e-12 below on good 0 and 1.1e-11 below on goods 1 and 2. Good 1
binds at both, so the fixed points lie along a direction the pass map barely moves and f64
rounding decides which one the reference lands on. A reference run rounded up instead of down
lands on the same lower point, so the gap is not the bisection's resolution. The property draws a
new random seed each run, so such a draw failed in the merge queue at random (about one run in
many; none in 400,000 other seeds). The exact solve is not wrong there; the reference is.

## Decisions

### D1. When are exact fills the iteration's limit, against a bisection reference?

Options:

- A. Within 1e-12 of the reference, as now, or, where they differ by more: every good fits
  strictly at the exact fills, so they are a fixed point of the stated iteration (no step moves
  them), and they lie nowhere below the reference (1e-12) and at most 1e-9 above it. Passes from
  F = 1 are monotone and stay above every such fixed point in exact arithmetic, so a reference
  ending below one is its own rounding. 1e-9 is the reference's drift ADR 0093 records on
  ill-conditioned provinces (up to 1.4e-10) with a margin. Outputs are compared to that gap of
  capacity plus 1e-12.
- B. Estimate the pass map's local gain and keep 1e-12 only where it is below 1 - 1e-3: same
  outcome on the case found, with a gain estimate the test would have to get right.
- C. Loosen the comparison to 1e-10 everywhere: passes, but tests nothing about which point is
  the limit, and ADR 0093 forbids loosening to pass.

Recommendation: A, because it keeps 1e-12 wherever the reference is sound and accepts a
difference only where the exact fills are provably a fixed point at or above the reference, which
is where the exact-arithmetic limit lies.

Decision: A, recommended, under Antonio's standing instruction of 2026-11-30 (decide by
evidence, accepted now); Antonio may override.
Row: ADR 0515

### D2. Where do the property's random provinces come from?

Options:

- A. A fixed proptest seed (`RngSeed::Fixed(0)`), the same 4000 cases every run, with the failing
  seed pinned as its own test: the required suite is deterministic, as the run itself is, and a
  new failing case appears when the case set changes, not in an unrelated PR's merge queue.
- B. A fresh seed each run, as now: more coverage over time, failures at random in the merge
  queue.

Recommendation: A, because a required check that fails at random blocks unrelated work; wider
search belongs in a dedicated sweep, as for this RFC (400,000 seeds, no failure).

Decision: A, recommended, under Antonio's standing instruction of 2026-11-30 (decide by
evidence, accepted now); Antonio may override.
Row: ADR 0516

## As built

`crates/ceteris-econ/tests/p2_properties.rs`: `fills_match` takes `FLAT_GAP` (1e-9) and the strict
fixed-point condition (D1); `exact_fill_equals_converged_iteration_on_random_provinces` runs from
`RngSeed::Fixed(0)` (D2); `exact_fills_above_the_reference_on_a_flat_province_are_its_limit` pins
seed 12325097198255997980, which fails the old comparison. `local::fills` is unchanged.

## Spec changes

- Module spec `specs/econ/SPEC.md`, the exact-fill invariant: 1e-12, or a strict fixed point at
  most 1e-9 above the reference (D1), from a fixed seed (D2).
