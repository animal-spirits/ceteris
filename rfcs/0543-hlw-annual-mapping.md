# RFC 0543. The annual r* update runs HLW's quarterly model on quarterly aggregates

Status: accepted
Date: 2026-12-22
Design sections: 9.3; money SPEC (Equations: policy rule; Invariants); refines ADR 0681 and the test of ADR 0176
Release: 1.0, P5a (#1314, #1649)
Research: [HLW's quarterly parameters and the annual r* update: time aggregation](../docs/research/hlw-annual-mapping-2026-12-22.md)

## Summary

ADR 0176 has each central bank update r* once a year with a one-sided HLW filter whose variances
are the published ones; ADR 0681 gives each covered bank its own published parameters and every
other bank the United States', mapped to the annual form in `hlw.rs` by a separate study, and
keeps the update off until then. The study finds that HLW's quarterly model has an exact annual
form for z (variance times four under December sampling) and, with a covariance term, for the
trend, but none for the gap and Phillips-curve equations that identify r*: their aggregates carry
MA terms and in-year rate gaps that `hlw.rs`'s shape cannot hold. Measured on the simulated US
model, the analytic annual mapping departs from HLW's own filter on the same data by 0.295 pp
RMSE (0.180 pp for an infeasible oracle fit, a benchmark that minimises the annual equations'
residuals rather than r* error), so it cannot reproduce HLW's published path. The
bank's inputs are monthly, so quarterly aggregates are exact and HLW's model can run verbatim:
the mapping becomes a change of units, ADR 0176's "once a year" holds with four quarterly steps
at each annual update, and ADR 0176's band test becomes an exact replication of the pinned
workbook. HLW's Table 1 omits a_y1, a_y2 and b_π, so every parameter comes from the run behind
the pinned workbook (ADR 0678's vintage). No code changes here; the implementing PR builds it
and switches the update on (#1314 item 3).

## Decisions

### D1. What form does the annual r* update take?

Options:

- A. HLW's quarterly stage-3 model verbatim, fed quarterly aggregates of the bank's monthly
  series; the annual statistics step runs the year's four quarterly steps and the intercept takes
  the fourth quarter's r*. Parameters enter in published form up to units. Exact; four 9-state
  steps a year per bank.
- B. The annual form of `hlw.rs` with an analytic mapping: z and trend exact under December
  sampling (`σ_z,A = 2σ_z`, trend shocks with their covariance), gap AR roots to the fourth power,
  a_r by long-run multiplier, b_π by mean lag (β 1.59 for the US), b_y and σ_π approximate:
  0.295 pp RMSE from HLW's filter on the same data, r* tracking RMSE 1.257 against 1.231.
- C. The annual form with a simulation-fitted (pseudo-true) mapping, a benchmark fitted to the
  equations' residuals with the truth known: 0.180 pp from HLW's filter, coefficients far from the published ones (annual B_y twice b_y), and
  a fit, not a published value, which ADR 0176 rules out.
- D. The annual form on annual means: 0.361 pp from HLW's filter; z and trend not exact either.

Recommendation: A, because it is the only option in which the filter is HLW's filter with HLW's
parameters, as ADRs 0176 and 0681 require, it needs no approximation and so no error to carry,
it makes the replication test exact, and it costs four small filter steps a year.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-22.
Row: ADR 0875

### D2. How are the quarterly observations built from the monthly series?

Options:

- A. As HLW build theirs: the quarter's output `y_q = ln` of the mean of its three monthly real
  value added figures over the base (ADR 0686's base); inflation `π_q = 4 ln(P̄_q / P̄_{q-1})`,
  annualized, with P̄ the quarter's mean of the monthly price level the rule reads; the real rate
  `r_q` the quarter's mean monthly policy rate less the four-quarter moving average of π (this
  quarter and the three before, the window that reproduces the workbook's input series, which the
  implementing PR confirms against the workbook).
- B. End-of-quarter values (the third month's level, rate and price): what `hlw.rs` does at annual
  frequency today; not HLW's data definition for GDP or prices.

Recommendation: A, because it is the data definition HLW's parameters were estimated on (national
accounts quarters, quarterly price levels, a four-quarter expectations proxy), so the parameters
apply to the bank's data without a mapping.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-22.
Row: ADR 0876

### D3. Where do the parameter values come from, and in what units?

Options:

- A. All eleven parameters (a_y1, a_y2, a_r, b_π, b_y, c, σ_ỹ, σ_π, σ_y*, σ_g, σ_z) from the run
  behind the pinned current-estimates workbook that ADR 0678 reads: the workbook's parameter sheet
  where it has one, else HLW's 2023 replication programs, pinned with their checksum, run
  owner-side on the workbook's input sheets. The values go into a curated config table, one row
  per covered economy, a source per value; every other bank takes the United States' row (ADR
  0681). Units as in the table below. Table 1 of HLW (2023) is the published cross-check.
- B. Table 1 of HLW (2023) for what it prints, with a_y1, a_y2 and b_π from the 2017 model's R
  files (Buncic 2021): two vintages and two models, and r*0 (ADR 0678) filtered with other
  parameters.
- C. Re-estimate the model in Rust at the pack build: duplicates HLW's three-stage estimation for
  values they already produce.

Recommendation: A, because one vintage then gives r*0, g0 and the parameters that filtered them,
Table 1's missing a_y1, a_y2 and b_π come from the authors' own run, and the replication test
(D6) proves every value: a wrong one cannot reproduce the workbook's path.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-22.
Row: ADR 0877

The mapping, published quarterly value to the filter's value (fractions; g and r* annualized; y*
and the gap in log units per quarter):

| Parameter | Filter value | United States (Table 1, 2022Q4) | Canada | Euro area |
| --- | --- | --- | --- | --- |
| a_y1, a_y2 | as published | from the pinned run (sum 0.936) | (sum 0.946) | (sum 0.945) |
| a_r | as published | -0.079 | -0.077 | -0.037 |
| b_π | as published | from the pinned run | from the pinned run | from the pinned run |
| b_y | as published | 0.073 | 0.049 | 0.088 |
| c | as published, on annualized g | 1.128 | 1.109 | 0.953 |
| σ_ỹ | published / 100, per quarter | 0.00452 | 0.00579 | 0.00318 |
| σ_π | published / 100, annualized | 0.00787 | 0.01343 | 0.00965 |
| σ_y* | published / 100, per quarter | 0.00500 | 0.00448 | 0.00382 |
| σ_g | published / 100, annual rate as printed; y* steps g/4 | 0.00145 | 0.00109 | 0.00060 |
| σ_z | published / 100, annualized | 0.00118 | 0.00085 | 0.00201 |

The Table 1 column shows the 2022Q4 vintage converted, for cross-checking; the filter takes the
pinned vintage's values, which the implementing PR records beside these. Every bank outside the
three takes the United States' column.

### D4. What does the filter start from?

Options:

- A. The state from ADR 0678 (r*0 and g0 of the quarter before the origin, z0 = r*0 - c g0, the
  trend level at the first observation with a zero gap), inflation lags at pi* and rate lags at
  r*0 as today; the covariance HLW's filtered covariance at that quarter from the D3 run, each
  covered bank its own and every other bank the United States'.
- B. Keep `hlw.rs`'s placeholder covariance (1 pp on y*, 0.5 pp on g and z, in annual units),
  restated per quarter: no source.

Recommendation: A, because the bank's uncertainty at the start is then HLW's own at that date,
from the same run that gives r*0 and the parameters, and it replaces the last unsourced number
in the filter. With `c` free (HLW 2023), z0 uses c g0; ADR 0678's z0 = r*0 - g0 was written for
c = 1 and is restated here.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-22.
Row: ADR 0878

### D5. What happens to HLW's COVID terms?

Options:

- A. Off in a run: d = 0 and κ = 1, so the filter is HLW's model without its 2020 to 2022 terms,
  with the parameters estimated alongside them. A run's world has no stringency index.
- B. Drive d from the run's own shocks: no mapping from a simulated shock to the Oxford
  stringency index HLW use.

Recommendation: A, because the terms are a measurement device for the historical 2020 to 2022
data, zero and one in every other quarter, and the replication test (D6) stops at 2019Q4 where
they vanish.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-22.
Row: ADR 0879

### D6. What test must the implementing PR pass?

Options:

- A. Three tests, fixed now, on the pinned workbook (pack-gated, `CETERIS_PACK`), for the United
  States, Canada and the euro area:
  1. Exact replication: fed the workbook's input series with the D3 parameters and HLW's initial
     state and covariance as their programs set them, the filter's one-sided r*, g and output gap
     equal the workbook's at every quarter from each sample's start to 2019Q4 within 0.01
     percentage point.
  2. Band (ADR 0176's test): started as a run starts at 1999Q4 (D4) and fed 2000Q1 to 2019Q4 at
     the annual cadence, each year-end r* lies within one sample-average standard error of the
     workbook's one-sided r* at that quarter: 1.140, 1.603 and 2.739 pp (HLW 2023 Table 1).
  3. Cadence: r* (the rule's intercept) changes only at the annual update, and a frozen filter
     leaves the goldens unchanged (ADR 0176).
  ADR 0176's test named the United Kingdom, which HLW no longer publish (ADR 0678); it runs on the
  three economies they do.
- B. Only the band test: passes with an annual approximation 0.3 pp off HLW's path and does not
  catch a wrong parameter.

Recommendation: A, because the exact test proves the form, the units and every parameter at
once, and the band test keeps ADR 0176's check on the run's own start.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-22.
Row: ADR 0880

## Spec changes

- Money SPEC, Equations, policy rule: r* is HLW's quarterly model run four quarters at each annual
  update on quarterly aggregates (ADRs 0875, 0876), parameters from the pinned run and its start
  covariance (ADRs 0877, 0878), COVID terms off (ADR 0879); the update stays off until the
  implementing PR lands (ADR 0681).
- Money SPEC, Invariants: the replication, band and cadence tests (ADR 0880); the update stays off
  until all three pass.

## Notes

- Look-ahead: full-sample parameters, and the one-sided r*0 of ADR 0678 filtered with them, use
  data after the 2019 and 2022 origins; HLW's real-time workbook gives vintage estimates. Left for
  its own issue (sealed window, ADRs 0845 to 0849).
- Not verified here: whether the pinned workbook carries a parameter sheet, and the exact window
  of HLW's expectations proxy; the implementing PR checks both against the workbook.

## Corrections

2026-12-22 (#1660, from review of #1658). The study's spike started its filters one trend step
ahead of the true state; rerun with the same seeds, the figures move from 0.294 to 0.295 pp
(analytic mapping), 0.178 to 0.180 pp (oracle) and 0.369 to 0.361 pp (annual means) off HLW's
filter, and the quarterly filter's tracking RMSE from 1.229 to 1.231; no decision changes. The
oracle fit is a benchmark, not the best feasible mapping or a bound, and the summary no longer
calls the analytic mapping the best feasible one. The spec-changes list now names D6's third
(cadence) test. The peg-break restart of the quarterly filter and the values the first
observations read before the origin are decided in RFC 0544 (ADRs 0881, 0882).
