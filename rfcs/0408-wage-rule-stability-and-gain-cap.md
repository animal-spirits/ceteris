# RFC 0408. The wage rule's stability condition, a per-province gain cap, and P39's range

Status: accepted
Date: 2026-12-01
Design sections: 8.6, 15.2, 17.1 (P39); `specs/econ/SPEC.md` (Wages); `specs/trade/SPEC.md`
(Block gain); `specs/workbench/SPEC.md` (draws); ADRs 0019, 0096, 0106, 0263, 0267, 0436, 0506
Release: 1.0, P9 (#910, from queue study S2 and its CI-pack rerun #905)
Research: [Stability of the wage rule](../docs/research/wage-rule-stability-2026-12-01.md)

## Summary

On the calibrated CI pack the #905 box diverges at high kappa_w because the monthly wage rule
overshoots: a province's wage deviation moves by 1 - kappa_w Lambda_i a month, Lambda_i its
labour-demand slope, and past kappa_w Lambda_i = 2 it saws and grows. Lambda_i reaches 7.6 there
(agriculture at the 0.95 labour-share clip), so the limit is about 0.26, inside P39's prior of
0.05 to 0.5, whose top is about ten times what wage Phillips curves estimate. The price gains have
per-market caps at the share P03d of their limits (ADRs 0263, 0506); the wage gain has none. This
RFC states the condition with its proof, caps each province's gain the same way, narrows P39 to
the evidence, and makes the S2 harness see clip-bound cycles.

## Decisions

### D1. What condition is stated, and how is it proved?

Options:

- A. The econ SPEC states kappa_w Lambda_i < 2 in every province as the wage rule's stability
  condition, for every sign of pi^e and with downward rigidity (the study's Lemma 2: the step is a
  continuous piecewise-affine map whose two slopes lie in (-1, 1)), with the written proof in the
  study; the coupled tick stays a measured statement (ADR 0267's block per branch), since with
  rigidity the joint map is piecewise linear and its joint spectral radius is not bounded by the
  branches. Lean is deferred until a Lean check runs in CI, which needs a workflow change only
  the owner makes (law 11).
- B. As A with the lemmas also in Lean 4 now, unchecked by CI.
- C. State the weaker limit (2 - delta_w) / (1 - delta_w), which holds only while pi^e is near 0.

Recommendation: A, because the scalar lemmas are short enough that a written proof is complete,
a Lean file that CI never builds would rot unseen, and C fails in any inflationary state.

Decision: A, recommended, under Antonio's standing instruction of 2026-11-30 (decide by
evidence, accepted now); Antonio may override.
Row: ADR 0510

### D2. Is each province's wage gain capped?

Options:

- A. Yes, live: each tick E1 reads Lambda_i = -dx_i / d ln w from the province's own targets by
  central difference (step 1e-6 in ln w) and runs kappa_w,i = min(kappa_w, 2 m / Lambda_i), m
  the gain share P03d of ADR 0263, held at its primal value for tangents as the clip is (ADR
  0096). The coupled block applies the same cap with its Lambda_p = sum L beta, so the
  calibration's block limits see the rule the run uses. At the start kappa_w 0.1 the cap binds
  nowhere on the fixture or the CI pack, and runs that do not reach it are bit-identical.
- B. Yes, fixed at load from the calibrated state, like the price caps' J: no per-tick cost, but
  blind to scenarios that move labour shares or prices far from the calibration.
- C. No cap; reject a parameter vector whose block is unstable at its own values (fail loud in the
  search and at a run's start).

Recommendation: A, because it keeps every run inside Lemma 2 whatever a scenario does, is the
same form as the price caps (one share P03d for every gain), and binds only past the evidence
range of D3; C leaves scenario runs unprotected.

Decision: A, recommended, under the standing instruction; Antonio may override.
Row: ADR 0511

### D3. P39's prior

Options:

- A. 0.01 to 0.15 per month, start 0.1 kept until the E2 search (#227) sets it. Gali (2011),
  Gali and Gambetti (2019) and Leduc and Wilson (2017) put kappa_w at 0.01 to 0.05 a month and
  nothing above 0.15 to 0.2; at 0.15 the condition holds on every CI-pack province before the
  cap. The ensemble draw (workbench stream 3) and the E2 search box follow.
- B. As A with start 0.03 now: moves every golden now and again when the search sets it.
- C. Keep 0.05 to 0.5: most of its width is past the evidence and, on the CI pack, past the limit.

Recommendation: A, because the evidence fixes the range and the search, not a hand value, should
move the start, once.

Decision: A, recommended, under the standing instruction; Antonio may override.
Row: ADR 0512

### D4. How does the S2 harness detect divergence?

Options:

- A. Beside the growth of the kappa1 derivative from month 24 to 47, count the provinces whose
  wage change flips sign every month from 36 to 47, and call a point unstable on either. A
  clip-bound sawtooth holds the step's tangent at zero, so growth alone misses it (2 of 7 such
  points on the CI pack).
- B. Growth only, as #905 measured.

Recommendation: A, because the clip turns a growing cycle into a bounded one that is still a
10% wage swing a month.

Decision: A, recommended, under the standing instruction; Antonio may override.
Row: ADR 0513

## As built

`ceteris_econ::systems::labour` caps the gain per province (`SLOPE_STEP`); the counted clip
uses the capped gain. `ceteris_calibrate::block::Wage::Rule` carries the share and scales each
province's gains by min(1, 2 m / (kappa_w Lambda_p)). Tests: `wage_gain_cap_keeps_the_rule_inside_its_limit`
(P2 fixture: at kappa_w 3 the capped rule converges without a sawtooth or a clipped step; with
P03d moved to 1.5 it saws) and `the_rule_is_capped_at_the_share_of_its_limit` (block). The P3
workbench golden moves twice: by the cap for member 3 only (kappa_w 0.279, P03d 0.31, the one
draw whose cap binds), then for all eight members by D3, since stream 3 now draws P39 over
0.01 to 0.15; the other goldens are unchanged. The S2 harness (`identification growth`) prints the
sawtooth share; `block_region` reads a box's block radii at its own parameters and the kappa_w
limit.

## Spec changes

- `specs/econ/SPEC.md`, Wages: the condition and the cap (D1, D2); P39 row (D3).
- `specs/trade/SPEC.md`, Block gain: the block applies the wage cap (D2).
- Spec 17, P39: range (D3).
- `specs/workbench/SPEC.md`, stream 3: draw range (D3).
- Spec 15.2: the search keeps kappa_w inside each province's cap (D2).
