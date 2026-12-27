# RFC 0544. The quarterly r* filter's peg-break restart and its values before the origin

Status: accepted
Date: 2026-12-22
Design sections: 9.3, 15.4; money SPEC (Equations: policy rule; Invariants); refines ADRs 0876, 0878 and 0880 and the restart of #1308
Release: 1.0, P5a (#1314, #1660)
Research: [HLW's quarterly parameters and the annual r* update: time aggregation](../docs/research/hlw-annual-mapping-2026-12-22.md)

## Summary

RFC 0543 moves the annual r* update to HLW's quarterly model (ADR 0875) on quarterly aggregates
of the bank's monthly series (ADR 0876). Two rules written for the annual form do not carry
over. A broken peg's filter restarts "with that year's observation as both lags" (#1308), but the
quarterly model has two output lags, two real-rate lags and four inflation lags. And the first
observations read values from before the origin that a run does not have: 2000Q1's inflation
needs 1999Q4's mean price level, the four-quarter averages in the real rates of 2000Q1 to 2000Q3
need 1999's inflation, and the gap and Phillips-curve equations of 2000Q1 need 1999's output,
real rates and inflation. ADR 0878 starts a run with inflation lags at pi* and rate lags at r*0,
but names no price level, and ADR 0880's band test does not say where its pre-origin values come
from. Found in review of PR #1658 (#1660). This RFC decides both; the fallback intercept and the
restart's timing stay as #1308 set them.

## Decisions

### D1. How does the quarterly filter restart when a peg breaks?

Options:

- A. At the first annual update after the break, as today: the intercept stays at the fallback
  rule's r* that year, the filter runs no quarterly step, and it restarts from that r* with the
  trend growth it held when frozen, z = r* - c g (ADR 0878's relation), and HLW's start
  covariance (ADR 0878). That year's four quarterly observations, which the bank builds under the
  peg as well (ADR 0876), become its lag history: output and real-rate lags from the fourth and
  third quarters; the four inflation lags from the fourth (π_{t-1}) and the third, second and
  first (the lags 2 to 4 that HLW's π̄ averages); trend output at the fourth, third and second
  quarters equal to output there, a zero gap; g and z and their lags at their restart values. It
  learns from the next year's four quarters.
- B. The fourth quarter's observation copied into every lag, today's annual rule read literally:
  invents a flat in-year history for inflation and the real rate when the actual quarters are in
  hand, so the first Phillips-curve residual reads the fourth quarter's inflation for lags 2 to 4.
- C. Run the break year's four quarters from the restart: the filter learns from data of the peg
  period and the intercept moves at the restart update, which changes #1308's timing.
- D. As A, but with the frozen covariance propagated through the frozen quarters (the Kalman
  treatment of missing observations; Durbin and Koopman 2012, section 4.10, cited from memory):
  the restart replaces z by the rule's r* and y* by observed output, so the propagated covariance
  describes estimates the restart discards, and it needs filter state that moves while the filter
  is frozen, which ADR 0880's frozen-filter check rules out.

Recommendation: A, because every lag the quarterly model reads is then an observation the bank
actually made, the restart is a start of the same kind as a run's (ADR 0878: state from a rule
value at a zero gap, HLW's start covariance), and the intercept and timing stay those of #1308.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-22.
Row: ADR 0881

### D2. What do the first observations read before the origin?

Options:

- A. In a run, 1999Q4's mean price level is the first month's (January 2000) level times
  `exp(-pi*/6)`, the two months from 1999Q4's mid-point (November) to January at pi*, so a price
  path rising steadily at pi* gives 2000Q1 an inflation of pi*; 1999's quarterly inflation is
  pi*, both in the 2000Q1 lags and in the four-quarter averages of 2000Q1 to 2000Q3; the 1999Q3
  and 1999Q4 real rates are r*0 and output there sits at the base with trend output at a zero gap
  (ADR 0878's start, named here). The band test of ADR 0880 is fed the workbook's input series,
  so every pre-origin value it needs (1999's output, real rates and inflation in the lags, and
  the 1999 inflation the 2000Q1 to 2000Q3 averages read) comes from those series, and only the
  state and covariance come from a run's start (ADR 0878). The replication test is fed the
  workbook's full input series, from the first quarter HLW's programs read, which supplies each
  sample's first lags.
- B. The first month's level as 1999Q4's mean, the convention of today's annual rule (which takes
  the first month's level as the previous December's): on a steady path at pi* the 2000Q1
  inflation reads pi*/3, and the error enters the first observation and three four-quarter
  averages.
- C. Drop 2000Q1 and observe from 2000Q2: the first annual update runs three quarters, against
  ADR 0875's four.
- D. The band test with a run's stand-in lags (pi*, r*0) on the workbook's data: the same 1999
  inflation would be pi* in the lags and the workbook's in the averages.

Recommendation: A, because on a steady path at the target it reproduces the target exactly, as
ADR 0878's pi* lags already assume, it keeps the four quarters of ADR 0875 in the first year,
and the band test then reads one source for every observed value and a run's start only where
the run has no data.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-22.
Row: ADR 0882

## Spec changes

- Money SPEC, Equations, policy rule: the values the first observations read before the origin
  (ADR 0882) and the quarterly filter's restart when a peg breaks (ADR 0881).
- Money SPEC, Invariants: the replication test fed the workbook's full input series and the band
  test's pre-origin values from the workbook (ADR 0882).
