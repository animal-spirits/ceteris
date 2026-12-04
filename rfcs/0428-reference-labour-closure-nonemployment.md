# RFC 0428. The reference's labour closure: a wage floor at the value of non-employment

Status: accepted
Date: 2026-12-04
Design sections: 8.7 (labour), 17 (parameter register), 19 (GE reference model); econ SPEC GE
reference model
Release: 1.0, P5 (#993; from #992, refs #989 and the border x10 criterion, ADR 0090)
Research: [labour-closure-nonemployment-2026-12-04.md](../docs/research/labour-closure-nonemployment-2026-12-04.md)
(#993)

## Summary

The reference GE model holds employment at the natural rate in every province, so where value
added per unit cannot pay a positive wage it has no equilibrium: on the CI pack the border shock
past x2.28 drives one Slovenian province's wage to zero (RFC 0427). This RFC gives each
province's labour market a floor, the value of non-employment, z = 0.47 of the base wage in the
province's own consumer prices (Chodorow-Reich and Karabarbounis 2016, the lowest of their
measured values): the wage is at least the floor, employment at most the natural rate, and one
of them binds. Where the floor is slack the reference is unchanged. Households are paid the wage
bill, so the price index replaces a goods market's equation instead of a labour market's.

## Decisions

### D1. How the reference's labour market closes where value added cannot pay a wage

Options:

- A. Keep full employment at the natural rate: no equilibrium past the corner, so no reference
  for the x10 border criterion on any pack where a province's value added per unit reaches
  zero.
- B. A zero-wage corner: labour becomes a free good with employment indeterminate, and ln w,
  the reference's unknown, has no value (Mathiesen 1985); the agent model's frictionless wage
  halves towards it each tick.
- C. Legislated minimum wages (design 8.7): seven of the countries had no statutory minimum in
  2000 (Austria, Cyprus, Denmark, Finland, Germany, Italy, Sweden), and a minimum wage as a
  policy lever is beyond v1 (design 23.7).
- D. A floor at the value of non-employment, as a complementarity: w >= z w0 P / P0 and
  L* <= N, one binding. Workers do not work for less than not working is worth to them: the
  outside option of search models (benefits plus the value of non-working time) and of
  non-employment states in trade models (Caliendo, Dvorkin and Parro 2019; Kim and Vogel 2021).
  It nests A where the floor is slack.
- E. A smooth labour supply (a Frechet distribution of reservation values, as Kim and Vogel's
  participation margin): moves every equilibrium, not only the corner, and adds a parameter
  with no calibration target in the pack.
- F. Downward nominal wage rigidity (Rodriguez-Clare, Ulate and Vasquez 2020): a dynamic
  constraint with no floor at a steady state.

Recommendation: D, because it is the closure with a measured parameter that gives the reference
an equilibrium everywhere value added is positive, leaves it unchanged wherever the floor is
slack (every pack's base: the data state's wage is 1 / z = 2.1 times its floor), and puts a
large negative shock where the evidence puts it, in employment rather than the wage (Kim and
Vogel: employment and participation carry 84% of the China shock's income loss for non-college
workers). A over-states wage losses and has no answer at the corner; B and F have no static
floor; C has no data for seven countries and is a lever v1 does not model; E changes the
calibrated equilibrium everywhere.

Decision: D, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-04.
Row: ADR 0566

### D2. The floor's level

Options:

- A. 0.47, Chodorow-Reich and Karabarbounis (2016, Table 4) with separable preferences or
  constant Frisch elasticity, the lowest of their measured values.
- B. 0.71, Hall and Milgrom (2008).
- C. 0.955, Hagedorn and Manovskii (2008), which CRK rationalise with non-separable
  preferences (0.96).
- D. 0.40, Shimer (2005), benefits only.

Recommendation: A, because it is a measurement, not a value calibrated to match the
unemployment volatility of a search model (B and C), and it includes the value of non-working
time that D leaves out. The lowest measured value is also the one that binds least: the floor
then acts only where the corner would otherwise end the equilibrium. Country values from
replacement rates are a later refinement (follow-up issue).

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-04.
Row: ADR 0567

### D3. The floor's units

Options:

- A. The province's consumer price index (its row of the world price index's weights over its
  consumer prices, based at the base delivered prices): the value of not working is consumed
  where the worker lives, and the system stays homogeneous of degree zero in prices and wages.
- B. The world price index: simpler, but understates the floor where a shock makes local
  consumer prices dearer than the world's.
- C. Nominal: breaks homogeneity, so the index normalisation would change the real floor.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-04.
Row: ADR 0568

### D4. The agent model

The agent model's frictionless wage takes the same floor so that the reference stays its rest
point (econ SPEC, Frictionless mode): a follow-up issue, Working stage, with the reference's
closure as its oracle.

Decision: the agent model takes the same floor in a follow-up issue, recommended, taken under
Antonio's standing rule (ADR 0528), 2026-12-04.

Implemented in #996 for frictionless mode (econ SPEC, Frictionless mode): the floor z w0 P / P0
at last tick's buyer prices, grown with the country's A multiplier under drift. Decision: the A
multiplier, as the reference grows the floor with A, recommended, taken under Antonio's standing
rule (ADR 0528), 2026-12-04. The floor with frictions on changes ADR 0019's wage rule and is a
separate RFC.

## Findings

On the CI pack the reference now solves border x3, x5 and x10 by continuation from the base root
(residuals 2.8e-13, 3.7e-13, 7.9e-12; step in t never below 0.02), where under the natural-rate
closure the branch ended near x2.28. 384, 500 and 531 of 1,340 provinces sit at their floor;
world employment falls 0.30%, 0.46% and 0.63% below the natural rate, concentrated in small open
economies (at x10: Malta 96% unemployment, Cyprus 86%, Estonia 81%, Slovakia 75%, Luxembourg
74%; no province of China, Germany, France, Japan, the US or ROW at its floor). Every base floor is slack
(lowest a = 0.26). The agent model's floor is #996 (D4). Detail: the study's results.

## Spec changes

- spec 08, 8.7 labour: the value of non-employment as the floor of the wage.
- spec 17, parameter register: the value of non-employment, 0.47 of the base wage, literature.
- econ SPEC, GE reference model: the complementarity labour equation, households paid the wage
  bill, the dropped market, the natural-rate start, and the CI pack's border sweep.

## Output

`solution.json`'s `dropped_province` becomes `dropped_market`, the active (province, good) cell
whose equation the price index replaces, row-major.

## Tests

- `ceteris-reference` `tests/labour_closure.rs`: the Fischer-Burmeister function is zero exactly
  on the complementarity set (`fischer_burmeister_is_zero_on_the_complementarity_set`); a fixture
  province whose productivity falls to a fifth stops at its floor with unemployment above the
  natural rate, and every province satisfies the complementarity
  (`a_province_below_its_floor_takes_unemployment`).
- `tests/path.rs`: the floor grows with productivity on the growth path
  (`the_floor_grows_with_productivity`).
- The fixture's reference and golden hashes are unchanged (the floor is slack at its base).
