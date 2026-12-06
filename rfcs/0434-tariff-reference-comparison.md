# RFC 0434. The tariff experiment against the reference equilibrium

Status: accepted
Date: 2026-12-06
Design sections: 14.7, 17
Release: 1.0, P3 gate item 6 (#1020, #171)
Research: [The tariff experiment against the reference equilibrium: what to compare, when, and the pass criterion](../docs/research/tariff-reference-gap-criterion-2026-12-06.md)

## Summary

Design 14.7 compares a tariff branch with the reference equilibrium solved from the same initial
data and flags the gap where they diverge; `ceteris explain --reference` already prints the gap on
the two ensemble outcomes, with no criterion. This RFC fixes, before any run, what the P3 gate's
tariff experiment (J2: US +25 points on manufactured imports from China at month 24) compares and
when it passes. The J2 outcomes are compared in real terms, over the world price index, as V1
compares levels (ADR 0022). The long-run effect is read ten years after the edit, the upper end of
the 7 to 10 years Boehm, Levchenko and Pandalai-Nayar (2023) find trade elasticities take to
converge; month 48 is reported beside it as the short run, with no criterion. Two checks pass the
item: a frictionless nesting check graded at the toy zoo's large-shock tolerance, and the
frictions-on check, which passes an outcome when the reference effect is inside the simulated
interval, or the signs agree and the gap is within 12.5% of the reference effect, the published
long-run elasticity range over its midpoint. The same test raises the 14.7 flag. Provinces at the
wage floor stay in: both models now close the labour market the same way (ADRs 0566 to 0568, #996).

## Decisions

### D1. Which outcomes are compared, and in which units?

Options:

- A. The two ensemble outcomes `reference_gap` prints now (world price index, mean wage): nominal,
  and blind to the trade response the experiment is about.
- B. The four J2 outcomes as `p3_gate_ci` declares them: nominal, so a move of the agent model's
  price level, which the reference normalises away, reads as an effect.
- C. The four J2 outcomes over the world price index I of the same state, the normalisation V1
  uses (`EconWorld::price_index_weights`, the reference's index weights): US and China
  manufacturing output as supply at the base state's prices over its index, the China to US
  manufactured flow at origin prices over I (the agent model's 12-tick window mean, the
  reference's period flow), and the population-weighted mean of ln(q / I) over US provinces and
  manufactured goods; and the mean wage over I in place of the nominal one.

Recommendation: C, because it is the only choice both models measure in the same units, and it
keeps the quantities the gate already reports.

Decision: C, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-06.
Row: ADR 0581

### D2. At which horizon is the long-run effect read?

Options:

- A. Month 48, J2's horizon: two years after the edit, where the evidence puts the trade response
  at roughly 0.34 to 0.43 of its long-run size, so a gap is expected there.
- B. Ten years after the edit (month 144 for J2), the upper end of Boehm et al.'s 7 to 10 years,
  with month 48 reported beside it as the short run and no criterion on it.
- C. Until the paired effect stops moving, by a stopping rule applied during the run.

Recommendation: B, because it is where the evidence puts the long run, fixed in advance; C picks
the horizon from the result.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-06.
Row: ADR 0582, P195

### D3. What checks the comparison itself?

Options:

- A. None beyond the frictions-on gap: a defect and an economic gap then look alike.
- B. A nesting check: the calibrated pack run frictionless from its steady state by the benchmark
  harness (ADRs 0200, 0207), to its horizon, baseline and `tariff USA CHN 1 0.25`, against the
  reference's two equilibria; each D1 outcome's effect within 10% of the reference's, the toy
  zoo's tolerance for a large shock (`zoo_statics.rs`, #474). The frictionless model's rest
  points are the reference's equilibria (V1), so a miss is a defect of the comparison or the model.

Recommendation: B, because it separates a defect from economics before the gap is read as either.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-06.
Row: ADR 0583, P196

### D4. When does the frictions-on comparison pass, and when does the UI flag the gap?

Options:

- A. The reference effect inside the 90% CRN bootstrap interval of the simulated mean paired effect
  (the gate's interval, 1,000 resamples): at K = 8 the interval is a statement about the agent
  model's own sampling only, so any long-run difference fails, however small against the
  evidence.
- B. A relative band only, |simulated - reference| <= b |reference|: fails outcomes whose reference
  effect is near zero on noise alone.
- C. Pass when the reference effect is inside that interval, or when the signs agree and
  |simulated - reference| <= b |reference|, with b = 0.125, the published long-run elasticity
  range (-1.75 to -2.25) over its midpoint: a gap inside the spread of the estimate either model
  would be judged against is not one the evidence can see. The UI flag of 14.7 is the failure of
  this test, and `explain --reference` prints it per outcome.

Recommendation: C, because the band carries the evidence's own resolution and the interval covers
the near-zero outcomes.

Decision: C, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-06.
Row: ADR 0584, P197

### D5. What happens where the reference's labour closure binds?

Options:

- A. Exclude the provinces at the wage floor from both sides (#1020's fallback).
- B. Keep them: the reference's floor closure (ADRs 0566 to 0568) and the agent model's floor
  (#996, frictions on per RFC 0429) are the same closure, so a province at the floor is a valid
  cell of both. Report the number of provinces at the floor in each reference equilibrium, and
  fail the comparison, naming the stop, if the reference does not solve.

Recommendation: B, because the closures now match, and excluding cells would hide where the
models meet the floor.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-06.
Row: ADR 0585

## Where it runs

The nesting check and the K = 8 comparison run on the CI pack in `scripts/pack-ci.sh`, report-only
like gate items 1 to 3, and write the table into `tests/perf/p3-gate.md`; the full pack at K = 32
is owner-side.

## Spec changes

- 14.7, Equilibrium comparison: the units, horizon, checks and flag test (ADRs 0581 to 0585).
- 17: P195 (horizon), P196 (nesting tolerance), P197 (gap band).
