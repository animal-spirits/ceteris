# RFC 0407. How the loss write-off threshold P148 is identified

Status: accepted
Date: 2026-12-01
Design sections: 15.2, 17.1 (P148); ADR 0112
Release: 1.0, P9 (#906, from queue study S2)
Research: [Identification of the free parameters on the CI fixture](../docs/research/free-parameter-identification-2026-12-01.md)

## Summary

P148, the months of base sales an enterprise keeps as retained losses before the excess is
written off against its country's pops (ADR 0112), is free in the register, but no moment moves
it: study S2 found zero local effect on all five E2 statistics and Sobol totals of at most 0.24
outside the price rule's stability region and 0 inside it. The write-off fires only off a steady
state, after losses beyond the cap; E2's shocks are small and never reach it. The data that would
pin it, how long a loss-making firm survives before default or restructuring, need firm exit and
credit, which come with finance (P3+). This RFC records how P148 is held until then.

## Decisions

### D1. How is P148 identified in 1.0?

Options:

- A. Hold M at the 3 months of ADR 0112's controller ruling, fixed before any gate run, and record
  in the register that no P2 moment identifies it (S2) and that its target, the time from
  persistent losses to default, comes with firm exit and credit (#909). It stays a free row and
  counts toward the cap.
- B. A zombie-firm share target (McGowan, Andrews and Millot 2018, OECD: firms ten years or older
  with interest coverage below one for three years): the model has no interest, no firm age and
  no exit in P2, so the share cannot be computed from a run.
- C. Reclassify P148 as a numerical constant and drop it from the free count: it is a behavioural
  choice (how long owners carry losses), not a solver setting, so the count would understate the
  model's freedom.

Recommendation: A, because no data moment exists in P2, and the honest record is a free row held
at a value fixed before results, with its future target named.

Decision: A, recommended, under Antonio's standing instruction of 2026-11-30 (decide by
evidence, accepted now); Antonio may override.
Row: ADR 0509

## Spec changes

- Spec 17, P148: identification column (D1).
