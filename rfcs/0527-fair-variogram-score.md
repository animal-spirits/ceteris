# RFC 0527. The fair ensemble variogram score

Status: accepted
Date: 2026-12-18
Design sections: 15.4
Release: 1.0 (P9 scorer, #1543)
Research: none; the estimators are derived below and checked against the scoringrules
documentation

## Summary

Section 15.4 says the energy and variogram scores "are fair ensemble estimators like the CRPS"
(ADR 0648). ADR 0648 itself fixed the variogram score's estimator as "the ensemble mean of each
pair's difference", the plug-in `mean_k |x_ki - x_kj|^p` inside the square, and
`ceteris_score::metrics::variogram_score` implements that. The plug-in is not fair: for members
drawn independently from a forecast distribution F, with `U = |X_i - X_j|^p` and
`a = |y_i - y_j|^p`,

`E (a - mean_k U_k)^2 = (a - E U)^2 + Var(U) / m`,

so each pair's term is biased upward by `Var(U) / m` and a model scores worse at 32 members than
at 64, the flaw RFC 0463 D2 rejected for the energy score. The VAR benchmark's variogram score is
exact (ADR 0820), so the bias also tilts every model-against-benchmark comparison. This RFC
replaces the plug-in by the unbiased estimator and amends ADR 0648.

## Decisions

### D1. Which estimator does the ensemble variogram score use?

Options:

- A. Keep the plug-in and drop "fair" for the variogram score in 15.4: the score then depends on
  the member count, and the model's score is compared with an exact benchmark score that lacks
  the `Var(U) / m` term.
- B. The U-statistic estimator. Expanding the square, `(a - E U)^2 = a^2 - 2 a E U + (E U)^2`,
  and `(E U)^2 = E U_k U_l` for independent members `k != l`, so per ordered pair
  `a^2 - 2 a mean_k u_k + sum_{k != l} u_k u_l / (m (m - 1))`, with
  `sum_{k != l} u_k u_l = (sum_k u_k)^2 - sum_k u_k^2`. Its expectation is the score of F for
  every `m >= 2`. The scoringrules documentation's fair variogram score,
  `(1/m) sum_k (u_k - a)^2 - sum_k sum_l (u_k - u_l)^2 / (2 m (m - 1))` per pair, expands to
  the same expression. Like the fair CRPS and energy score it can be negative for a small
  ensemble; the score needs at least two members.

Recommendation: B, because it is the estimator 15.4 already names, it makes the model's score
independent of its member count as ADR 0648 requires of the energy score and the CRPS, and it
makes the comparison with the exact benchmark score of ADR 0820 like for like. Order 0.5, every
ordered pair, unit weights and sorted members stay as ADR 0648 set them.

Decision: B, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0832

## Spec changes

- 15.4: the forecasts paragraph says the variogram score is the U-statistic estimator, unbiased
  at any member count, and cites ADR 0832 beside ADR 0648.

## Tests

`crates/ceteris-score/tests/metrics.rs`, pass numbers fixed before the first run: a
three-member score by hand (4/3 at unit weights, 10/3 with weights 2 and 3, unchanged by a common
shift, and -2/3 where the outcome sits on the members, within 1e-14); the score of six members
equal to the mean score over all of its 2-member and all of its 3-member subsets (1e-12), which
holds only for an unbiased estimator; and the existing tests (member order, the variogram
score's relative gain on a wrong dependence above four times the energy score's) unchanged.
