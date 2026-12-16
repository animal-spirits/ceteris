# RFC 0500. What the border x10 row of RFC 0350 reads

Status: accepted
Date: 2026-12-14
Design sections: 15 (free-moment gates); ADRs 0364, 0268, 0407, 0426
Release: 1.0, P5b (#1386, for the D3 x10 rows of RFC 0353, #588, and #985's acceptance run)
Research: none (two readings of an accepted band, each settled by the rows it follows)

## Summary

RFC 0350's border x10 row (ADR 0364) reads "survives 1,500 ticks, index <= 1.07, welfare gain
within 0.5x to 2x of the ACR prediction". The pack benchmark prints only the ticks and the largest
price move, and stops at 1,200 ticks, so a run that survives is unmeasured. The row names an index
and a welfare comparison without saying which index, at which ticks, or how one band applies to a
welfare change per country. This RFC fixes both readings so the benchmark can print them and the
D3 comparison script can score them. It changes no band and no horizon: 1,500 ticks is the row's.

## Decisions

### D1. Which index, read when?

Options:

- A. The world price index in the numeraire over its value at tick 0, at every tick to 1,500,
  the row met when its maximum is at most 1.07: the reading of the ADR 0228 gate (ADR 0407) and of
  each member of the x10 ensemble (ADR 0426).
- B. The same index at tick 1,500 only. A run that rises past 1.07 and comes back would pass,
  which the gate of ADR 0407 does not allow.

Recommendation: A, because the x10 row and the ADR 0228 gate score the same shock against the
same 1.07, and one reading keeps their numbers comparable.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR 0765

### D2. Which welfare statistic is held to 0.5x to 2x of ACR?

Options:

- A. Per country, the model's province-weighted welfare change over the province-graded
  input-output ACR prediction (ADR 0268), over the ICIO countries with |ACR| above 1e-4 and both
  finite; the row met when the median ratio is in [0.5, 2]. The wrong-sign count, p10 and p90 are
  printed beside it and not scored. This is the ACR-IO row's set, forms and statistic (ADR 0364),
  with the x10 band in place of [0.8, 1.25].
- B. One world ratio: base-income-weighted welfare over base-income-weighted ACR. Countries of
  opposite sign cancel, so a world ratio inside the band can hide every country outside it.
- C. Every graded country in [0.5, 2]. A country whose ACR is just above the 1e-4 floor turns a
  small absolute gap into a ratio far outside the band, so the row would fail on noise.

Recommendation: A, because it reads the x10 shock with the measure the x1.1 shock is already gated
on, so the two rows differ only in the shock and the band.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR 0766

## Spec changes

- 15 (free-moment gates): the border x10 band names its index (D1) and its welfare statistic
  (D2). ADRs 0765, 0766.

## Implementation

`benchmark::run_indexed` runs the pack tick by tick and returns the largest world price index over
its tick-0 value beside the outcome; `benchmark::run` is it without the index.
`border_x10_is_reported` runs the base and x10 to 1,500 ticks and prints the index and the D2
statistic on its `border x10:` line; `scripts/pack_validation_compare.py` reads both. The pack
benchmark is one run; the ensemble scoring of ADR 0426 is unchanged. #985's acceptance text read
1,200 ticks; the row's 1,500 stands.
