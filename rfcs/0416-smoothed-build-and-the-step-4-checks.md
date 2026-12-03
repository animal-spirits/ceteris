# RFC 0416. The smoothed calibration build and the RFC 0392 step 4 checks

Status: accepted; D1 amended by RFC 0417 (ADR 0533: the soft clamp), D3 by RFC 0418 (ADR 0534: prices and wages on the ladder)
Date: 2026-12-03
Design sections: 15.2, 15.7; inference SPEC Branch A, Invariants; ADR 0096, ADR 0113 (amendment)
Release: 1.0, P2 (Branch A)
Research: the step 3 measurement (RFC 0415); this RFC's survey of shared parameters; issue #227

## Summary

RFC 0392 step 4 adds the soft clip and softmax rationing of calibration builds (ADR 0096) and
runs the gradient check against `ceteris-reference` (ADR 0113's amendment). RFC 0415 moved the
check of rounded outputs and the 12-tick horizon to this step and required its criterion to be
fixed before the run. Three things are open: what the smoothed build smooths, what a derivative
check against the reference can mean, and how rounded outputs are judged when the ledger's
1e-4 money rounding stays in the smoothed build. This RFC fixes all three before any run of the
smoothed build.

The reference solves the frictionless equilibrium from a `ceteris export` (`Model::new`,
`solve::equilibrium`); it has no tick. Its derivatives are those of the equilibrium, so the
seeded adjustment speeds of step 3 have derivative zero there. A survey of the parameters the
reference reads found one that both models treat the same way: the value-added substitution
elasticity `econ.sigma_fl` (P08). Both hold A, VA0, L0 and the value-added shares fixed (the
engine builds none of them from it; the reference reads them from the export) and move only rho
in the CES value-added and labour-target equations (engine `labour`, `cap_output`, `demand`;
reference `Model::new`). `trade.theta_scale` is the same in both too but is a plain f64 in the
engine's sourcing; `econ.sigma_demand` and the PIGL parameters are re-inverted by the reference
at solve time while the engine holds its build's weights; `u_star` re-derives base income;
`border_nu` is not read by either at solve time.

## Decisions

### D1. What the smoothed build smooths

Options:

- A. The two kinks ADR 0096 names. Every step clip `clamp(-c, c)` (the wage rule,
  `labour::wage_step_at`; the price rules, `price_step_at` and `reprice_anchored`) becomes
  `c tanh(x / c)`. The fill ratios of `Rationing::Priority` and `Mixed` replace their `min` and
  `max` by the soft forms at temperature `tau` (fill-ratio units), `smin(a, b) = -tau ln(e^(-a /
  tau) + e^(-b / tau))` and `softplus(x) = tau ln(1 + e^(x / tau))`. `tau` is the largest of
  1e-2, 1e-3 and 1e-4 at which posted prices and wages after 12 ticks of the P2 golden
  scenario from tick 24 differ from the release build by at most 1e-3 relative (a bias budget,
  fixed here). Every other branch (the downward rigidity `dlnw < 0`, the wage gain cap, the
  `max(0)` floors, the clearing test `D <= A`) keeps its primal outcome and gradients are
  conditional on it, as ADR 0096 says of discrete events. The setting is a calibration-build
  switch on the world, not state; off, the build is the release build bit for bit.
- B. Smooth every branch.
- C. A fixed `tau` without a bias budget.

Recommendation: A, because it is ADR 0096 as written, keeps the smoothing bias bounded by a
number fixed before the run, and leaves branches whose kinks are measure zero on a path to the
primal rule (a check sits off them); B multiplies the bias for no measured need, C leaves the
bias unbounded.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-03.
Row: ADR 0530

### D2. The check against `ceteris-reference`

Options:

- A. An implicit-derivative check. Seed `econ.sigma_fl` (the engine reads it through the seed
  list at its three tick sites). Run `small_world()` frictionless (`EconParams::frictionless()`)
  in `Dual<1>` for the ticks `v1_fixture_frictionless_matches_reference` uses; the tangents of
  log prices and log wages, each deflated by the world price index as in that test, converge to
  the derivative of the long-run state. The reference's derivative is the central difference of
  `solve::equilibrium(&Model::new(inp))` at `sigma_fl (1 +- 1e-4)` (a Newton solve at
  tolerance `TOL`, so the difference is far above its noise). Pass: every component within 1%
  (V1's tolerance mode, ADR 0022, the same bound the level check uses) of the largest absolute
  derivative of its block, and the sign of every component above 10% of that largest equal. The
  check also asserts that the fixture's long-run labour differs from L0 in some enterprise, so
  the CES derivative is not zero by normalisation.
- B. Compare tick-level tangents with a tick of the reference: it has none.
- C. Seed `econ.sigma_demand` and pin the reference's PIGL weights at their base inversion.

Recommendation: A, because it compares what the reference computes (equilibria) through the one
parameter both models hold the same things fixed for, and uses the tolerance the model-to-model
level check already carries rather than a new one; C needs a reference change that alters its
independence, B is not available.

Decision: A, recommended, under the same rule, 2026-12-03.
Row: ADR 0531

### D3. The 12-tick check on the P2 golden scenario, rounded outputs included

Options:

- A. On the smoothed build, seeds `econ.kappa_w`, `econ.delta_w`, `econ.eta` and
  `econ.sigma_fl`, 12 ticks from tick 24, the seven output blocks of step 3. Prices and wages:
  ADR 0096 unchanged (`h = 1e-6 max(1, |theta|)`, 1e-6 relative to `max(1, |fd|)`). Rounded
  outputs (employment, employed, output, sales, income): the reference difference carries its
  own error, so each component is compared with the central differences `D(h)` on the ladder
  `h = 10^-k max(1, |theta|)`, k = 6, 5, 4, 3, with the a posteriori bound
  `e(h) = |D(h) - D(10 h)|` (Stepleman and Winarsky 1979); it passes when
  `|dual - D(h)| <= 1e-6 max(1, |D(h)|) + e(h)` at some h of the ladder with
  `e(h) <= 1e-3 max(1, |D(h)|)`. A component with no such h is unresolved; the test reports the
  count per block, and prices and wages may have none.
- B. A fixed rounding slack.
- C. Prices and wages only.

Recommendation: A, because the money rounding is in the reference difference, not the tangent
(RFC 0415), and a test against a noisy reference must carry that reference's own error, here
estimated by a rule fixed now rather than a slack chosen from results; B is what RFC 0415 D1
rejected, C drops outputs ADR 0096 covers.

Decision: A, recommended, under the same rule, 2026-12-03.
Row: ADR 0532

## Spec changes

- inference SPEC, Methods (calibration-build smoothing): the soft forms, `tau` and its bias
  budget, the switch (ADR 0530).
- inference SPEC, Invariants and Branch A tests: the reference check (ADR 0531) and the
  12-tick check (ADR 0532).
