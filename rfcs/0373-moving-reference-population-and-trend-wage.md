# RFC 0373. Moving reference: population on the path and the trend wage step

Status: accepted
Date: 2026-11-30
Design sections: 8.6, 15.2, 15.3; ADRs 0089, 0106, 0243; econ SPEC "Moving reference"
Release: 1.0 (P4 Branch F, #211)
Research: [balanced-growth spike](../docs/research/balanced-growth-spike-2026-11-30.md)

## Summary

The #211 spike found that the path solver paid pops 1 / (1 + n)^t of the wage bill, which broke
Walras's law (a bug, fixed with its test in the same PR). Two gaps in ADR 0243's text remain.
It scales effective labour but says nothing about population, so the reference's income per
person grows at n_i + g_i instead of the g_i its Demand bullet describes. And its wage step
`clip(pi^e + g_i + kappa_w (x_i + u*_i))` puts expected inflation back inside the clip that
ADR 0106 took it out of; the as-built rule and the econ SPEC Labour section follow ADR 0106.

## Decisions

### D1. Does population grow on the reference path?

Options:

- A. Each pop's population grows with its labour force, at (1 + n_i)^t: income per person on the
  path grows at g_i, as ADR 0243's Demand bullet says, and Boppart's closed form applies to it.
- B. Population stays at 2000: per-person income grows at n_i + g_i, so PIGL shares drift with
  labour-force growth, which the ABM's own population (P4 demography) will not show.

Recommendation: A, because it is the path ADR 0243 describes and keeps labour-force growth out of
the non-homothetic drift.

Decision: A, recommended, under Antonio's standing go-ahead of 2026-11-30 (accepts every
recommended option); Antonio may override.
Row: ADR 0417

### D2. Where does g_i enter the wage step?

Options:

- A. Outside the clip, beside pi^e: `dlnw = pi^e + g_i + clip(kappa_w (x_i + u*_i), -c_max,
  c_max)`, times (1 - delta_w) when negative. At x = -u* the step is exactly pi^e + g_i, as
  ADR 0243 requires; trend growth, like expected inflation (ADR 0106), is not an adjustment and
  is not clipped. With g_i = 0 it is the as-built rule bit for bit.
- B. ADR 0243 as written, the clip around all three terms: reverses ADR 0106 for pi^e and moves
  every run with pi^e != 0 (the P5 anchor runs).

Recommendation: A, because it keeps ADR 0106 and is golden-neutral until P8 sets g_i.

Decision: A, recommended, under the same go-ahead, 2026-11-30.
Row: ADR 0417

## Spec changes

- econ SPEC, Moving reference: the wage step takes D2's form; the Reference paragraph grows
  pops' effective labour and population with the labour force (D1); ADR 0417.
