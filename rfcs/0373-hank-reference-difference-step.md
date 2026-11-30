# RFC 0373. Finite-difference step of the HANK reference after the brute-force miss

Status: accepted
Date: 2026-11-30
Design sections: 15.3 (V1); money SPEC, HANK reference
Release: 1.0, P5b
Research: [HANK reference: spike and published checks](../docs/research/hank-reference-spike-2026-11-30.md); issue #218

## Summary

The money SPEC fixed the fake-news step at h = 1e-4 and the check tolerances before the first
run of the ADR 0025 reference. Three published checks passed; the brute-force check missed its
1e-6 tolerance (A to r: 1.6e-4). The gap does not move with the brute-force step and falls
linearly with the fake-news step, because the backward step is piecewise smooth (interpolation
nodes, borrowing limit) and a central difference across a kink errs by order h. This RFC records
the miss and sets the step; no tolerance changes.

## Decisions

### D1. How is the brute-force miss at h = 1e-4 resolved?

Options:

- A. Set the fake-news step to 1e-6 and fix the brute-force step, unspecified before, at 1e-6:
  all checks pass with the tolerances unchanged (worst brute-force error 2.5e-8, roundoff floor
  near 1e-7 steps).
- B. Keep h = 1e-4 and loosen the brute-force tolerance to 2e-4: changes a pass criterion after
  seeing the result, and leaves a reference less accurate than the model it checks.
- C. Replace finite differences by the analytic derivative of the EGM step: exact, but a new
  derivative of every branch of the step, for a gain below the roundoff of A.

Recommendation: A, because the miss is the reference's own approximation error, not a defect,
and the smaller step removes it without moving any tolerance.

Decision: A, recommended, taken under Antonio's standing approval of recommended options
(project chat, 2026-11-30 15:58Z), 2026-11-30; Antonio may override.
Row: ADR 0417

## Spec changes

- money SPEC, HANK reference: fake-news step 1e-6 (was 1e-4), brute-force step 1e-6; old value
  and reason recorded. Row ADR 0417.
