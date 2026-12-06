# The tariff comparison against a reference with no drift: what to hold equal

Date: 2026-12-06. Issue: #1038 (from #1030; P3 gate item 6, #171; RFC 0434). Main 3be19b1; the
runs below are on main 1d7189f's code, the CI pack calibrated at format 12, K = 8.
Stage: Right. The runs below were made after RFC 0434 registered the comparison; this study says
so, and changes no pass criterion.

## Question

RFC 0434 compares the J2 tariff (US +25 points on manufactured imports from China at month 24)
with the reference equilibrium "solved from the same initial data" (design 14.7). #1030 found that
the mean-wage gap that fails the gate (0.620 of the reference at month 144) is carried by the
initial drift (S23, ADR 0103): the agent model runs with each country's A and fixed factor F
growing and fading from the first tick, while the reference is the static equilibrium of the data
state. What should the comparison hold equal?

## What exists

- **The drift.** `systems::drift_factors` gives each country multipliers [alpha phi, phi] on A and
  L0 at a tick, with fade(t) = 1 - 2^(-t / h), h = 7 years: fade 0.33 at month 48, 0.70 at month
  144 and 0.98 at month 504. It is on by default and calibrated (ADR 0103, P153). The agent
  model's wage floor grows with the A multiplier (`systems.rs`, the floor times
  `drift[country][0]`). The benchmark harness, which runs the nesting check (ADR 0583), sets
  drift off: shocks there are read against the steady state.
- **The drift's size.** The A multipliers the probe printed run from 0.10 to 2.59 at month 144 and
  from 0.04 to 3.85 at month 504. The world at the comparison's horizon is far from the data
  state; the reference is solved at the data state.
- **A precedent.** The reference already has a moving reference (ADR 0243, amended by ADR 0421):
  `path::at_month` solves the frictionless equilibrium at each date of the trend path, growing
  productivity and the value of non-employment together. The initial drift is the same kind of
  change to fundamentals, fading instead of constant.
- **The design's target.** ADR 0103 names dynamic hat algebra (Caliendo, Dvorkin and Parro 2019)
  as the target once forward-looking saving and investment exist; the reference does not solve a
  transition path, only equilibria at given fundamentals.

## Measurements

Ratio of the simulated effect to the reference effect, month 144 unless marked; order US output,
China output, China to US flow, US manufactured price, mean wage. "Draws" is the gate as graded
(K = 8 members with the registered prior draws); "no draws" clears the priors.

The reference as registered (static, data state):

| Run | US out | CN out | Flow | Price | Wage |
|---|---|---|---|---|---|
| Draws (graded) | 0.884 | 0.937 | 0.905 | 0.945 | 0.620 |
| Drift off, draws | 0.881 | 1.419 | 1.000 | 0.998 | 0.847 |
| Drift off, no draws | 0.744 | 1.002 | 1.000 | 1.005 | 1.003 |
| Drift off, no draws, month 504 | 0.994 | 1.001 | 1.000 | 1.000 | 0.995 |
| Drift off, draws, month 264 | 0.747 | 1.118 | 1.000 | 1.002 | 0.763 |

The reference solved at the drifted fundamentals of the tick read (each country's A and L0 at that
tick's multipliers, its value of non-employment at the A multiplier, baseline and branch alike):

| Run | US out | CN out | Flow | Price | Wage |
|---|---|---|---|---|---|
| No draws | 0.682 | 0.958 | 1.015 | 1.017 | 1.030 |
| Draws | 0.949 [0.908, 0.996] | 2.007 [1.445, 2.650] | 1.007 | 1.010 | 1.008 [0.916, 1.086] |
| No draws, month 504 | 1.010 | 1.011 | 0.997 | 0.999 | 1.003 |

Holding the floor undrifted instead (the reference's non-employment value at the data state) gives
the same table except the wage: 0.975 (no draws), 0.954 (draws), 0.916 (month 504).

## Reading

- The drift is the wage gap. Drift off, or the reference at the drifted fundamentals, takes the
  graded mean wage from 0.620 to 0.85 or 1.008, and without draws to within 3%.
- Both like-for-like comparisons converge. At month 504, where the drift has nearly faded, the
  no-draw model is within 1.1% of the reference on every outcome, drift off against the static
  reference and drift on against the drifted one. The remaining month-144 gap in US output (0.68
  to 0.74 without draws) is adjustment still under way, as #1030's frictionless runs showed.
- The floor has to move with the drift. With the floor held at the data state the month-504 wage
  is 0.916; with it at the A multiplier, as the agent model grows it, 1.003. Growing the floor
  with productivity is also what the moving reference does (ADR 0243).
- The drifted reference does not pass the gate. With draws, China output reads 2.007 [1.445,
  2.650], outside the interval and the 12.5% band, where the static reference read 0.937. Without
  draws it is 0.958. The prior draws, not the drift, carry this gap, as they carry the reversed
  member of #1039 (kappa1 0.40, eta 0.11); #1041 takes it up. The change is chosen on what it compares, and it moves
  the failure rather than removing it.

## Options

- **A. Run the comparison with drift off.** Like for like, but it grades a model the gate does
  not run: drift is on by default and calibrated (ADR 0103).
- **B. Solve the reference at the drifted fundamentals of the tick each effect is read at.** Each
  country's A and L0 at `drift_factors` of that tick, its value of non-employment at the A
  multiplier; baseline and branch alike; the frictions-on comparison, the month-48 report and
  `explain --reference` each at their own tick. The nesting check is unchanged (its harness runs
  drift off, so the multipliers are one). This is ADR 0243's moving reference applied to the
  initial drift: the reference becomes the equilibrium of the fundamentals the run has at that
  date.
- **C. Keep the static reference and read the gap as the drift's.** The gate then fails on a
  difference in inputs, not in the economics it exists to check.
- **D. A dynamic reference along the drift path** (transition dynamics under foresight, Caliendo,
  Dvorkin and Parro 2019). The most complete, and ADR 0103's target, but it needs forward-looking
  saving and investment the reference does not have; out of scope for 1.0.

Recommendation: B, because it compares the model as it runs with an equilibrium of the same
fundamentals, extends a decision the reference already makes (ADR 0243), and changes neither the
outcomes, the horizon nor the criterion (ADRs 0581, 0582, 0584; P195, P197). D stays the 1.x
target. The change is made after results; its measured effect is to move the failure from the
mean wage to China output under the prior draws.

## Sources

- Caliendo, L., Dvorkin, M. and Parro, F. (2019). Trade and labor market dynamics: general
  equilibrium analysis of the China trade shock. Econometrica 87(3), 741-835.
- Boehm, C., Levchenko, A. and Pandalai-Nayar, N. (2023). The long and short (run) of trade
  elasticities. AER 113(4), 861-905 (the horizon of RFC 0434).
- `tests/perf/p3-gate.md`, "Attribution of the mean-wage gap (#1030)".
