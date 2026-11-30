# RFC 0399. Robust NPE: train on simulations carrying the Kennedy-O'Hagan discrepancy

Status: accepted
Date: 2026-11-30
Design sections: 15.2; ADR 0053; ADR 0484; ADR 0485; `specs/inference/SPEC.md` (Discrepancy, NPE)
Release: 1.0 (P9 Branch B1, #764)
Research: none (the methods are the cited literature; the first run is recorded in the SPEC)

## Summary

ADR 0053 asks for a misspecification-robust variant of posterior inference "with an explicit
discrepancy (consistent with Kennedy-O'Hagan in 15.7)". The inference SPEC already gives each
summary `k` an observation variance `V_obs,k` and a model-discrepancy variance `V_md,k`, set before
the first run, and uses `sqrt(V_obs,k + V_md,k)` as the ABC distance scale and in history
matching. This RFC makes NPE use the same numbers: each simulated summary gains a Gaussian error
of that sd before training, so the trained network estimates the posterior under the additive
discrepancy model the other tools already assume. On a toy with an unmodelled error, NPE without
the noise fails simulation-based calibration (p about 1e-29) and NPE with it passes.

## Decisions

### D1. How does NPE carry the model discrepancy?

Options:

- A. Noise augmentation: train on `x + e`, `e_k ~ N(0, V_obs,k + V_md,k)` (`Target::scale`).
  Exact Bayes under the Kennedy-O'Hagan additive discrepancy with known variance; one draw per
  summary per simulation; one representation of the discrepancy across ABC, history matching
  and NPE.
- B. Robust NPE (Ward et al. 2022): an error model with a spike-and-slab prior per summary,
  fitted to the observation by MCMC over denoised summaries. Finds which summaries are
  misspecified without a set variance, but adds an MCMC sampler and a second learned density,
  and its slab scale is a second, unrelated discrepancy number.
- C. Generalized Bayes by tempering (a power posterior; Bissiri et al. 2016): scales the
  likelihood, which NPE never evaluates, so it would need a different estimator.

Recommendation: A, because it is the variant ADR 0053 names (explicit, Kennedy-O'Hagan), it reuses
the variances already fixed before the first run rather than adding a second representation of
the discrepancy, and its posterior is known in closed form on the toy, so the test is exact. B
is reopened by RFC if posterior predictive checks on the flagship put observed summaries outside
their discrepancy bands.

Decision: A, taken under Antonio's standing rule of 2026-11-30 (decide on evidence, accept the
recommended option, do not wait); Antonio may override.
Row: ADR 0486

## Spec changes

- 15.2: the NPE row says it carries the Kennedy-O'Hagan discrepancy (ADR 0486).
- `specs/inference/SPEC.md`: a Discrepancy item under NPE, and two tests with their pass numbers.
