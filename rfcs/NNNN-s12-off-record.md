# RFC NNNN. S12 stays off, and the one-year level is filed against theta

Status: accepted
Date: 2026-12-11
Design sections: 15.7, 17.1 (P01, P53), 17.2 (S12); applies ADR 0590
Release: 1.0, before the P4 gate, where the short-run band first binds (ADR 0365); #1140
Research: [S12 stays off: the one-year level, filed against theta](../docs/research/s12-off-record-2026-12-11.md)

## Summary

ADR 0590 keeps S12 off unless the full pack passes 15.7's short-run free moment, and files the
level against theta if it does not. On the full pack at instant adjustment the model's own run
of BLP-N's projection reads 7.835 at one year, against the band [0.5, 1.5] (#200, main 2b546b1,
2026-12-06). With quantity weights (RFC 0458) the CI pack's fit finds a rate, but the one-year
level is still 2.810, because rho shapes the path and the ten-year level stays near 7.8 (#1214,
2026-12-11). V1 nesting with S12 on also fails above a half-life of 2 to 4 months (#1213). So S12
stays off. The spec does not yet say so: 17.2 has no S12 row, P53's value names a half-life the
code does not use, and the level is not filed. This RFC writes the record and keeps theta at its
sources.

## Decisions

### D1. What does filing the level against theta do to P01?

Options:

- A. Rescale theta (P150) so the ten-year level meets BLP-N's 2.12: moves every golden, the
  gravity and welfare gates and P01's sources, on one moment that BLP-N place below the
  literature's usual range.
- B. P01 keeps its sources. Its row and 15.7 record the miss with the full pack's figure, commit
  and date: the level is P01's, not P53's, and stands as a disagreement between P01's sources
  and BLP-N's long-run level. A change to P01 is a calibration RFC that weighs this moment
  against the gates that fix theta.
- C. Change ADR 0587's measurement: nothing found supports it, and ADR 0517 fixed the comparator
  before any run.

Recommendation: B, because P01 rests on tariff-based gravity estimates of the kind BLP-N call
typical (Caliendo and Parro 2015; the model's PPML, ADRs 0022, 0503 to 0505), the gates that
score theta pass at those values, and BLP-N describe their own long run as smaller than typical.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-11.
Row: ADR RRRR

### D2. How does 17.2 list S12?

Options:

- A. No row (status quo): the register's switch table omits a switch the code has.
- B. A row: sourcing inertia (ADRs 0027, 0633, 0634), off by default under ADR 0590, rho = 1 for
  every class; on in the lab at P53's rate.

Recommendation: B, because 17.2 is the list a robustness claim checks against.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-11.
Row: ADR SSSS

### D3. What value does P53 show?

Options:

- A. "Half-life 24 months until the fit" (status quo): no run uses it.
- B. rho = 1 (instant adjustment) while S12 is off; prior half-life 12 to 48 months; the full
  pack's fit becomes the value only when ADR 0590's test passes.

Recommendation: B, because the register states the values the code runs with.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-11.
Row: ADR TTTT

## Not decided here

From the P4 gate the short-run free moment is a hard gate (ADRs 0364, 0365). With S12 off it
fails at 7.835. A waiver of that gate, or a change to its band, goes to the lead with the gate;
this RFC changes neither.

## Spec changes

- 15.7, free-moment gates: S12 is off and the one-year level is filed against P01 (ADR RRRR).
- 17.1, P01: the filed miss (ADR RRRR).
- 17.1, P53: the value is rho = 1 while S12 is off (ADR TTTT).
- 17.2: the S12 row (ADR SSSS).

## Pass criteria

`ceteris-rows check` passes, and no golden moves (no code path changes).
