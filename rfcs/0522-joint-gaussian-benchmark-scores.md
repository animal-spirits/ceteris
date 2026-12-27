# RFC 0522. Scoring the VAR benchmark's joint forecast by the energy and variogram scores

Status: accepted
Date: 2026-12-18
Design sections: 15.4
Release: 1.0 (P9 scorer, #1504)
Research: none; the papers read for this RFC are cited below

## Summary

ADR 0647 scores a country's joint forecast of GDP growth, inflation and unemployment by the
energy score and the variogram score, and ADR 0648 fixes their ensemble estimators. The VAR(1)
benchmark of ADR 0793 forecasts the same three variables as a joint Gaussian
(`benchmark::JointNormal`), which has no members, so neither score applies to it yet (#1504).
This RFC fixes how each is computed for a joint Gaussian, so the benchmark is scored beside the
model.

## Decisions

### D1. How is the energy score of a joint Gaussian computed?

The score is `E||X - y|| - E||X - X'|| / 2`. For more than one variable neither expectation
has a closed form: `||X - y||` is the norm of a non-central Gaussian, whose mean is a
generalised chi distribution's with no elementary expression unless the covariance is a
multiple of the identity, and Gneiting et al. (2008) evaluate it by Monte Carlo.

Options:

- A. Numerical cubature over the three-dimensional Gaussian: the norm is not smooth at `y` and
  at the origin, so Gauss-Hermite rules converge slowly, and the error has no simple bound.
- B. Simulation with fresh draws per forecast: unbiased, but each forecast carries its own
  Monte Carlo noise, so two benchmarks or two origins differ by noise as well as by skill.
- C. Simulation with common random numbers: a fixed set of `m = 2^14` standard normal draws
  `z_k` from the project's Philox generator at a fixed seed, `X = mean + L z` with `L` the
  Cholesky factor of the covariance, and `X - X' = sqrt(2) L z` from the same draws, so each
  term is a mean of `m` values and unbiased; the result is a pure function of the forecast and
  the outcome. A covariance that is not positive definite is refused.

Recommendation: C, because it is unbiased like the model's fair estimator (ADR 0648), costs
`m d^2` operations with no pairwise sum, and the same draws for every forecast make score
differences free of independent noise (common random numbers; Glasserman 2004, chapter 4). At
`m = 2^14` the standard error is about 0.3% of the score: for `N(0, I_3)` at the origin it is
`(1 - 1/sqrt 2) sd(||Z||) / sqrt(m) = 0.0015` against a score of 0.467.

Decision: C, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0819

### D2. How is the variogram score of a joint Gaussian computed?

The score needs `E|X_i - X_j|^p` for each ordered pair, and `X_i - X_j` is Gaussian with mean
`mu_i - mu_j` and variance `s^2 = S_ii + S_jj - 2 S_ij`.

Options:

- A. The draws of D1 and the ensemble mean, as for the model's members: Monte Carlo error where
  an exact value exists.
- B. The closed form of the absolute moment of a Gaussian (Winkelbauer 2012, eq. 18):
  `E|D|^p = s^p 2^(p/2) Gamma((p + 1)/2) / sqrt(pi) M(-p/2, 1/2, -x)`, `x = mu^2 / (2 s^2)`,
  `M` Kummer's confluent hypergeometric function, summed after Kummer's transformation
  `M(-p/2, 1/2, -x) = e^-x M((1 + p)/2, 1/2, x)` as a series of positive terms; above
  `x = 700` the chance of a sign change is below `e^-700` and the moment is the expansion
  `|mu|^p sum_k C(p, 2k) (2k - 1)!! (s / mu)^(2k)` to eight terms; `|mu|^p` where `s = 0`.

Recommendation: B, because it is exact to rounding (within 1e-12 of 50-digit values on both
branches), has no Monte Carlo error and no seed, and gives the score of the benchmark's own
distribution. The model's ensemble estimate of the same score adds a term that shrinks with its
member count (#1543), which this choice keeps out of the benchmark.

Decision: B, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0820

## Spec changes

- 15.4: the benchmarks sentence adds that the VAR's joint forecast is scored by the energy score
  by common random numbers (ADR 0819) and the variogram score in closed form (ADR 0820).

## Tests

`crates/ceteris-score/tests/joint_benchmark.rs`, pass numbers fixed before the first run:

- `abs_moment` at eight means and standard deviations, both orders 0.5 and 1.5, either side of
  the switch at `x = 700`, within 1e-12 relative of mpmath at 50 digits;
- the variogram score of a correlated three-variable Gaussian within 1e-12 of its mpmath
  value, doubled by doubled weights and unchanged by a shift shared by every variable;
- the energy score of one variable within 0.02 of the closed-form CRPS (standard deviation 2);
- the energy score of `N(0, I_3)` at the origin within 5e-3 of `(1 - 1/sqrt 2) 2 sqrt(2/pi)`,
  and of the correlated Gaussian within 1% of a 4e7-draw numpy simulation;
- bit-identical energy scores on repeated calls, and a refusal of a singular covariance.

All passed on the first run.

## References

- Gneiting, T., Stanberry, L., Grimit, E., Held, L. and Johnson, N. (2008). Assessing
  probabilistic forecasts of multivariate quantities, with an application to ensemble
  predictions of surface winds. Test 17, 211-235.
- Glasserman, P. (2004). Monte Carlo Methods in Financial Engineering. Springer.
- Scheuerer, M. and Hamill, T. (2015). Variogram-based proper scoring rules for probabilistic
  forecasts of multivariate quantities. Monthly Weather Review 143, 1321-1334.
- Winkelbauer, A. (2012). Moments and absolute moments of the normal distribution.
  arXiv:1209.4340.
