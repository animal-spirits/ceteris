# RFC 0463. Scoring a joint forecast: the energy and variogram scores

Status: accepted
Date: 2026-12-11
Design sections: 15.4; extends ADR 0052's metrics
Release: 1.0, P9 scorer (#740); #1108
Research: [Scoring a joint forecast: the energy and variogram scores](../docs/research/joint-forecast-scores-2026-12-11.md)

## Summary

ADR 0052 scores each forecast variable on its own. Spec 15.4's first target is a country's GDP
growth, inflation and unemployment, and a forecast can get each margin right and their
dependence wrong, which no univariate score sees. The energy score generalises the CRPS to
several variables but barely sees dependence; the variogram score targets dependence but cannot
see a bias shared by every variable (Scheuerer and Hamill 2015; Pic et al. 2025). This RFC adds
both, with fair ensemble estimators as the CRPS has, read side by side, report-only until P9 like
the rest of the scorecard (RFC 0314 D3).

## Decisions

### D1. Which multivariate scores join the scorecard?

Options:

- A. None: joint forecasts are scored margin by margin, and a wrong dependence goes unseen.
- B. The energy score only: strictly proper, but weakly sensitive to dependence and less
  discriminating as the dimension grows (Pinson and Tastu 2013; Pic et al. 2025).
- C. The energy score and the variogram score, reported side by side for each joint forecast:
  the first sees location, the second dependence.
- D. C plus a Gaussian-fit Dawid-Sebastiani score: rests on a covariance fit and a
  distributional assumption, and adds little beside the variogram score at three variables.

Recommendation: C, because the two ensemble scores together cover location and dependence with
no distributional assumption. In the study's check, a forecast with the right margins and no
correlation against one with the true 0.8 raises the variogram score by 143% and the energy
score by 3.0%.

Decision: C, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0647

### D2. Which estimators, order and weights?

Options:

- A. Plug-in estimators (the energy score's spread over 2 m^2, the scoringRules default): biased
  upward by the ensemble size, so the same model scores differently at 32 and 64 members.
- B. The fair energy score, `mean ||x_i - y|| - sum_ij ||x_i - x_j|| / (2 m (m - 1))`, Euclidean
  norm, exponent 1, which is the scorer's fair CRPS (Ferro 2014) in one dimension; the variogram
  score of order 0.5 with the ensemble mean of `|x_ki - x_kj|^p`, summed over every ordered pair
  of variables, unit weights unless the caller gives them; members sorted before summing, so the
  scores do not depend on member order.

Recommendation: B, because it matches the CRPS's estimator, and macro variables have no spatial
distance for the inverse-distance weights of Scheuerer and Hamill; 0.5 is the scoringRules
default and keeps one large difference from swamping the sum.

Decision: B, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0648

### D3. Which variables form a joint forecast?

Options:

- A. Any set, each variable standardised by its benchmark's spread: the scores then depend on
  the benchmark, which they are meant to be compared with.
- B. Variables published on one scale, scored as published: a country's GDP growth, inflation
  and unemployment rate (all percent) per origin and horizon; a set that mixes units is out of
  scope until an RFC sets its scaling.

Recommendation: B, because both scores compare variables in their units, and the core target's
three variables share one.

Decision: B, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0647

## Spec changes

- 15.4: the forecasts paragraph names the energy and variogram scores for a country's joint
  forecast of its three headline variables, read side by side (ADR 0647), with their estimators
  (ADR 0648).

## Tests

`crates/ceteris-score/tests/metrics.rs`, pass numbers fixed before the first run: the energy
score of a bivariate normal grid against its closed form (within 5e-3), equal to the CRPS in one
dimension (1e-12), a variogram score by hand with weights and a common shift, bit-identical
scores under a permutation of members, and the variogram score's relative gain on a wrong
dependence above four times the energy score's.
