# RFC 0561. Under the initial drift the wage floor grows with labour's marginal product

Status: accepted
Date: 2026-12-23
Design sections: 8.7, 14.7
Release: 1.0, P3 gate item 6 (#1702, #171)
Research: [A country shrinking to nothing: the reference near its shutdown edge, and the floor that takes it there](../docs/research/reference-shutdown-edge-2026-12-23.md)

## Summary

The wage floor is the value of non-employment, 0.47 of the base wage (ADRs 0566 to 0568). Under the
initial drift (ADR 0103) it grows with the country's A multiplier, in the agent model (RFC 0428 D4)
and in the reference (ADR 0594). That multiplier is alpha phi, TFP times the growth of the fixed
factor, because the drift writes VA(A, F0 phi, L) as VA(A phi, F0, L / phi). Labour's marginal product
does not grow so: at sigma_FL = 0.8 capital raises it to a bound. A country whose capital grows
enough is priced out of work by its own growth, 69% of Bulgaria at month 204 on the CI pack, and
further along the reference has no equilibrium. This RFC grows the floor with labour's marginal
product at base employment, which is what its source measures it against.

## Decisions

### D1. With what does the floor grow under the initial drift?

Options:

- A. The A multiplier, alpha phi (now). Right on a path of TFP alone; under capital deepening the
  floor passes the most labour can produce, and under capital loss it falls faster than the wage.
- B. TFP, alpha. Always payable, but the floor then ignores capital, so its ratio to the marginal
  product drifts away from the measured 0.47.
- C. The marginal product of labour at base employment,
  alpha ((1 - s_L) phi^rho + s_L)^((1 - rho) / rho), s_L the country's labour share: alpha where F
  stands still, alpha phi^(1 - s_L) at sigma_FL = 1.
- D. The floor of the data state. Measured in RFC 0437: the reference's mean wage misses by 8% at
  month 504.

Recommendation: C. Chodorow-Reich and Karabarbounis (2016; NBER w19678, p. 4) measure the
opportunity cost of employment as a share of the marginal product of employment and find it moves
roughly in proportion to it, elasticity above 0.8 and typically near 1. A and C agree where only TFP
moves, which is the case RFC 0428 reasoned from. Base employment, not actual, because a floor tied to
the marginal product at actual employment could never bind.

Decision: C, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23. The goldens it moves
are his to bless.
Row: ADR 0934

## Against the registered comparison

The change comes after item 6's results on the CI pack and before any on the full pack. Outcomes,
horizons, the band and every pass number (ADRs 0581 to 0585, 0606 to 0608) are unchanged, and agent
model and reference change alike. It applies wherever the drift is on, so other gate items read with
the drift on are run again before a verdict.

## Measured

On the CI pack calibrated at 099f58b the reference solves at all nine months item 6 reads:

| Month | Provinces at the floor, A then C | Mean-wage effect of the tariff, A then C | Least employed country under C |
|---|---|---|---|
| 48 | 152, 166 | -0.5626, -0.5695 | Slovenia, 0.854 of natural |
| 204 | 121, 166 | -0.4003, -0.4094 | Slovenia, 0.865 |
| 444 | 111, 167 | -0.3639, -0.3748 | Slovenia, 0.869 |

The other four effects move by less than 0.3%. Under A Bulgaria is at 0.31 at month 204.

## Spec changes

- 8.7 (labour): the floor's growth under the drift (ADR 0934).
- 14.7 (equilibrium comparison): the reference's value of non-employment grows as the run's floor does
  (ADR 0934, amends ADR 0594).
- econ SPEC, Frictionless mode.

## Tests

- `ceteris-econ` `production.rs`: the growth is alpha at phi = 1, less than proportional to phi,
  bounded, and phi^(1 - s_L) at sigma_FL = 1
  (`capital_deepening_raises_the_marginal_product_to_a_bound`).
- `ceteris-reference` `tests/path.rs`: the drifted inputs' floor grows as a central difference of value
  added in labour does.

## Out of scope

- The growth path of ADR 0243 (`path::at_month`) moves TFP alone, where A and C agree.
- `f_gap`, the drift's capital gap, is the log capital-output gap over s_L, exact for Cobb-Douglas VA;
  at sigma_FL = 0.8 it overstates large gaps (#1715).
