# RFC 0464. Checking an observation against the simulations before trusting NPE

Status: accepted
Date: 2026-12-11
Design sections: 15.2; ADR 0053; ADR 0493; ADR 0494; `specs/inference/SPEC.md` (NPE, Test plan)
Release: 1.0 (P9 Branch B1, #764); #1103
Research: [Checking an observation against the simulations before trusting NPE](../docs/research/npe-misspecification-check-2026-12-11.md)

## Summary

NPE returns a posterior for any summaries, including summaries no simulation came near, where
the network extrapolates and the posterior means nothing. ADR 0494 carries a known discrepancy;
nothing detects an unknown one. This RFC adds the maximum mean discrepancy check of Schmitt et
al. (2023) as the `sbi` package ships it, run against the network's own training summaries, with
the level fixed at 0.05 before the first run; a flagged observation gets no posterior. On the
toy, 8 of 200 observations from the model are flagged and five points the model cannot produce
all are.

## Decisions

### D1. Which check, with which settings?

Options:

- A. None: a posterior is drawn for any summaries.
- B. The MMD check (Schmitt et al. 2023; `sbi`'s `calc_misspecification_mmd`): biased squared
  MMD between the observation and `M` simulations, Gaussian kernel with the lower median of
  the observation-to-simulation distances as bandwidth, null from 1000 draws with a simulation
  in the observation's place, `M` = min(1000, simulations - 1), one null per trained network.
- C. The log-probability check: a second density estimator on the summaries, the observation's
  log density ranked among the simulations'. Unpublished, and a second network to train.

Recommendation: B, because it is the published method in production use, it needs no second
network, its settings are `sbi`'s defaults, and the biased estimator is the one defined for a
single observation. The null does not involve the observation, so one per network serves all.

Decision: B, taken under Antonio's standing rule of 2026-11-30 (decide on evidence, accept the
recommended option, do not wait); Antonio may override.
Row: ADR 0649

### D2. Against which simulations, in which space?

Options:

- A. Fresh simulations from the prior, in raw summary units.
- B. The network's training summaries, ADR 0494's noise included, standardised by the training
  mean and sd as the network's inputs are.

Recommendation: B, because the training set is where the network does not extrapolate, the
noise makes the question "outside the model plus its known discrepancy" (the scale ABC and
history matching use), standardising keeps one summary's units from ruling the distance, and it
costs no new simulations.

Decision: B, under the standing rule; Antonio may override.
Row: ADR 0650

### D3. What level, and what happens on a flag?

Options:

- A. Level 0.05; a flagged observation gets no posterior (`sample_checked` errors).
- B. Level 0.01; the same.
- C. Report the p-value and draw anyway.

Recommendation: A, because 0.05 is the convention `sbi`'s companion test defaults to, a miss
(an extrapolated posterior used) costs more than a false alarm (a look at the summaries), and
failing loud keeps a flagged posterior out of any result. The level is a constant, not a
setting, so it cannot be tuned after a run.

Decision: A, under the standing rule; Antonio may override.
Row: ADR 0651

## Spec changes

- 15.2: the NPE row says observations are checked by MMD before use (ADRs 0649 to 0651).
- `specs/inference/SPEC.md`: a Misspecification check item under NPE, and four tests with their
  pass numbers and the first run.
