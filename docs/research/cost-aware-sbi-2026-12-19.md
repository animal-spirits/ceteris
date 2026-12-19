# Cost-aware simulation-based inference: what it would save on the calibration budget

2026-12-19, main 9ac9c303, issue #1114 (research radar, tracker #1101). Desk study: nothing was
built or run. Its recommendation is not to build yet.

## Question

Bharti, Huang, Kaski and Briol (2025, "Cost-aware simulation-based inference", AISTATS, PMLR
258:28-36) draw fewer simulations from regions of parameter space where a simulation is expensive,
then correct with importance weights. How much would it save on the planned calibration budget
(spec 15: about 3,000 headless runs a night on the Mac, and paid pods for large runs)?

## What the method does

- The proposal is `pi_g(theta) ∝ pi(theta) / g(c(theta))`. Here `pi` is the prior, `c` the cost
  of one simulation at `theta`, which the method assumes is known or estimated, and `g` a penalty
  such as `z`, `z^0.5` or `z^2` (section 3). The draws are made by rejection, and self-normalised
  importance weights `g(c(theta))` restore the prior. Several penalties can be mixed in one
  multiple-importance scheme.
- The saving is the computational gain `CG = E_pi[c] / E_{pi_g}[c]`, where `CG = 2` halves the cost.
  It can be estimated by Monte Carlo before any simulation (section 3). For `g(z) = z` it reduces to
  `CG = E_pi[c] · E_pi[1/c]`, which by Jensen's inequality is at least 1 and depends only on how much
  `c` varies over the prior.
- Reported savings are shares of total simulation time at matched posterior accuracy (MMD, C2ST, KS):
  - **NPE on three SIR models (Table 2):** 16% to 85%. The 85% (k = 2) is on the temporal SIR model,
    whose cost grows steeply with the infection rate; with `g(z) = z` the Bernoulli SIR model saves 37%.
  - **Radio propagation, NLE:** a speed-up of about 49.5%.
  - **Estimated costs (Table 3):** a 15-point GP or a linear cost model still saves 8% to 69%, with
    unchanged accuracy.
- Stated limits (section 5): importance sampling weakens when many parameters drive the cost, and
  accuracy degrades when the true value lies in the high-cost region. The method does not apply to
  optimisation-based SBI (minimum distance, method of simulated moments) or regression-based methods.

## Applied to Ceteris

The gain rests entirely on how much the cost of one run varies across the prior box. With
`g(z) = z` and a cost uniform between `(1 - a)` and `(1 + a)` times its mean,
`CG = ln((1 + a) / (1 - a)) / (2a)`:

| Spread of run cost over the prior | CG | Saving |
| --- | --- | --- |
| ±10% | 1.003 | 0.3% |
| ±20% | 1.014 | 1.4% |
| ±50% | 1.099 | 9% |
| ±80% (cost varies 9-fold) | 1.37 | 27% |

What is known of the run cost:

- A Ceteris run has a fixed tick count on a fixed world. The measured tick cost is about 34 to 43
  ms on the P2 pack (spec 19.2; `tick-speed-brainstorm-2026-11-04.md`), and no measurement shows it
  moving with behavioural parameters. Cost can only move with parameters through iterative solvers
  inside a tick, such as clearing loops. Unless a solver's iteration count swings several-fold
  across the prior, the spread is likely within ±20%, so CG is near 1.0 and the saving under 2%.
  This is an estimate, not a measurement.
- The large cost swings measured so far are in estimators, not in the simulator: an epsilon fit
  takes 2 to 5.9 hours (`docs/calibration-tolerances.md`). Cost-aware SBI does not apply there, and
  #1478 covers it.
- Most of ADR 0053's pipeline is history matching, the emulators and the regime scan, which choose
  design points by design, not by sampling the prior. The method's own limits exclude
  optimisation-based steps. Only the NPE step (ADR 0427) could use it.

## Recommendation

Do not build it now. Measure first. The first design wave on the full pack records each run's wall
time with its parameters, so `CG = E[c] E[1/c]` can be read from that wave's timings before the
NPE wave at no extra cost. Build only if the measured CG is at least 1.25, a 20% saving. That
threshold is fixed here, before any measurement.

If it is built:
- It is a sampling change in front of the existing NPE (`npe::train` draws theta uniform in the
  prior). It needs the importance weights in the training loss and one cost model, a GP on the
  wave's timings (Table 3 shows rough cost models keep most of the gain).
- Determinism holds as long as the proposal draws use the existing Philox streams.
