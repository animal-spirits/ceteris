# RFC 0521. Forecast comparison tests: Diebold-Mariano and Giacomini-White

Status: accepted
Date: 2026-12-18
Design sections: 15.4
Release: 1.0 (P9 Branch C, #1503)
Research: none; the papers read for this RFC are cited below

## Summary

ADR 0052 and PREREGISTRATION.md section 4 compare the model's CRPS with each benchmark's by the
Diebold-Mariano and Giacomini-White tests, per variable and horizon. Neither row fixes the
variance estimator, the small-sample correction, the reference distribution or the
Giacomini-White test function, and `ceteris-score` has neither test (#1503). This RFC fixes all
four, so the scorer can be built and the pass rules read before any score exists.

Both tests take two loss series in time order and their differential `d_t = model_t -
benchmark_t`, negative where the model scores better; the loss is the score the row names (CRPS
for the macro targets).

## Decisions

### D1. Which Diebold-Mariano statistic, variance and reference distribution?

Options:

- A. The statistic of Diebold and Mariano (1995) with the long-run variance summed over
  autocovariances up to lag `h - 1` with equal weights, `V = g_0 + 2 sum_{k=1}^{h-1} g_k`
  (an optimal `h`-step forecast error is at most MA(h - 1)), times the correction of Harvey,
  Leybourne and Newbold (1997), `sqrt((T + 1 - 2h + h (h - 1) / T) / T)`, referred to Student's
  t with `T - 1` degrees of freedom. Where `V` is not positive the test is refused and the
  report shows it as not defined.
- B. As A, but where `V` is not positive fall back to `h = 1` (`V = g_0`), as R's
  `forecast::dm.test` does with a warning.
- C. A Newey-West (1987) Bartlett variance with lag `h - 1`, always positive, referred to the
  standard normal, with no small-sample correction.

Recommendation: A. Harvey, Leybourne and Newbold derived their correction for the
equal-weight truncated variance and showed the uncorrected test oversized at small `T`, which
is the scorecard's case (rolling origins 2005 and 2010, horizons 1 to 3 years). The corrected
test against `t(T - 1)` is the form the comparable-model study uses (Poledna et al. 2023,
`docs/research/comparable-model-benchmarks-2026-12-01.md`), so our figures read beside theirs.
C changes the estimator the correction was derived for and loses the small-sample fix. B drops
the autocovariances that made `V` negative and so can overstate significance; a refusal is
honest, and is a row in the report (RFC 0314 D3).

Decision: A, recommended, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0817

### D2. Which Giacomini-White test function and variance?

Options:

- A. Test function `(1, d_{s-tau})`, a constant and the last loss differential known when the
  forecast scored at `s` was made, so `n = T - tau` pairs `z_s = (d_s, d_{s-tau} d_s)`; variance
  the uncentred second moment at `tau = 1` (Giacomini and White 2006, Theorem 1) and, beyond
  one step, Newey-West Bartlett weights `1 - j / tau` on the uncentred lagged moments up to lag
  `tau - 1`; Wald statistic `n zbar' Omega^-1 zbar` against chi-square with 2 degrees of
  freedom. Refused where `Omega` is not positive definite.
- B. The constant alone: the unconditional test, which is Diebold-Mariano with another variance
  and adds nothing to D1.
- C. A richer test function, adding business-cycle indicators known at the origin.

Recommendation: A. The constant and the lagged differential are the test function of Giacomini
and White's own application; they ask whether the model's past relative performance predicts
its next, which is the conditional question the unconditional test cannot ask. C needs series
the scorer does not hold and more degrees of freedom than the scorecard's short samples carry;
a later RFC can add it. At `tau = 1` the statistic equals `n R^2` of the uncentred regression of
a vector of ones on `z`; the hand value of the test at `tau = 1` matches both forms.

Decision: A, recommended, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0818

## Spec changes

- 15.4: the macro benchmarks paragraph names the two tests (ADRs 0817, 0818).
- `specs/score/SPEC.md`: Equations gain both tests; Test plan gains `tests/compare.rs`; the
  open question on how the scorecard forms the series is filed as an issue.

## References

- Diebold, F. X. and Mariano, R. S. (1995). Comparing predictive accuracy. Journal of Business
  and Economic Statistics 13(3), 253-263.
- Harvey, D., Leybourne, S. and Newbold, P. (1997). Testing the equality of prediction mean
  squared errors. International Journal of Forecasting 13(2), 281-291.
- Giacomini, R. and White, H. (2006). Tests of conditional predictive ability. Econometrica
  74(6), 1545-1578.
- Newey, W. K. and West, K. D. (1987). A simple, positive semi-definite, heteroskedasticity and
  autocorrelation consistent covariance matrix. Econometrica 55(3), 703-708.
