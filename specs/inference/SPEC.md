# Inference SPEC

Status: draft (B2 and the ABC-SMC part of B1 only; the rest is written in P9 Branch 0)
Phase: P9
Design sections: [15.2](../../spec/15-calibration-estimation-and-validation.md), ADR 0113; plan `specs/p9/PLAN.md` Branch B

## Purpose

Offline tools in `ceteris-calibrate::inference` that call a simulator closure: Gaussian-process
emulators and history matching, Sobol sensitivity indices, and ABC-SMC posteriors. They own no
state, are never called by a run and add no kernel (ADR 0353 does not apply). Not here yet:
NPE, simulation-based calibration checks, learned summaries, stacking and the causal-validation
runner (ADR 0053, proposed), forward-mode derivatives (ADR 0096, Branch A).

## State components

None. Results are values with a SHA-256 digest of their floats.

## Equations

- **Design.** Uniform and Latin-hypercube points in a box (McKay et al. 1979). Draw `i` at stage
  `s` of tool `t` is the Philox stream `Seed(seed).stream(s, SystemId(t), Kind(0), EntityId(i))`.
- **Emulator** (`gp`). Inputs scaled to the unit cube, output standardised. Kernel
  `k(a, b) = sf2 exp(-1/2 sum_i ((a_i - b_i) / l_i)^2)` plus nugget `sn2` on the diagonal.
  Hyperparameters maximise the log marginal likelihood (Rasmussen and Williams 2006, alg. 2.1)
  by Nelder-Mead from three fixed starts, in the box `ln l in [-4.6, 2.3]`,
  `ln sf2 in [-6.9, 6.9]`, `ln sn2 in [-23, 0]`. Prediction: mean `k*' alpha`, variance of a
  run `sf2 - |L^-1 k*|^2 + sn2` (the nugget carries the simulator's own roughness, #737), both
  in output units.
- **History matching** (`history`). `I(x) = max_k |z_k - E_k(x)| / sqrt(V_em,k(x) + V_obs,k + V_md,k)`;
  `x` is ruled out when `I(x) > 3` (Pukelsheim 1994). A wave keeps the non-implausible points of
  a Latin-hypercube candidate set.
- **Sobol** (`sobol`). Matrices A, B of `n` uniform draws and A_B^j (column `j` from B).
  Outputs are centred on their mean over A and B (Sobol 2001). `V` = variance of f over A and B; `S_j = mean(f(B) (f(A_B^j) - f(A))) / V` (Saltelli et al.
  2010); `ST_j = mean((f(A) - f(A_B^j))^2) / (2V)` (Jansen 1999). Cost `n (d + 2)`.
- **ABC-SMC** (`abc`). Uniform prior on a box. Generation 0 draws from the prior. Generation
  `g` takes tolerance `eps_g` = the `quantile` of generation `g - 1`'s distances, proposes from
  the weighted population with a diagonal Gaussian of variance `2 Var_w` (Beaumont et al. 2009),
  rejects proposals outside the prior, accepts at distance `<= eps_g`; weight
  `1 / sum_j w_j K(theta | theta_j)`. Distance: Euclidean on summaries divided by `scale`.

## System order

n/a: no systems.

## Invariants

| Invariant | Statement | Tolerance | Checked where |
|---|---|---|---|
| Reproducible | Digests of an emulator fit, Sobol indices and an ABC posterior are equal across runs and at 1 and 4 threads | exact | `tests/inference.rs` |
| Fixed-slot reductions | Parallel maps collect in index order; float reductions use `fixed_sum` | exact | review, `clippy.toml` |
| Weights | ABC weights sum to 1 | 1e-12 | construction |

## Parameters

None in the register. Tool settings (design sizes, particles, quantile, cutoff 3) are per call.

## Equilibrium nesting

n/a: no model equations.

## Test plan

Pass numbers fixed before the first run.

- `sobol_indices_match_the_analytic_values_of_the_ishigami_function`: `n = 2^16`, every S and ST
  within 0.02 of the analytic values.
- `sobol_indices_do_not_depend_on_the_output_mean`: Ishigami plus 1000, same tolerance (added
  after uncentred estimates exceeded 1 on the toy price index; outputs are now centred).
- `abc_smc_recovers_the_conjugate_normal_posterior`: mean within 0.03, sd ratio in [0.85, 1.2].
- `history_matching_keeps_the_truth_and_rules_out_most_of_the_box`.
- `results_reproduce_their_digests_across_runs_and_thread_counts`.
- `emulator_reproduces_held_out_toy_world_outputs_within_tolerance`: 30 training runs of the
  two-country toy world (tariff, freight cost), 10 held out; RMSE at most 0.1 of the held-out sd.
  First run: RMSE 4.0e-7 against sd 1.6e-3.
- `emulator_variance_covers_held_out_toy_world_outputs`: at least 8 of 10 inside 2 emulator sd.
  First run: 7 of 10 with the latent variance alone, a miss. The toy world is rough at about
  1e-7 (second differences of the output along each input); the fitted nugget has sd 1.5e-7.
  With the nugget in the predictive variance: 9 of 10 (#737).
- Unit tests: Nelder-Mead on Rosenbrock, emulator interpolation and off-design prediction.

## Open questions

- NPE (spec 15.2 names it beside ABC-SMC) needs a neural-network crate; deferred until ADR 0053
  is decided.
- Sobol on Philox draws rather than a Sobol low-discrepancy sequence: simpler, slower to converge;
  revisit if emulator-based indices need fewer evaluations.
