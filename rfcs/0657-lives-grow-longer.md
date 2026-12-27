# RFC 0657. Lives grow longer

Status: accepted
Date: 2026-12-27
Design sections: 6.2, 17.1 (P290 to P293); pop SPEC (Mortality); extends ADR 0033
Release: 1.0, P4 (#1783)
Research: none of its own; the sources are read below

## Summary

In every run people live as long as they did in 2000, whatever happens. The world's life expectancy rose from 67 years in 2000 to 73 in 2019 (World Health Organization 2023). This RFC moves each country's Brass levels once a year: with medicine, which carries the longest-lived country on and spreads to the others, and with income.

## Decisions

### D1. What makes lives longer?

Cutler, Deaton and Lleras-Muney (2006): Preston gave income 15% of the world's gain from the 1930s to the 1960s, and from 1960 to 2000 countries' growth and their gain in life expectancy hardly go together. Georgiadis, Pineda and Rodriguez (2010, Tables 2 and 3), 136 countries from 1970 to 2010: the change of income explains 2% of the change of life expectancy; countries close half of their distance to what their income gives in 32.8 years; in the long run life expectancy rises by 0.051% for 1% more income.

- A. Three parts: the longest-lived country goes on as it has; what income does not explain of the others' distance to it halves every P292 = 32.8 years; and income counts with an elasticity of P291 = 0.051.
- B. The Preston curve alone (ADR 0033, option 2). It leaves lives as they are in a country that does not grow, and the data give income the smaller part.
- C. The projections of the United Nations by country. The run would take its future from outside, and nothing the player does could change it.
- D. Health spending as well. The papers read do not separate it from income, and the pack has no such column. It waits for one.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27.
Row: ADR 1175

### D2. How does the longest-lived country go on?

Oeppen and Vaupel (2002): the record rose by 0.243 years a year for women and 0.222 for men from 1840 to 2000, on a straight line.

- A. Its levels fall by the same amount each year, set in the first month so that life expectancy then rises by P290 = 0.2325 years a year. Death rates then fall at a nearly constant pace, and the gain in years slows as few die young.
- B. The straight line itself. A run of a hundred years would pass 104 years, more than the life tables can hold: their oldest group dies as in 2000 (ADR 0723).

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-27.
Row: ADR 1176

### D3. Whose income, and when?

- A. Income per person at the purchasing power of 2000 (the price level of the pack), over that of the rich countries (from the World Bank's floor of ADR 0700), averaged over about P293 = 5 years. The record already holds the growth of the countries that set it, so only growth beyond theirs counts. The years are my assumption: they keep a slump from costing lives at once, which the yearly data do not show.
- B. Income of the month. Every price shock would move death rates.

Recommendation: A. The change of real household income is the one that the education drivers measure (#1647).

Decision: A, recommended, taken under the same rule, 2026-12-27.
Row: ADR 1177

All levels of a country move together, so the gaps between levels of education stay (ADR 0896). It is part of `section.population`.

## Pass criteria

Fixed before the first run on a pack. The population of the CI pack in 2000, with incomes held, 19 years.

1. The world's life expectancy, by persons, rises by 4 to 8 years from 2000 to 2019; the World Health Organization has 6.
2. No country's life expectancy falls while its income holds.
3. After 100 years no country is above 100 years.
4. No stored result moves.

## Results

CI pack, 32 countries, incomes held, 27 December 2026 (`lives_grow_longer_on_the_ci_pack`).

| Year | World, by persons | Shortest | Longest |
|---|---|---|---|
| 2000 | 66.8 | 62.7 | 81.0 |
| 2019 | 72.5 | 69.4 | 85.3 |
| 2050 | 79.6 | 77.8 | 91.6 |
| 2100 | 87.0 | 85.9 | 99.7 |

1. **Met.** The world gains 5.7 years from 2000 to 2019.
2. **Met.**
3. **Met**, narrowly.
4. **Met.** No stored result moves.

## Known limits

- AIDS, wars and the Russian 1990s are in the tables of 2000. Their countries recover at the pace of all others.
- The oldest group's rate does not fall (ADR 0723), and the rate factors stay those of 2000 (ADR 0917).
- Men and women gain alike.

## Spec changes

- 6.2 and pop SPEC, Mortality: the yearly move. 17.1: P290 to P293.

## Tests

`health.rs`: the record goes on at its pace and slows near the end of life; a country closes half of its distance in a half-life; income counts by its elasticity, and growth that all rich countries share does not; a snapshot keeps it.

## References

- Cutler, D., A. Deaton and A. Lleras-Muney (2006). The determinants of mortality. Journal of Economic Perspectives 20(3). Read in an author's copy.
- Georgiadis, G., J. Pineda and F. Rodriguez (2010). Has the Preston curve broken down? UNDP Human Development Research Paper 2010/32. Tables 1 to 3 read.
- Oeppen, J. and J. Vaupel (2002). Broken limits to life expectancy. Science 296. Read in an author's copy.
- World Health Organization (2023). World health statistics 2023. Key messages.
