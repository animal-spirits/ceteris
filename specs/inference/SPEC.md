# Inference SPEC

Status: draft (B2, ABC-SMC, and the SBC, stacking and causal-validation parts of B1; the rest is written in P9 Branch 0)
Phase: P9
Design sections: [15.2](../../spec/15-calibration-estimation-and-validation.md), ADR 0113; plan `specs/p9/PLAN.md` Branch B

## Purpose

Offline tools in `ceteris-calibrate::inference` that call a simulator closure: Gaussian-process
emulators and history matching, Sobol sensitivity indices, and ABC-SMC posteriors; and the
diagnostics of ADR 0053 (accepted by RFC 0375): simulation-based calibration, Bayesian stacking
and the causal-validation runner. They own no state, are never called by a run and add no kernel
(ADR 0353 does not apply). Not here yet: NPE, learned summaries, misspecification-robust
inference, neural surrogates and regime scans (ADR 0053, #764), forward-mode
derivatives (ADR 0096, Branch A).

## State components

None. Results are values with a SHA-256 digest of their floats.

## Equations

- **Design.** Uniform and Latin-hypercube points in a box (McKay et al. 1979). Draw `i` at stage
  `s` of tool `t` is the Philox stream `Seed(seed).stream(s, SystemId(t), Kind(0), EntityId(i))`.
- **Emulator** (`gp`). Inputs scaled to the unit cube, output standardised. Kernel
  `k(a, b) = sf2 exp(-1/2 sum_i ((a_i - b_i) / l_i)^2)` plus nugget `sn2` on the diagonal.
  Hyperparameters maximise the log marginal likelihood (Rasmussen and Williams 2006, alg. 2.1)
  by Nelder-Mead from three fixed starts, in the box `ln l in [-4.6, 2.3]`,
  `ln sf2 in [-6.9, 6.9]`, `ln sn2 in [-23, 0]`. Prediction: mean `k*' alpha`, variance
  `sf2 - |L^-1 k*|^2`, both in output units.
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
- **Simulation-based calibration** (`sbc`; Talts et al. 2018). Trial `i` draws `theta` from the
  prior, data `y` from the simulator and `L` posterior draws from the procedure under test; the
  rank of `theta_d` is the number of draws below it, uniform on `0..=L` for a calibrated
  procedure. Uniformity: Pearson chi-square over `B` equal bins (`B` divides `L + 1`), `B - 1`
  degrees of freedom. Streams: prior, simulator and posterior of trial `i` at stages 0, 1, 2.
- **Stacking** (`stacking`; Yao et al. 2018). Given `lpd[k][i]`, the held-out log predictive
  density of point `i` under model `k`, weights `w` on the simplex maximise
  `sum_i ln sum_k w_k exp(lpd[k][i])`, by the EM fixed point
  `w_k <- (1/n) sum_i w_k p_ik / sum_j w_j p_ij` (at most 10^4 iterations, stop at a change
  below 1e-10). Monte Carlo SE: sd of the weights over Bayesian-bootstrap replicates (Rubin
  1981), each point weight Dirichlet(1) from a Philox stream. The held-out points are those of the
  Selection period (PREREGISTRATION.md section 1).
- **Causal validation** (`causal`). Applies the natural-experiment estimators to simulated data
  whose effect is known: for a panel, the true effect is the ATT against the same run without
  treatment on common random numbers. Difference in differences: two-group pre/post means
  (equal to two-way fixed effects under block adoption), SE clustered by unit. Synthetic control
  (Abadie et al. 2010) for the mean treated series: simplex weights on control units minimising
  pre-period squared error (FISTA, 2 x 10^4 iterations), SE the root mean square of in-space
  placebo estimates. Shift-share (Bartik 1991): OLS slope of the outcome on
  `x_i = sum_s share_is g_s` with intercept, HC1 SE. A check is recovered when the true effect
  lies within 2 SE of the estimate; otherwise the gap is reported.

## System order

n/a: no systems.

## Invariants

| Invariant | Statement | Tolerance | Checked where |
|---|---|---|---|
| Reproducible | Digests of an emulator fit, Sobol indices and an ABC posterior are equal across runs and at 1 and 4 threads | exact | `tests/inference.rs` |
| Fixed-slot reductions | Parallel maps collect in index order; float reductions use `fixed_sum` | exact | review, `clippy.toml` |
| Weights | ABC and stacking weights sum to 1 | 1e-12 | construction, `tests/diagnostics.rs` |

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
  First run: 7 of 10, a miss; strict expected failure until #737, finding recorded in the
  test (overconfident by about 2x at the simulator's 1e-7 jitter).
- Unit tests: Nelder-Mead on Rosenbrock, emulator interpolation and off-design prediction,
  simplex projection and least squares on the simplex.

ADR 0053 diagnostics, in `tests/diagnostics.rs`:

- `sbc_on_a_toy_model_with_known_posterior_has_uniform_ranks`: conjugate normal model, prior
  N(0, 1) on two means observed 10 and 3 times; 1000 trials, 99 draws, 20 bins. Exact posterior:
  chi-square p at least 0.01 in each dimension. Posterior with half the sd: p below 1e-6 in each
  dimension.
- `stacking_recovers_the_weights_of_a_mixture`: 2000 points from 0.3 N(-2, 1) + 0.7 N(2, 1),
  models N(-2, 1) and N(2, 1); each weight within 0.03 of (0.3, 0.7), each SE in (0, 0.05) over
  50 replicates.
- `stacking_puts_its_weight_on_the_true_model`: 2000 points from N(0, 1), models N(0, 1) and
  N(1, 1); weight on the first at least 0.95.
- `causal_validation_runner_recovers_a_planted_effect_in_a_toy_panel`: 40 units (20 treated) over
  20 periods (10 pre), unit and period effects, a common factor with loadings in [0.5, 1.5], noise
  sd 0.1, effect 0.5; and 300 regions over 12 sectors with slope 0.8, noise sd 0.1. Difference in
  differences, synthetic control and shift-share each recover the effect within 2 SE, with SE at
  most a quarter of the effect. First run: DiD 0.502 (SE 0.014), synthetic control 0.510
  (SE 0.179), shift-share 0.786 (SE 0.014). Synthetic control misses the SE bound; that part is
  the strict expected failure `synthetic_control_placebo_se_is_informative` until #763.
- `diagnostics_reproduce_their_digests_across_runs_and_thread_counts`: SBC ranks and stacking.

## Open questions

- NPE (spec 15.2 names it beside ABC-SMC), learned summaries and neural surrogates need a
  neural-network crate (burn or candle, ADR 0053); robust inference and regime scans follow them.
- Shift-share SE: HC1 ignores correlation across regions with similar shares; the exposure-robust
  SE of Adao, Kolesar and Morales (2019) is the candidate when the runner meets the China shock.
- SBC of ABC-SMC itself: the tolerance widens the posterior, so ranks are expected to be
  slightly hump-shaped; measured, not yet a pass rule.
- Emulator variance at the simulator's numerical jitter: include the nugget in the predictive
  variance, or fit it from replicate runs (#737).
- Sobol on Philox draws rather than a Sobol low-discrepancy sequence: simpler, slower to converge;
  revisit if emulator-based indices need fewer evaluations.
