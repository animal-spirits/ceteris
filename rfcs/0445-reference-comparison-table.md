# RFC 0445. The equilibrium comparison as a workbench table

Status: accepted
Date: 2026-12-10
Design sections: 14.7
Release: 1.0, P3 (#1028)
Research: [Where the equilibrium comparison is written](../docs/research/reference-comparison-table-2026-12-10.md)

## Summary

ADRs 0584 and 0608 have the UI flag an outcome that does not agree with the reference at the
graded horizon, and RFC 0434 has `ceteris explain --reference` print the verdict per outcome.
The comparison is printed but written nowhere, and analysis reads runs only through the Arrow
IPC outputs (14.8). This RFC writes it as a `workbench/v1` table.

## Decisions

### D1. Where is the equilibrium comparison written?

Options:

- A. Printed only, as today: analysis outside the repository cannot read it, and every reader
  parses the CLI's lines.
- B. As columns of `channel_shares`: each reading repeated on every channel row, keyed by a tick
  the shares do not have, since the shares run to `--ticks` and the comparison to its last
  checkpoint.
- C. As its own `workbench/v1` table `reference_comparison`, written by `explain --reference`
  beside `channel_shares`: one row per (outcome, horizon, month) with branch, baseline, outcome,
  horizon, month, the simulated mean paired effect and its 90% CRN interval (mean, lo, hi), the
  reference effect and the verdict. Horizons are `last_tick` (the run's `--ticks`), `two_year`,
  `predecessor` and `checkpoint` (each month the grading read), `ten_year`, then `graded`, or
  `cap_unsettled` when the cap was reached unsettled (ADR 0608). The verdict is `agrees` or
  `flagged` (ADR 0584); the ten-year row of an outcome that agrees at the graded horizon but not
  there reads `still_adjusting` (ADR 0608). The ratio is not stored: it is mean over reference,
  none where the reference is zero.

Recommendation: C, because analysis reads only the Arrow outputs, the long shape matches the
other tables, and every element of ADR 0608's report is in the rows without a value a reader could
compute differently from the reading.

Decision: C, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-10.
Row: ADR 0609

## Spec changes

- 14.7: `explain --reference` writes the comparison as the workbench table
  `reference_comparison` (ADR 0609).
- specs/workbench/SPEC.md, Outputs: the reference comparison joins the listed tables.

## Consequences

- `workbench/v1` gains one table; no existing table or column changes.
- The app reads the comparison in process through `comparison::rows`, the function that builds
  the table, when it shows the flag (#1147).
