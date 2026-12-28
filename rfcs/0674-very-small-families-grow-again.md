# RFC 0674. Very small families grow again

Status: accepted
Date: 2026-12-28
Design sections: 6.2, 17.1 (P318); pop SPEC (Fertility); amends RFC 0662 D2
Release: 1.0, P4 (#1920)
Research: none of its own; the sources are read below

## Summary

The first item of the P4 gate ran for the first time on 28 December 2026, on the full pack from 2000 to July 2010 with incomes held. Births per woman are within 0.3 of the United Nations' for 78% of people and life expectancy within 1.5 years for 66%, where the gate asks for 90% (ADR 0335). This RFC takes up what the run shows about births. The run also showed a fault in the rule for lives, mended with it.

## What the run shows

| Births per woman | Run, 2010 | United Nations, 2010 |
|---|---|---|
| Russia | 1.19 | 1.59 |
| Ukraine | 1.11 | 1.44 |
| United Kingdom | 1.64 | 1.92 |
| Italy | 1.25 | 1.44 |
| Spain | 1.21 | 1.37 |
| Germany | 1.39 | 1.40 |
| Japan | 1.35 | 1.36 |
| Korea | 1.46 | 1.23 |

RFC 0662 leaves a country below its floor of 1.77 where it is. The countries that were far below it in 2000 went up. Goldstein, Sobotka and Jasilioniene (2009): in Spain and nine formerly communist countries by 0.30 to 0.45 from their lows. Much of the low was women having their children later, which lowers a year's births and not how many children women end up with.

Countries with larger families miss on both sides, Ethiopia and Nepal by falling faster than the rule and Nigeria, Egypt and Algeria by falling less. Their mean error is 0.04. No figure of 2000 in the pack tells them apart, so this RFC leaves them.

## Decisions

### D1. What happens below the floor?

- A. A country closes its distance to the floor by 11% in five years: 0.89 of it is left, as Raftery, Alkema and Gerland (2014) fit to 54 five-year periods of the 21 countries whose rate had turned up. The floor stays P304 = 1.77, what women born in 1975 had in the countries that are through the fall, so a year's births go towards what women have in their lives.
- B. The same towards 2.1, the United Nations' figure until 2010. RFC 0662 D2 C rejects it: in the 37 countries rates have not gone back there.
- C. As now.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28.
Row: ADR 1212

## Pass criteria

Fixed after the run above and before any run with the rule.

1. CI pack, incomes held, 2000 to 2010: a country below the floor rises by at most a fifth of its distance to it and 0.05. The rest of RFC 0662's first criterion stands.
2. No stored result moves.
3. Full pack: the gate's own line. From the table of the first run I expect births within 0.3 for 84% of people, 3 points more than its rounded figures give now, so still a miss.

## Results

CI pack, incomes held, 28 December 2026 (`families_get_smaller_on_the_ci_pack`).

| Births per woman | 2000 | 2010 | United Nations, 2010 |
|---|---|---|---|
| Czechia | 1.15 | 1.26 | 1.51 |
| Spain | 1.21 | 1.31 | 1.37 |
| Italy | 1.25 | 1.34 | 1.44 |
| Japan | 1.35 | 1.43 | 1.36 |
| Germany | 1.39 | 1.46 | 1.40 |
| United Kingdom | 1.64 | 1.67 | 1.92 |
| United States | 2.03 | 1.94 | 1.92 |

1. Met. The largest rise is Czechia's, 0.11, against 0.18 allowed.
2. Met: the section is off by default.
3. Not run yet. It needs the owner's machine.

## The gate's limits beside the United Nations' own forecasts

For whoever judges the gate. Its limits stay as they are.

| | Error out of sample | This model, first run |
|---|---|---|
| Births per woman, two five-year periods on | 0.41, root mean square (Alkema et al. 2011, Table 3) | 0.34 |
| Life expectancy, ten years on | 1.07 years, mean absolute; men, without the countries with an AIDS epidemic (Raftery et al. 2013, Table 1) | 2.03, all countries |

In the second study the range that should hold 80% of countries reaches 1.66 years to either side.

## Known limits

- Women in eastern Asia did not have more children again. Korea, 0.23 too high in the first run, is further off with this rule.

## Spec changes

- 6.2 and pop SPEC, Fertility: below the floor. 17.1: P318.

## Tests

`births.rs`: a country below the floor goes back at the pace. `population_ci.rs`: criterion 1. `health.rs`: output without people changes no one's income.

## References

- Alkema, L., A. Raftery, P. Gerland, S. Clark, F. Pelletier, T. Buettner and G. Heilig (2011). Probabilistic projections of the total fertility rate for all countries. Demography 48(3).
- Goldstein, J., T. Sobotka and A. Jasilioniene (2009). The end of "lowest-low" fertility? MPIDR Working Paper 2009-029.
- Raftery, A., L. Alkema and P. Gerland (2014). Bayesian population projections for the United Nations. Statistical Science 29(1).
- Raftery, A., J. Chunn, P. Gerland and H. Sevcikova (2013). Bayesian probabilistic projections of life expectancy for all countries. Demography 50(3).
