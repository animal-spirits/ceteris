# RFC 0526. Scorecard comparison tests across countries

Status: accepted
Date: 2026-12-18
Design sections: 15.4
Release: 1.0 (P9 Branch C, #1541)
Research: none; the papers read for this RFC are cited below

## Summary

ADRs 0817 and 0818 fixed the Diebold-Mariano and Giacomini-White tests on one loss series in
time order, and PREREGISTRATION.md section 4 applies them per variable and horizon. The
scorecard has two rolling origins on S (2005 and 2010) and horizons of 1 to 3 years, so one
country's series holds at most two losses per horizon: both tests refuse (`T > h`, and
`T > tau + 1` for Giacomini-White), and no test on so few points has a size anyone can trust
(#1541). This RFC fixes how the scorecard tests the model against each benchmark across
countries, before any score is read.

The scorecard has many countries and few origins, and the countries' losses share each target
year's shocks: a global recession moves every country's forecast error at once. A test across
countries must not read those shared shocks as independent evidence. The loss is the score the
row names (CRPS for the macro targets) and `d = model - benchmark`, negative where the model
scores better.

## Decisions

### D1. Which test does the scorecard read per origin and horizon?

Options:

- A. The cross-section test of Qu, Timmermann and Zhu (2023, eq. 10, `Q^e`) on one origin's
  country differentials: `sqrt(n) dbar / sqrt(sum_i (d_i - dbar)^2 / n)`, referred to the
  standard normal as the number of countries grows. Its null is equal expected loss given the
  target year's realized common shocks (their eq. 5), so a shared shock is held fixed rather
  than averaged over, and the test needs a single cross-section. Run per variable, benchmark,
  origin and horizon, with Bonferroni across the origins and horizons of one variable and
  benchmark (six tests on S). Refused below 10 countries, the smallest cross-section in their
  Monte Carlo, and where the differentials do not vary.
- B. A pooled panel Diebold-Mariano test with a variance robust to cross-sectional dependence,
  Driscoll-Kraay as in test S(3) of Akgun, Pirotte, Urga and Yang (2024): its variance is a
  time-series variance of the cross-sectional means, consistent only as the number of periods
  grows, so with two origins it rests on two observations.
- C. A pooled test that treats countries as independent, as in Pesaran, Schuermann and Smith
  (2009): under strong common shocks it is badly oversized (48% at a nominal 5% in Akgun et
  al.'s Table 1, `T = 10`).
- D. Per-country tests over the origins: two losses per horizon, refused by ADRs 0817 and 0818.

Recommendation: A. It is the only option whose asymptotics hold with the scorecard's shape,
many countries and one period at a time, and its conditional null answers the question the
data can answer: did the model forecast better than the benchmark in that year, given what
happened. B and C need many periods or no common shocks, D needs a long series. Countries enter
in ISO-code order and the sums run in that order; a country without both scores is dropped and
counted in the report. The test assumes the countries' errors are independent once the common
shocks are fixed; regional shocks beyond them are not modelled, because the cluster form of
their section 3.2 needs many clusters and the pack's regions are few. The derivations use
squared error; reading them for the CRPS differential, which has the same structure (a
per-country mean of a loss difference), is this RFC's inference.

Decision: A, recommended, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0829

### D2. What tests the model across origins, averaged over the shocks?

Options:

- A. The time-block t-test of Qu, Timmermann and Zhu (2024, eq. 9), each origin one block:
  `R_j = sqrt(n_j) dbar_j`, statistic `sqrt(K) Rbar / s` with `s^2` the sample variance of the
  `R_j`, referred to Student's t with `K - 1` degrees of freedom. It holds its size with a fixed
  number of blocks, down to two (their Theorem 2, at levels up to 0.083), and a common shock
  inside a block is part of that block's mean. Reported per variable, benchmark and horizon,
  marked low power, and never a pass rule: at `K = 2` it rejects at 5% only beyond 12.71.
- B. No unconditional test until the scorecard has more origins.

Recommendation: A. It is the one valid test of the unconditional question at two or three
origins, and reporting it, with its power stated, shows whether the per-origin results agree
in sign. The origins are five years apart and the horizons at most three, so no target year is
shared between blocks, which their condition of uncorrelated blocks needs.

Decision: A, recommended, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0830

### D3. What becomes of the Giacomini-White column?

Options:

- A. The scorecard reports no Giacomini-White test for the macro targets. The conditional
  question it asks, whether the model's past relative performance predicts its next, needs a
  time series of differentials, and neither paper above gives a panel form for few periods.
  `compare::giacomini_white` and `compare::diebold_mariano` stay in the crate for a single long
  loss series; none is on the scorecard.
- B. Run it on the cross-sectional mean differentials: two or three points, refused.

Recommendation: A. A test the data cannot support is removed from the row rather than shown as
refused in every cell.

Decision: A, recommended, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0831

## Spec changes

- 15.4: the comparison sentence names the cross-section test per origin and the time-block
  t-test across origins (ADRs 0829, 0830), and that the Giacomini-White test is not on the
  scorecard (ADR 0831).
- PREREGISTRATION.md section 4: the macro row's metric names the two tests; a note fixes the
  Bonferroni family and that neither test is a pass rule.
- `specs/score/SPEC.md`: Equations gain both tests; the open question on #1541 is closed; Test
  plan gains the hand values and sizes.

## References

- Qu, R., Timmermann, A. and Zhu, Y. (2023). Comparing forecasting performance in
  cross-sections. Journal of Econometrics 237(2).
- Qu, R., Timmermann, A. and Zhu, Y. (2024). Comparing forecasting performance with panel
  data. International Journal of Forecasting 40(3), 918-941.
- Akgun, O., Pirotte, A., Urga, G. and Yang, Z. (2024). Equal predictive ability tests based on
  panel data with applications to OECD and IMF forecasts. International Journal of Forecasting
  40(1), 202-228.
- Pesaran, M. H., Schuermann, T. and Smith, L. V. (2009). Forecasting economic and financial
  variables with global VARs. International Journal of Forecasting 25(4), 642-675.
- Ibragimov, R. and Mueller, U. K. (2010). t-statistic based correlation and heterogeneity
  robust inference. Journal of Business and Economic Statistics 28(4), 453-468.
