# RFC 0396. Data assimilation for 1.0 is the origin packs; sequential filtering moves to 1.x

Status: accepted
Date: 2026-11-30
Design sections: 15.7
Release: 1.0 (P9, #780); the filter is 1.x
Research: none; the sources read for this RFC are cited below

## Summary

Spec 15.7 says that during the calibration window and at every rolling origin the simulated state
is nudged toward observed data with an ensemble Kalman or particle filter (Lux 2018), each analysis
step followed by a projection through the consistency solver (23.2). No RFC, plan task or issue
carries it; the only filter in the record is the reanalysis of RFC 0131 (proposed, 3.x). The
projection it requires is the consistency solver, which 23.9 places in 1.4, after 1.0. The rolling
origins of 15.4 already start each forecast from that year's data: the 2005 and 2010 origin packs
(#226, P9 Branch D) are built by the same code from the year's own data (ADR 0241: only initial
conditions differ). This RFC makes that full re-initialisation the 1.0 assimilation and moves
sequential filtering between origins to 1.x, with the condition that brings it back.

## Decisions

### D1. What does 15.7's data assimilation mean for 1.0?

Options:

- A. The origin packs are the assimilation: each rolling origin starts from that year's data
  state, a full re-initialisation, and no state is carried from an earlier run. Sequential
  filtering between origins (ensemble Kalman or particle filter, Lux 2018) moves to 1.x, after the
  consistency solver it needs (23.2, 1.4). It is revisited when the 1.0 scorecard shows drift
  between origins: the same metric degrading from the 2000 to the 2005 to the 2010 origin beyond
  its ensemble standard error.
- B. Build the filter for 1.0. Every analysis step needs a projection onto the invariants of 4.6
  that does not exist before 1.4, so the filter would either break the accounting identities the
  model is tested on or wait for the solver, and its ensemble of particles propagated between
  observation years multiplies the P9 run budget, for a gain no 1.0 result has measured.
- C. Leave 15.7 as written. The spec would claim a method no plan delivers; the completeness audit
  (`reports/completeness-gaps-2026-11-30.md`, row M6) found exactly this.

Recommendation: A, because the origin packs give data-consistent starting states by construction,
need no projection, and are already planned; a filter earns its cost only once the scorecard shows
the drift it would correct.

Decision: A, recommended, under Antonio's standing go-ahead of 2026-11-30 (accepts every
recommended option); Antonio may override.
Row: ADR 0482

## Spec changes

- 15.7, Data assimilation: for 1.0 each rolling origin starts from its origin pack's data state;
  sequential filtering with the 23.2 projection is 1.x, revisited on drift between origins
  (ADR 0482).

## Evidence

- Lux, T. (2018). Estimation of agent-based models using sequential Monte Carlo methods. Journal of
  Economic Dynamics and Control 91, 391-408: the particle filter estimates and filters an ABM's
  latent state at the cost of a particle ensemble run between observations.
- Spec 23.9: the consistency solver and editors land in 1.4.
- Spec 15.4 and P9 plan Branch D: origin packs for 2005 and 2010 from the same code, only initial
  conditions differ (ADR 0241).

## Follow-up

- #825: 1.x sequential filtering between origins, depending on the consistency solver and on the
  1.0 scorecard's drift reading.
