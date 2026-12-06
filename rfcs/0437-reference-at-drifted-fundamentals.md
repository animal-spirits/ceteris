# RFC 0437. The tariff comparison's reference at the drifted fundamentals of the tick read

Status: accepted
Date: 2026-12-06
Design sections: 14.7
Release: 1.0, P3 gate item 6 (#1038, #171)
Research: [The tariff comparison against a reference with no drift: what to hold equal](../docs/research/c4-drifted-reference-2026-12-06.md)

## Summary

RFC 0434 compares the J2 tariff with the reference equilibrium of the data state, while the agent
model runs with the initial drift (ADR 0103) moving each country's A and fixed factor from the
first tick. #1030 measured that this difference in inputs carries the gate's mean-wage failure
(0.620 of the reference at month 144). This RFC solves the reference, baseline and branch, at the
drifted fundamentals of the tick each effect is read at, as ADR 0243's moving reference already
does for the trend path, and leaves the outcomes, horizon and criterion of RFC 0434 unchanged.
The change is made after results. On the CI pack it takes the graded mean wage to 1.008 and moves
the failure to China output under the prior draws (2.007 [1.445, 2.650]; 0.958 without draws,
#1041); without draws at month 504 every outcome is within 1.1%.

## Decisions

### D1. At which fundamentals is the reference solved?

Options:

- A. The data state, with the comparison's runs drift off: like for like, but grades a model the
  gate does not run (drift is on by default and calibrated, ADR 0103).
- B. The drifted fundamentals of the tick the effect is read at: each country's A and L0 at
  `drift_factors` of that tick ([alpha phi, phi]), its value of non-employment at the A
  multiplier, as the agent model grows its floor; baseline and branch alike, from the same data
  state otherwise.
- C. The data state, as registered, reading the gap as the drift's: the gate then fails on a
  difference in inputs.
- D. A dynamic reference along the drift path under foresight (Caliendo, Dvorkin and Parro 2019):
  ADR 0103's target, which needs forward-looking saving and investment the reference lacks.

Recommendation: B, because it compares the model as it runs with an equilibrium of the same
fundamentals, extends ADR 0243's moving reference to the initial drift, and changes no outcome,
horizon or criterion (ADRs 0581, 0582, 0584). Measured: without draws it agrees within 1.1% at
month 504 on every outcome, and growing the floor with the drift is what closes the wage (0.916
with the floor at the data state, 1.003 with it grown). D stays the 1.x target.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-06.
Row: ADR 0594

### D2. Which tick does each comparison use?

Options:

- A. Each effect's own read tick: the graded long run at month 144 for J2 (P195), the short-run
  report at month 48, `explain --reference` at the run's last tick. The nesting check (ADR 0583)
  takes its world's own drift, which its harness sets off, so its reference is unchanged.
- B. One tick for every read, the graded horizon: the month-48 report would set a short-run
  effect against an equilibrium of fundamentals eight years later.

Recommendation: A, because a reference stands for the equilibrium of the fundamentals at the date
it is compared with.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-06.
Row: ADR 0595

## Against the registered design

RFC 0434 fixed the comparison before any run. This RFC changes what the reference is solved at,
after #1030's runs, and says so. ADR 0584's test, P195's horizon and P197's band are unchanged, and
the change does not pass the gate: it moves the failure from the mean wage to China output under
the prior draws, which #1041 takes up.

## Spec changes

- 14.7, Equilibrium comparison: the reference is solved at the drifted fundamentals of the tick
  each effect is read at (ADRs 0594, 0595).

## Implementation

- `comparison::solve_pair` takes the drift multipliers of the tick read and applies them to the
  reference inputs of both equilibria: `ent_a` and `ent_l0` by the country's [alpha phi, phi],
  `nonemployment` by alpha phi.
- `p3_reference_ci` solves one pair per read tick (48 and 144); the nesting check passes its
  world's multipliers (ones). `ceteris explain --reference` passes the run's last tick.
- `tests/perf/p3-gate.md` records the new table beside #1030's.

## Tests

- `ceteris-calibrate` comparison: with drift off the drifted inputs equal the data state's; with
  drift on, an enterprise's `ent_a` and `ent_l0` and its province's `nonemployment` carry its
  country's multipliers.

## As built

- `ceteris_reference::path::at_drift` applies the multipliers to the reference inputs, beside
  ADR 0243's `at_month`; `comparison::solve_pair` takes them and refuses a count that is not the
  pack's countries; `p3_reference_ci` solves one pair per read tick; `ceteris explain --reference`
  passes the run's last tick.
- On the CI pack the table matches the study's: month 144, the mean wage 1.008, China output
  2.007 (flagged, #1041); the nesting check is unchanged. `tests/perf/p3-gate.md`.
