# RFC 0399. Neural posterior estimation: a mixture density network trained on one prior round

Status: accepted
Date: 2026-11-30
Design sections: 15.2; ADR 0053; ADR 0427; `specs/inference/SPEC.md` (Networks, Test plan)
Release: 1.0 (P9 Branch B1, #764)
Research: none (the estimators are the cited literature; the first run is recorded in the SPEC)

## Summary

ADR 0053 lists neural posterior estimation (NPE) among the B1 inference tools, and ADR 0427 put
its network in-tree, but the inference SPEC did not say which conditional density the network
outputs or how it is trained. This RFC fixes both. The density is a mixture of full-covariance
Gaussians read from the network's output (a mixture density network, Bishop 1994), parametrised
by an upper-triangular factor of each precision as in Papamakarios and Murray (2016) and the `sbi`
package. Training is one amortised round of simulations drawn from the uniform prior, with the
`sbi` defaults for minibatch size, learning rate, held-out share and early stopping; draws
outside the prior box are rejected. NPE is calibration-side tooling: it calls a simulator closure
and adds nothing to a run, so it sits outside the kernel freeze (#629).

## Decisions

### D1. Which conditional density does the NPE network output?

Options:

- A. A mixture of `K` full-covariance Gaussians (mixture density network), each precision `U'U`
  with `U` upper triangular and its diagonal stored as a logarithm. Density and draws are closed
  form; any posterior shape is approximated by enough components; about 130 lines on ADR 0427's
  network.
- B. A masked autoregressive flow (Papamakarios et al. 2017), the `sbi` default for NPE. More
  flexible per parameter for skewed or curved posteriors, but masked layers, permutations and
  their backward passes would take the module several hundred lines toward ADR 0428's 2,000-line
  reopening limit before the first posterior.
- C. A mixture of diagonal Gaussians. Fewer outputs, but a correlation between parameters needs
  many components to represent.

Recommendation: A, because it represents correlated posteriors exactly in one component, keeps
the in-tree module small, and is checked by SBC; a flow is added by a later RFC if SBC on the
flagship's calibration shows the mixture cannot fit its posteriors.

Decision: A, taken under Antonio's standing rule of 2026-11-30 (decide on evidence, accept the
recommended option, do not wait); Antonio may override.
Row: ADR 0489

### D2. How is the network trained, and how are draws kept inside the prior?

Options:

- A. One amortised round: `N` simulations from the uniform prior, summaries and parameters
  standardised over them, the last 10 percent held out, Adam on minibatches of 200 at rate 5e-4,
  stop after 20 epochs without a lower held-out loss (at most 1000), keep the best weights;
  posterior draws outside the prior box rejected, with an error below 1 in 1000 accepted.
  Defaults: two hidden layers of 50 units, 10 components (the `sbi` MDN defaults).
- B. Sequential NPE (Greenberg et al. 2019): later rounds simulate from the current posterior
  for one observation and correct for the proposal with the atomic loss. Fewer simulations per
  observation, but the network then serves one observation only, SBC must be rerun per
  observation, and leakage handling grows.

Recommendation: A, because one round serves every observation, so SBC over the prior checks the
estimator the calibration uses, and the simulator closures B1 calls are cheap enough on the CI
pack; B is reopened by RFC if a full-pack calibration's simulation budget needs it.

Decision: A, taken under the same rule, 2026-11-30; Antonio may override.
Row: ADR 0490

## Spec changes

- 15.2: the NPE row names the mixture density network and its one prior round (ADR 0489,
  ADR 0490).
- `specs/inference/SPEC.md`: a "Neural posterior estimation" subsection under Networks (head,
  data, training, draws) and the NPE tests with their pass numbers under the test plan.
