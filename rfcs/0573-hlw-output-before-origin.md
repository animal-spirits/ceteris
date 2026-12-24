# RFC 0573. Output before the origin on the bank's trend

Status: accepted
Date: 2026-12-24
Design sections: 9.3; money SPEC (Equations: policy rule); amends ADR 0882
Release: 1.0, P5a (#1314)
Research: measured on the quarterly filter of #1314 (below)

## Summary

ADR 0882 fills in what a bank's neutral-rate filter reads before the run begins. It sets 1999Q4's
price level two months of target inflation below January 2000's, so a steady path reads the target
from the first quarter. Output it leaves at January's level, with no gap. A bank that starts with
trend growth `g0` then expects 2000Q1 a quarter of growth above January, while the quarter's middle
month is only one month above it. The filter reads the difference, `g0/6`, as a slump and lowers r*.

## Decision

### D1. What output do the quarters before the origin have?

Measured with output growing at `g0`, prices at the target and the rate at r* + pi*, so that the
right answer is no change in r*. The parameters are HLW's United States values and the start
covariance a stand-in (`hlw::tests::estimate`), since HLW's own is not in the pack yet (#1677).

| g0 | Largest error in r* | Reached in | Error after 20 years |
| --- | --- | --- | --- |
| 2% | -0.055 pp | year 4 | -0.010 pp |
| 4% | -0.109 pp | year 4 | -0.019 pp |
| 8% | -0.218 pp | year 4 | -0.039 pp |

Options:

- A. As ADR 0882 does for prices: 1999Q4 lies two months of `g0` below January 2000, and 1999Q3 and
  1999Q2 a further quarter of `g0` each, with trend output equal to output. The error falls below
  0.0005 pp.
- B. As ADR 0882 says: the base in every quarter. The error is 5 to 20 times the 0.01 pp the
  replication test allows.

Recommendation: A, because output and prices then follow one rule, and a bank whose economy does
what it expects learns nothing.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0969

## Spec changes

- Money SPEC, Equations, policy rule: output before the origin.
- The band test of ADR 0880 is unaffected: it reads 1999's output from the workbook.
