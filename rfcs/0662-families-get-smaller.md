# RFC 0662. Families get smaller

Status: accepted
Date: 2026-12-28
Design sections: 6.2, 17.1 (P14, P303, P304); pop SPEC (Fertility); extends ADR 0032
Release: 1.0, P4 (#1920)
Research: none of its own; the sources are read below

## Summary

In every run women of the same schooling have as many children as in 2000, for ever. The P4 gate asks for each country's rate of 2010 within 0.3 births per woman of the United Nations' (ADR 0335). In 72 poor and middle-income countries 70% of the fall in births came from women of the same schooling having fewer. This RFC lowers each country's rate once a year by what those countries saw, until it is as low as in the countries that are through the fall.

## Decisions

### D1. What makes families smaller?

| Source | Data | Finding |
|---|---|---|
| Schoumaker and Sanchez-Paez (2026) | 414 surveys, 72 countries | more schooling 0.021 births per woman a year, at the same schooling 0.049; schooling is 30% of the fall |
| de Silva and Tenreyro (2017) | world, 1960 to 2013 | a woman has 2 children fewer than one at the same income in 1960; the whole fall is 2.5 |
| Bongaarts (2013), Table 3 | 94 developing countries, 2010 | 1 point more child survival goes with 0.15 fewer births, a year of schooling with 0.09; higher income with fewer |

- A. Two parts: schooling, which the model has (each level its own rate, ADR 0719), and a yearly fall at the same schooling, the same for all countries that are not through it.
- B. The four gammas of 6.2: schooling, income, cities and child survival. The cross-section has them, but over time most of the fall comes at the same income and the same schooling, and none of the four then explains it.
- C. The United Nations' curve of the fall by country (Alkema et al. 2011). Its parameters are fitted to each country's past, the papers do not print them, and nothing the player does could change it.

Recommendation: A. P14 stays in the register for what B adds later, on what is left.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28.
Row: ADR 1189

### D2. How fast, and where does it end?

The United Nations (2020) has these births per woman. The last column is the rule below, with 0.021 a year for schooling.

| Region | 1990 | 2019 | A year | Rule for 2019 |
|---|---|---|---|---|
| Sub-Saharan Africa | 6.3 | 4.6 | 0.059 | 4.3 |
| Northern Africa and Western Asia | 4.4 | 2.9 | 0.052 | 2.4 |
| Latin America and the Caribbean | 3.3 | 2.0 | 0.045 | 2.0 |
| Eastern and South-Eastern Asia | 2.5 | 1.8 | 0.024 | 1.9 |

- A. By P303 = 0.049 births per woman a year, the median of the 72 countries, whatever the level, and in the last child above P304 = 1.77 by that times what is left. 1.77 is what women born in 1975 had in the 37 countries that are through the fall (Myrskyla, Goldstein and Cheng 2012, Table 2). That the pace slows over the last child is my assumption; the table above bears it out.
- B. A constant share of the distance to the end. Africa, which is farthest from it, would then fall fastest. In the data all regions fall by about the same number of births.
- C. Back up to replacement, 2.1, as the United Nations once assumed. In the 37 countries rates have not gone back there.

Recommendation: A. A country below 1.77 in 2000 stays there but for schooling.

Decision: A, recommended, taken under the same rule, 2026-12-28.
Row: ADR 1190

### D3. Do the levels of schooling come closer?

- A. Yes, by the rule that split the rates of 2000 (ADR 0719): the gaps between levels follow the country's rate, and are small where families are small. In Asia and Northern Africa the gaps became very small as rates fell (Schoumaker and Sanchez-Paez 2026).
- B. No, every level falls by the same share. The split of 2000 would then contradict that of later years.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-28.
Row: ADR 1191

It is part of `section.population`.

## Pass criteria

Fixed before the first run on a pack.

1. CI pack, incomes held, 2000 to 2010: a country more than half a child above the floor falls by 0.2 to 1.0 births per woman, the others by 0.4 at most, and none rises by more than 0.05.
2. No stored result moves.
3. Full pack, 2000 to 2010, against the United Nations: the P4 gate's own line, within 0.3 births per woman for 90% of people. It needs the owner's machine and is reported with the gate.

## Results

CI pack, incomes held, 28 December 2026 (`families_get_smaller_on_the_ci_pack`).

| Births per woman | 2000 | 2010 |
|---|---|---|
| Rest of the world | 2.50 | 2.15 |
| United States | 2.03 | 1.94 |
| Ireland | 1.89 | 1.85 |
| France | 1.88 | 1.83 |
| China | 1.63 | 1.62 |
| Italy | 1.25 | 1.25 |

1. **Met.** The rest of the world falls by 0.35, the United States by 0.09, and no country rises by more than 0.01.
2. **Met.** No stored result moves.
3. Not run yet. `p4_report.rs` is ready for the full pack.

The rest of the world opens too low on the CI pack, at 2.5 (#1670).

## Known limits

- Every country falls at one pace. In the surveys 15 of 22 countries in sub-Saharan Africa did not fall between about 1998 and 2004 (Bongaarts 2008), while others fell fast.
- Rates below the floor stay. In many rich countries they have fallen since 2009.
- Child survival, income and cities have no effect of their own (D1 B).
- Women's mean age at birth stays that of 2000 (P165 is not built).

## Spec changes

- 6.2 and pop SPEC, Fertility: the yearly fall. 17.1: P303 and P304.

## Tests

`births.rs`: a country falls by the pace, ends at the floor and keeps the split of its levels, and one below the floor stays; schooling comes on top. `population_ci.rs`: criterion 1. `p4_report.rs`: the gaps follow the rule that the pack was built by, and the report of criterion 3.

## References

- Alkema, L., A. Raftery, P. Gerland, S. Clark, F. Pelletier, T. Buettner and G. Heilig (2011). Probabilistic projections of the total fertility rate for all countries. Demography 48(3).
- Bongaarts, J. (2008). Fertility transitions in developing countries: progress or stagnation? Population Council working paper. Tables 1 and 2.
- Bongaarts, J. (2013). How exceptional is the pattern of fertility decline in sub-Saharan Africa? United Nations Population Division, Expert Paper 2013/4.
- de Silva, T. and S. Tenreyro (2017). Population control policies and fertility convergence. Journal of Economic Perspectives 31(4). Read in an author's copy.
- Myrskyla, M., J. Goldstein and Y. Cheng (2012). New cohort fertility forecasts for the developed world. MPIDR Working Paper 2012-014.
- Schoumaker, B. and D. Sanchez-Paez (2026). The contribution of educational changes to fertility declines in low- and middle-income countries. Studies in Family Planning 57(2).
- United Nations (2020). World fertility and family planning 2020: ten key messages.
