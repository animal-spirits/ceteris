# RFC 0691. Poorer countries catch up

Status: accepted
Date: 2026-12-30
Design sections: 7.5, 16, 17; econ SPEC (Initial drift, Growth), ADRs 0103, 0108, 1227 to 1230
Release: 1.0, P8 (#220)
Research: [Do poorer countries catch up in productivity?](../docs/research/catch-up-backtest-2026-12-29.md)

## Summary

A country's productivity moves by the drift of ADR 0103, its trend of 1995 to 2000, which halves every seven years. After 2020 no country gains on another. The drift also misleads: over 119 economies it predicts the decade from 2000 worse than no change does, and on the CI pack it takes Bulgaria's output down by a third in ten years, where the record grew. The backtest of the study, whose rules and criterion were written before it ran, takes a rule instead: a country gains on the United States by how far it is behind and by how well its people are schooled. This RFC builds that rule as `section.catch_up`, off by default. ADR 0108 stays open; its lanes and its institutions are not decided here.

## Decisions

### D1. Which rule?

Options:

- A. The one the criterion takes: a gain in productivity a year of `P328 ln(1 / R) + P329 ln(h / h_US)`, R the country's total factor productivity over the United States' and h the human capital of its workers. Its root mean square error is the lowest of ten rules at 10 and at 20 years.
- B. Benhabib and Spiegel's logistic rule with their coefficients. Second on the decade from 2000 (0.177 against 0.172), and higher than A at 20 years (0.270 against 0.250).
- C. The gap alone. Fitted on the record it is no catch-up at all.

| Rule | 10 years | 20 years | 2000 to 2010, by no one's choice |
|---|---|---|---|
| no change | not kept | 0.309 | 0.200 |
| the drift | 0.223 | 0.331 | 0.243 |
| Benhabib and Spiegel | 0.193 | 0.270 | 0.177 |
| A | 0.184 | 0.250 | 0.172 |

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30.
Row: ADR 1246

### D2. How fast?

Options:

- A. The fit on changes over 20 years: P328 = 0.0126, P329 = 0.0182. A gap halves in 55 years. Castello-Climent and Domenech (2022) find 0.0136 on GDP per person in the 2000s.
- B. The fit on changes over 10 years, on more of the noise in where a country starts.

Recommendation: A, since runs last decades.

Decision: A, recommended, taken under the same rule, 2026-12-30.
Row: ADR 1246

### D3. What becomes of the drift?

Options:

- A. Catching up takes its place.
- B. The drift less the rule's first rate, fading as it does (ADR 0108). Every rule of the backtest predicts worse with it than without, economy by economy, at both horizons and after 2000.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-30.
Row: ADR 1247

### D4. What moves?

The gain is in total factor productivity. With capital that keeps pace, what a worker makes rises by the gain over the part of labour (Solow 1956).

Options:

- A. As the world's growth (ADRs 1228 to 1230), country by country: with capital on, an enterprise's productivity takes the labour share of what a worker gains and its orders for capital grow with the rest; without capital, productivity takes all of it. The country's mint supplies the money, and capital opens with what the first year's growth needs. A country that falls behind has all of it in reverse.
- B. Productivity alone. Orders then follow output late, and capital with them.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-30.
Row: ADR 1247

### D5. Does schooling stay as in 2000?

Options:

- A. It moves with the people of the run. The human capital of 2000 changes as the pay of the people's levels of education does at the returns that PWT uses (Caselli 2005). With `section.population` on, a country that schools its young catches up faster.
- B. It stays. A country then stops at a level set by the schools of 2000, for a century.

Recommendation: A. The rule was fitted at several origins, each with the schooling of its time.

Decision: A, recommended, taken under the same rule, 2026-12-30.
Row: ADR 1248

### D6. Where do countries start?

Both figures are in PWT 11 (`ctfp` and `hc`, CC BY 4.0), which every pack build reads. It has no productivity for most of the poorest economies.

Options:

- A. Those take the productivity that goes with their GDP per person across the economies that have both, by least squares. Human capital that PWT lacks comes from the donor of P2's rule.
- B. Their region's mean.

Recommendation: A, tested on the owner's machine: each economy that has a productivity is left out in turn, and its income has to come at least a quarter nearer than the mean of the others.

Decision: A, recommended, taken under the same rule, 2026-12-30.
Row: ADR 1249

## Tests, fixed before the results

1. Off, a run has the bits it had. The first month of a world that catches up is the opening's. The switch without its table is refused by name.
2. On the fixture over 25 years, without capital, each country makes what it would have made times what it caught up, within 3%; with capital the three countries of the mainland do within 5%. The island is left out as in RFC 0681.
3. Capital opens the same in whichever order the sections go on, and a snapshot goes on as if the run had not stopped.
4. On the CI pack with the world's growth, the sections of the rate-rise test and banks, over 50 years and two seeds, beside runs in which no country gains on another: every run finishes; each country with more than 1% of the world's output makes per worker what it caught up, within 5 points and a tenth of it; and its prices rise by within 0.3 points a year of those of the other run over the last 20 years. The CI pack has no `econ_catch_up` yet, so the test holds PWT's figures as the study prints them, and round numbers for the countries it leaves out.
5. On the owner's machine, D6's test on PWT, and the growth of 2000 to 2010 on the full pack once it has the table (P8's gate).

## Results

1 to 3. Met (`catching_up_starts_from_the_opening`, `each_country_makes_what_it_caught_up`, `capital_keeps_pace_with_a_country_that_catches_up`, `capital_opens_the_same_in_any_order`, `a_world_that_catches_up_survives_a_snapshot`; no stored result moves). The fixture is off by at most 0.7% without capital and 1.7% with it.

4. Met for output, and for prices in every case but one. Both runs finish. After 50 years, the ensemble's members 0 and 1:

| Country, part of the world's output | Caught up, log | Output per worker beyond that | Prices, points a year beyond the other run |
|---|---|---|---|
| China, 6% | +0.373 | +0.040, +0.042 | -1.07, -0.10 |
| Japan, 9% | +0.146 | +0.014, +0.013 | -0.13, -0.15 |
| Germany, 6% | -0.014 | +0.001 | +0.12 |
| Britain, 3% | -0.133 | -0.011 | +0.14 |
| Italy, 3% | -0.345 | -0.038 | +0.21 |
| France, 3% | -0.362 | -0.028 | +0.22 |
| Spain, 2% | -0.367 | -0.027, -0.029 | +0.21, +0.21 |

   One number is member 0's. In member 0 the yuan's peg to the dollar gives way in year 32: the yuan then rises by 18% in 13 years, prices in China fall by as much, and both settle. Without catching up the same peg gives way in year 49. Reserves do not grow with the world, which is #1981. `half_a_century_of_catching_up` leaves out the prices of a country whose peg gave way.

5. Not run yet.

A world whose households spend all they have (`section.consumption` off) takes no growth, neither that of RFC 0681 nor this one: from year 15 its swings grow, and by year 30 half of China is out of work (#1346). Runs that grow need the section on.

## What it does not do

- China gained 33% on the United States from 2000 to 2010, and the rule gives it 6%. No rule on these two figures foresees a boom.
- Every sector gains alike. ADR 0031 has factories catch up faster, after Rodrik (2013). His record holds large formal firms. With small and informal ones counted, the factories of 64 countries did not from 1990 to 2018: given what a country converges to, 4.6% of the gap a year against 4.1% for the whole economy, standard errors 1.4 and 1.1 (Herrendorf, Rogerson and Valentinyi 2022). #536 settles it.
- Institutions stay out. In the study's sources what democracy adds is small and gone by 2005 to 2015.
- PWT counts what oil brings as productivity, so a country of oil wells is ahead of the United States and falls back.

## Spec changes

- `spec/07` 7.5: what is built. `spec/16`: the table. `spec/17`: P328 and P329.
- `specs/econ/SPEC.md`: the catch-up beside the world's growth. `specs/SWITCHES.md`, `specs/p8/PLAN.md` (Tasks A1 and A2).

## Sources

- Benhabib and Spiegel (2005) and Castello-Climent and Domenech (2022), as read in the study.
- Caselli, F. (2005). Accounting for Cross-Country Income Differences. Handbook of Economic Growth 1A, chapter 9; its returns as PWT uses them for `hc`.
- Feenstra, R., Inklaar, R. and Timmer, M. (2015). The Next Generation of the Penn World Table. American Economic Review 105; version 11.
- Herrendorf, B., Rogerson, R. and Valentinyi, A. (2022). New Evidence on Sectoral Labor Productivity: Implications for Industrialization and Development. Table 8 of the version of February 2023.
- Rodrik, D. (2013). Unconditional Convergence in Manufacturing. Quarterly Journal of Economics 128; as cited in ADR 0031.
- Solow, R. (1956). A Contribution to the Theory of Economic Growth. Quarterly Journal of Economics 70.
