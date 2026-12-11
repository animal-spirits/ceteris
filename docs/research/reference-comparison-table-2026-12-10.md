# Where the equilibrium comparison is written

Date: 2026-12-10. Issue: #1028. Feeds RFC 0445.

## Question

ADRs 0584 and 0608 have the UI flag an outcome that does not agree with the reference at the
graded horizon, and show "still adjusting" at the ten-year mark for one that agrees only later.
RFC 0434 D4 has `ceteris explain --reference` print the verdict per outcome, which it does since
#1136 and #1134. Nothing writes the comparison: the CLI prints it, the gate test asserts it, and
the workbench tables (`workbench/v1`, specs/workbench/SPEC.md "Outputs") do not hold it. Should
the comparison be written as a table, and in what shape?

## What reads it

- Analysis outside the repository reads runs only through the Arrow IPC outputs (spec 14.8 and
  19: "analysis tools read runs only through Arrow IPC outputs"); a printed line is not one.
- The app's Why panel (W4, `app/src/why.rs`) runs its channel shares in process and reads no file,
  so it needs the comparison as a library result, which `comparison::grade` already is.
- The P3 gate (`p3_reference_ci`) reads the comparison in process and writes its table into
  `tests/perf/p3-gate.md` by hand.

## The shape of the report

ADR 0608 fixes what is reported: the two-year and ten-year effects, the graded horizon, each
outcome's ratio and verdict there, and whether the cap was reached unsettled. The grading also
reads every checkpoint from the predecessor on, and the CLI reads the run's last tick. Each of
these is one reading per outcome: the ensemble mean paired effect with its 90% CRN interval, and
the reference effect. The verdict follows from the reading by ADR 0584, except "still adjusting",
which compares two horizons, and the unsettled state, which comes from ADR 0607's rule over the
whole path.

The existing tables are long: one row per (branch, outcome, channel) in `channel_shares`, per
(branch, outcome, tick) in `effects`. The same shape for the comparison is one row per (outcome,
horizon, month read), with the simulated mean and interval, the reference effect and the
verdict. The ratio is left out: it is mean over reference, and none where the reference is zero,
so a reader computes it from the row. The unsettled state goes in the graded row's horizon name,
and "still adjusting" in the ten-year row's verdict, where ADR 0608 puts the mark.

Columns on `channel_shares` instead would repeat each comparison reading on every channel row and
key it by a tick the shares do not have; the shares come from runs to `--ticks`, the comparison
from runs to the last checkpoint.

## Finding

Write the comparison as its own `workbench/v1` table, `reference_comparison`, one row per
(outcome, horizon, month): horizons `last_tick`, `two_year`, `predecessor`, `checkpoint` (each month
the grading read), `ten_year`, then `graded`, or `cap_unsettled` when the cap was reached
unsettled; verdict `agrees`, `flagged`, or `still_adjusting` on the ten-year row. A month read
under two horizons (the ten-year checkpoint, the graded one) has a row under each, so a reader
filters by horizon alone.
