# RFC 0506. Delete the ensemble lanes

Status: accepted
Date: 2026-12-17
Design sections: 19.4, 21.2; specs/workbench/SPEC.md Ensembles; ADRs 0024, 0353, 0662
Release: 1.0, P4 (#1468)
Research: none new; the measurement is Branch L's benchmark recorded in specs/workbench/SPEC.md
and RFC 0468 D1

## Summary

ADR 0662 runs ensemble members as lone worlds and keeps `EconLanes` as "a tested API with no run
path". Branch L measured lanes at 0.6 to 0.7 of scalar throughput for L = 8, 16 and 32 and about
350 MiB per lane (11.8 GiB at L = 32 against a flat 1.4 GiB for scalar), and found that even a
perfect lane kernel gains at most about 20% of a tick, since only dispatch scales badly. Nothing
has called the lanes since. Under wire-or-park (ADR 0353) they count against the cap of three
unwired kernels, and the audit of main at ca82e95 (#1468) found the count well over it. This RFC
deletes the lanes and records the negative result here and in ADR 0662's line, so the measurement
outlives the code.

## Decisions

### D1. What becomes of the ensemble lanes?

Options:

- A. Keep them as now (ADR 0662): a tested API with no run path, counted against ADR 0353's cap.
- B. Delete them: `EconLanes` and its module, `EconWorld::with_kernel` (folded into
  `EconWorld::new`, its only other caller), the lane kernels of trade (`source_lanes`,
  `LaneInput`, `dispatch_lanes`, `arrivals_lanes`) and their tests, `FlowWindow::off` (used only
  by lanes) and the `lanes_bench` example. The benchmark figures stay in specs/workbench/SPEC.md,
  RFC 0468 and this RFC; the code stays in history at ca82e95.
- C. Wire lanes as the ensemble runner (ADR 0024).

Recommendation: B. The measurement settles C: lanes were slower and larger at every L tried, and
the ceiling on any lane kernel gain (about 20% of a tick) does not cover the 0.3 to 0.4 loss, so
no rework of the kernels makes lanes the faster runner. A keeps about 1,300 lines of
lane-generic kernels that must track every change to their scalar twins (each lane's sums keep
the scalar order, so every scalar change is made twice) while nothing runs them, which is the
cost wire-or-park exists to stop. Deleting them loses nothing a run uses: lane l was tested equal
to the scalar run with lane l's parameters, so the scalar path is the reference, and ensemble
members already run as lone worlds. If a future host makes lanes worth measuring again, a new RFC
starts from the scalar kernels and this record.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-17 (#1468).
Row: ADR 0776

## Spec changes

- 19.4 Data layout: the lane parts of the pipeline-slot and batched-kernel layouts go; the last
  bullet says lanes were deleted (D1).
- 19.4 Ensembles and calibration: members run as lone worlds; lanes were measured and deleted
  (D1).
- specs/workbench/SPEC.md Ensembles: lane blocks were deleted; the benchmark figures stay (D1).
- specs/p3/PLAN.md Branch L and Task C1: `EconLanes` was deleted (D1).

## Tests

- The goldens and every test of the scalar path are unchanged; the deleted tests compared lanes
  with the scalar path, which stays.
