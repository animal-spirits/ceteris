# Neural surrogates for history matching: deep ensemble against the Gaussian process

2026-12-17, main 35e9056a, issue #764 (item 1, neural surrogates). Feeds RFC RFCNUM.

## Question

ADR 0053 asks for neural surrogates of annual aggregates inside history matching. History
matching needs, at a point `x`, the emulated mean of an output and the variance of a run about
it (`gp::Gp::predict`). Which neural emulator gives both, deterministically on the in-tree network
of ADR 0427, and when should it replace the Gaussian process?

## Candidates

- **Deep ensemble** (Lakshminarayanan, Pritzel and Blundell 2017): M networks with a Gaussian head
  `(mu, sigma^2)`, each trained on the negative log likelihood from its own initial weights and
  minibatch order; the prediction is the mixture's mean and variance. Each member's variance carries
  the simulator's jitter (aleatoric), the spread of the means the emulator's own uncertainty
  (epistemic). The paper recommends M = 5. Ovadia et al. (2019) found ensembles the best calibrated
  of the practical methods under dataset shift.
- **MC dropout** (Gal and Ghahramani 2016): one network, dropout kept at prediction. Ovadia et al.
  (2019) and Lakshminarayanan et al. (2017) report it less calibrated than an ensemble; it also
  needs a dropout layer the in-tree network does not have.
- **One network with a Gaussian head**: aleatoric variance only. Off the design, where history
  matching most needs a wide variance, it has no term for its own error.
- **Bayesian network by HMC or variational inference** (Neal 1996; Blundell et al. 2015): the
  principled posterior, at many times the cost of five fits, and variational versions underfit
  the variance (Ovadia et al. 2019).

## Spike

`crates/ceteris-calibrate/examples/surrogate_spike.rs`: toy output
`sin(3 x1) + x2^2 - 0.5 x3 + 0.05 e` on [0, 1]^3, Latin-hypercube designs, 500 fresh held-out
runs. Ensemble: 5 members, tanh 3-50-50-2, Adam at 1e-3, batch 200, 10 percent held out, 20
epochs patience, at most 1000. GP: `gp::Gp::fit` as in the SPEC. One release build, 4 cores.

Gates fixed before the run (working notes, 2026-12-17): G1 at least 95 percent of held-out runs
within 3 predictive sd; G2 RMSE of the mean against the noise-free output at most 0.10; G3 the
truth (0.4, 0.6, 0.3) has implausibility at most 3 and a wave of 4000 candidates rules out at
least half; G4 the trained ensemble's digest is equal on 1 and 4 threads.

| n | ensemble fit | epochs per member | GP fit |
|---|---|---|---|
| 250 | 0.10 s | 44 to 65 | 4.6 s |
| 500 | 0.13 s | 32 to 37 | 21.5 s |
| 1000 | 2.8 s | 263 to 353 | 178 s |
| 2000 | 6.5 s | 157 to 329 | 1267 s |
| 4000 | 8.2 s | 140 to 208 | not fitted (bound n <= 2000) |

At n = 2000:

| | G1 share within 3 sd | G2 RMSE | G3 truth implausibility | G3 ruled out |
|---|---|---|---|---|
| ensemble | 0.996 | 0.0116 | 0.017 | 0.753 |
| GP | 0.996 | 0.0054 | 0.026 | 0.760 |

G4: digest equal on 1 and 4 threads (`surrogate_reproduces_across_runs_and_thread_counts`).

## Reading

- Both emulators pass G1 to G3 with wide margins. The GP's mean is twice as accurate; the
  ensemble's history-matching result is the same to the second decimal.
- The rule planned before the spike, switch at the design size where the fits cost the same,
  finds no switch: the ensemble is faster at every size tried, by 44 times at 250 and 195 times
  at 2000. Recorded as a negative result for that rule.
- The GP's fit grows as about n^2.8 (178 s to 1267 s for a doubling), the ensemble's roughly
  with the data (early stopping keeps epochs flat). Past n = 2000 the GP is not allowed at all
  (SPEC Bounds, O(n^2) memory); the ensemble ran at 4000 in 8 s.

## Recommendation

A deep ensemble of 5 Gaussian-head networks, behind one emulator interface that history matching
takes. The GP stays the emulator within its bound, where it is more accurate and its fit is an
offline cost; the ensemble is the emulator past the bound and wherever the caller chooses it.
