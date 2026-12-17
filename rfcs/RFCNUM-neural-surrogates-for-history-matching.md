# RFC RFCNUM. Neural surrogates for history matching: a deep ensemble behind one emulator interface

Status: accepted
Date: 2026-12-17
Design sections: 15.2; specs/inference/SPEC.md
Release: 1.0, P9 (#764)
Research: [neural-surrogate-spike-2026-12-17.md](../docs/research/neural-surrogate-spike-2026-12-17.md)

## Summary

ADR 0053 asks for neural surrogates of annual aggregates inside history matching; #764 item 1
leaves them as the last open piece beside summary networks. History matching takes only
Gaussian-process emulators (`gp::Gp`), bounded at n <= 2000 design points by O(n^2) memory, and
the GP's fit grows as about n^2.8 (21 minutes at 2000 on four cores). This RFC adds a deep
ensemble (Lakshminarayanan, Pritzel and Blundell 2017) on the in-tree network of ADR 0427, makes
history matching take any emulator that gives a mean and a run variance, and keeps the GP within
its bound. On the spike's toy both emulators pass every gate fixed before the run; the GP's mean
is twice as accurate, the ensemble fits 44 to 195 times faster and runs past the bound. The rule
planned before the spike, switch where the fits cost the same, found no switch; it is recorded
as a negative result and replaced by D3.

## Decisions

### D1. Which neural emulator?

Options:

- A. A deep ensemble: 5 tanh networks (two hidden layers of 50) with a Gaussian head, mean and
  softplus variance, each trained on the negative log likelihood from its own initial weights and
  minibatch order (Adam at 1e-3, batch 200, the last 10 percent held out, 20 epochs patience, at
  most 1000); the prediction is the mixture's mean and variance.
- B. MC dropout (Gal and Ghahramani 2016): one network sampled with dropout on.
- C. One Gaussian-head network: its variance has no term for its own error off the design.
- D. A Bayesian network by HMC or variational inference (Neal 1996; Blundell et al. 2015).

Recommendation: A, because the mixture variance carries both the simulator's jitter and the
emulator's spread, which history matching's implausibility needs; ensembles were the best
calibrated practical method under shift in Ovadia et al. (2019), above B and variational D; C
underestimates off the design; HMC costs many times five fits. M = 5 and the rate are the paper's;
the layers, batch and stopping rule are NPE's (ADR 0492). On the spike it passed G1 to G4.

Decision: A, recorded under Antonio's standing rule (law 9, ADR 0528), 2026-12-17.
Row: ADR ADR1

### D2. How does history matching take it, and from which streams?

Options:

- A. One emulator interface, `predict(x) -> (mean, run variance)` in output units, implemented by
  the GP and the ensemble; implausibility and waves are generic over it. The ensemble draws from
  a new tool stream `SURROGATE` (0xC1DB): member `m`'s initial weights from stage 0, index `m`;
  its epoch `e` order from stage `1 + m`, index `e`. Members train in parallel, each serially,
  and are combined in member order, so the result is bit-identical on any thread count.
- B. A second set of history-matching functions for the ensemble.

Recommendation: A, because the two emulators answer the same question and the implausibility
formula is unchanged; B duplicates code. A tool stream of its own keeps the ensemble's draws
apart from NPE's and the design's.

Decision: A, recorded under Antonio's standing rule (law 9, ADR 0528), 2026-12-17.
Row: ADR ADR2

### D3. When is the ensemble the emulator?

Options:

- A. The GP within its bound (n <= 2000), the ensemble past it or where the caller chooses it.
- B. The ensemble always.
- C. The rule planned before the spike: switch at the design size where both fits cost the same.

Recommendation: A, because within the bound the GP's mean was twice as accurate (RMSE 0.0054
against 0.0116 at n = 2000) and its fit is an offline cost, while past it only the ensemble can
run. B gives up that accuracy for time the calibration budget does not need inside the bound.
C has no switch point: the ensemble was faster at every size from 250 to 2000.

Decision: A, recorded under Antonio's standing rule (law 9, ADR 0528), 2026-12-17.
Row: ADR ADR3

## Spec changes

- 15.2, History matching row: GP emulators within n <= 2000, deep-ensemble surrogates past it
  (ADR ADR3).
- specs/inference/SPEC.md, Equations: history matching over any emulator (ADR ADR2); new
  subsection Neural surrogates (ADRs ADR1 to ADR3); Bounds: the ensemble's size; Test plan: the
  four surrogate tests and the first run.
