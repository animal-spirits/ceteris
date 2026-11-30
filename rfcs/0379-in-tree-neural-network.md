# RFC 0379. The neural networks of simulation-based inference are written in-tree

Status: accepted
Date: 2026-11-30
Design sections: 15.2; `specs/inference/SPEC.md` (open question on the network crate)
Release: 1.0 (P9 Branch B1, #764)
Research: [Network-crate spike](../docs/research/network-crate-spike-2026-11-30.md)

## Summary

NPE, learned summary statistics and neural surrogates of annual aggregates (ADR 0053, P9 B1)
need a neural network with gradients, and the inference SPEC left the crate open. A one-day
spike trained the same small network with `burn` 0.22.1, `candle` 0.11.1 and an in-tree network
of 93 lines, against gates and a ranking posted on #764 before any spike code. All three pass
determinism across runs and thread counts (ADR 0097), the repository's licence check, the pinned
toolchain with no system library, and the fit gate. The ranking (fewer transitive crates, then
build time, then in-tree lines) picks the in-tree network: one crate already in the workspace
against 152 and 129, and a 2 s build against 79 and 116 s. It also holds determinism by
construction, since every summation order is ours.

## Decisions

### D1. Which neural-network implementation do NPE, summary networks and surrogates use?

Options:

- A. `burn` with the `flex` CPU backend and autodiff: 152 crates in the normal tree, 116 s clean
  build, deterministic in the spike.
- B. `candle` (candle-core, candle-nn) on the CPU: 129 crates, 79 s build, deterministic in the
  spike; its CPU device cannot be seeded, so initial weights come from our own streams.
- C. An in-tree network in `ceteris-calibrate`: dense layers, the activations, the loss and Adam
  with hand-written backward passes, using only `libm`. Its naive loops took 204 s at the stress
  size against 83 to 116 s for the crates (2.4x slower than either on four threads).

Recommendation: C, because it ranks first on the criteria fixed before the spike, keeps
determinism under the workspace's own control rather than a third party's reduction order, and
adds no dependency to audit. Its costs are that every layer B1 needs is written and tested here, and speed: the naive
loops are 2.4x slower than the crates on four threads, left to the Fast stage.

Decision: C, taken under Antonio's standing no-wait rule (2026-11-28) and his go-ahead of
2026-11-30 (decide on evidence and proceed); Antonio may override.
Row: ADR 0427

### D2. How is the in-tree network kept correct and deterministic, and when is D1 reopened?

Options:

- A. A module `ceteris_calibrate::inference::nn`. Each layer's backward pass is tested against
  central differences of its forward pass. Sums run in a fixed serial order. Parallelism is
  only over independent units (ensemble members, simulations, held-out folds), and their
  results combine in index order, so digests do not depend on the thread count. Initial weights
  and minibatch order come from named `ceteris_core::rng` streams, and no rayon `sum`, `reduce` or
  `fold` is used (ADR 0097). D1 is reopened by RFC when a
  layer B1 needs would take the module past 2,000 lines; candle, the runner-up, is then the
  default candidate.
- B. As A, with no reopening rule: the module grows as B1 needs.

Recommendation: A, because a fixed limit makes the cost of D1 visible before it compounds, and
the runner-up is already measured.

Decision: A, taken under the same rule, 2026-11-30; Antonio may override.
Row: ADR 0428

## Spec changes

- 15.2: the NPE row names the in-tree network (D1).
- `specs/inference/SPEC.md`: the open question on the network crate is closed; a "Networks"
  section states D1 and D2.
