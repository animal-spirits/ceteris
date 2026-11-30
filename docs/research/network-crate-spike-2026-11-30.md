# Network-crate spike: burn, candle or an in-tree network (#764)

Date: 2026-11-30. Cloud Linux, 4 cores, rustc 1.99.1 (the pinned toolchain), release builds.
One-day spike for #764 (P9 B1, ADR 0053): NPE, summary networks and neural surrogates need a
neural network, and the inference SPEC left the crate open. Spike code not merged.

## Question and criteria (posted on #764 before any spike code)

Candidates: A `burn`, B `candle` (candle-core and candle-nn on the CPU), C an in-tree dense
network with hand-written backpropagation and Adam. Each trains the same task: a 2-64-64-2 tanh
MLP, mean-squared error, Adam at lr 1e-3, batch 64, 500 steps, on
`y = (0.8 sin 2x0 + 0.5 x1^2, x0 x1)` with x uniform on [-1, 1]^2, scored on 256 held-out points.

Gates in order: 1 determinism across two runs and 1, 3 and all threads (required, ADR 0097);
2 `cargo deny check licenses` under the repository's `deny.toml` (required); 3 builds on 1.99.1
with no system library (required); 4 held-out loss below 1e-2. Ranking among those passing:
fewer transitive crates, then shorter clean release build, then in-tree lines.

Two departures from the posted wording, neither able to change a gate: the data come from a
splitmix64 generator shared by the three programs, not Philox (the generator only fixes the
batches); and the determinism digest is FNV-1a over the bits of the 256 held-out predictions, not
over the weights (a weight that differs in any bit moves the predictions of a tanh network almost
surely, so this is the practical check, but it is weaker in principle).

## Versions and builds

| | A burn | B candle | C in-tree |
| --- | --- | --- | --- |
| Version | 0.22.1, features `flex`, `autodiff` | 0.11.1 | none (`libm` only) |
| Normal dependency tree (`cargo tree -e normal`) | 152 crates | 129 crates | 1 (`libm`, already in the workspace) |
| Lockfile packages (all targets) | 772 | 158 | 2 |
| Clean release build | about 116 s | about 79 s | 1.8 s |
| Spike lines (model and loop) | 52 | 42 | 93 (layer, backprop, Adam, loop) |
| System libraries | none | none | none |

burn 0.22 has a new dispatch API (`Device::flex()`, non-generic `Linear` and `Tensor<2>`,
`ModuleOptimizer::step`); the `ndarray` backend is deprecated in favour of `flex`.

## Results

| | Held-out MSE (default task) | Digest, 2 runs and 1, 3, 4 threads | Stress (batch 4096, width 256), 1 / 3 / 4 threads |
| --- | --- | --- | --- |
| A burn | 3.408e-3 | 08e161d23096cee2, all equal | 3.106e-4, digest equal; 97 / 87 / 83 s |
| B candle | 1.471e-3 | e078d9d8bcbfc881, all equal | 5.264e-4, digest equal; 112 / 85 / 85 s |
| C in-tree | 1.471e-3 | 6604ae43adcdc141, all equal (serial) | 5.264e-4, digest 00dda40c7fa4ac19; 204 s (serial) |

All three pass gates 1 to 4. `cargo deny check licenses` passes for each (after giving the spike
crate the workspace's own licence, the only error at first).

B and C start from the same weights (drawn from the task generator) and reach the same loss to
four digits with different digests, at both sizes (1.471e-3 and 5.264e-4): C's hand-written backpropagation matches candle's autodiff,
and the two differ only in floating-point summation order. A draws its own initial weights from
burn's seeded generator, hence its different loss.

## Negative results

- candle's CPU device cannot be seeded (`Device::Cpu.set_seed` returns an error), so its
  initial weights had to come from our own generator. Every run would have to do the same.
- Only burn's `flex` backend was run; its other backends (GPU, libtorch) need system libraries
  and fail gate 3.
- Threads buy little at width 256 on 4 cores: 1.17x for burn and 1.32x for candle from 1 to 4.
- The naive in-tree loops are slower: 204 s at the stress size against 112 s for candle on one
  thread and 83 to 85 s for either crate on four (2.4x). Speed was not a criterion (the Fast stage
  comes after Right); blocking the matrix loops and parallelising over independent members are
  the Fast-stage options.

## Outcome

By the pre-registered ranking, C: one crate against 152 and 129, a 2 s build against 79 and
116 s, and full control over summation order, so determinism holds by construction (ADR 0097)
rather than by test. Its cost is the code: every layer NPE needs (a mixture-density head or a
masked autoregressive flow, Papamakarios and Murray 2016; Papamakarios, Pavlakou and Murray
2017) is written and gradient-checked here. RFC 0379.
