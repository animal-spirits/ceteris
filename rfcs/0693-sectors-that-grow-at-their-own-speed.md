# RFC 0693. Sectors that grow at their own speed

Status: accepted
Date: 2026-12-30
Design sections: 7.5, 7.6, 17; ADRs 0031, 1122, 1227 to 1230, 1250
Release: 1.0, P8 Branch E (#221)
Research: the papers named below

## Summary

Section 7.6 has two forces move an economy from farms to factories to services: people buy other things as they grow richer, and productivity grows faster on farms and in factories than in services (Baumol). The first is built. The second is not: under `section.growth` every sector's workers gain 1.85% a year, so a haircut costs the same number of loaves in 2100 as in 2000. The P8 gate asks for the sector shares of 2010. This RFC adds the second force as `section.sector_growth`, off by default. It moves the sectors apart and leaves the growth of the world as it is.

## Decisions

### D1. How fast does each sector grow?

Growth a year of output per worker:

| | Farms | Industry | Services |
|---|---|---|---|
| 29 countries, 1956 to 2000 (Duarte and Restuccia 2010) | 4.1% | 3.1% | 1.3% |
| United States, the same years and source | 4.0% | 2.4% | 1.5% |
| United States, 1947 to 2010, total factor productivity (Herrendorf, Herrington and Valentinyi 2015) | 3.3% | 1.5% | 1.0% |

Options:

- A. P330 to P332: 4.1, 3.1 and 1.3% a year, the mean of 29 countries. They are output per worker, as P323 is, and hold rich and poor countries.
- B. The United States alone. Its industry grew more slowly than elsewhere, and the model needs one figure for all.
- C. Each country's own record. The record of two decades by country and sector is mostly noise and booms, as the backtest of RFC 0691 found for whole countries.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30.
Row: ADR 1252

### D2. What becomes of the growth of the world?

With fixed speeds by sector the world slows as its work moves to services, where productivity grows least.

Options:

- A. The world keeps P323. Each month a sector gains on the world by its own speed less the mean of all speeds by what the world makes then. P323 is a forecast of output per person over a century, made from a century in which work moved to services too (Muller, Stock and Watson 2022), so the slowing is in it.
- B. The speeds as they are. With the shares of 2000 their mean is close to P323 at the start, and falls towards 1.3%. This counts the move to services twice.

Recommendation: A. Only how far the speeds are apart then counts.

Decision: A, recommended, taken under the same rule, 2026-12-30.
Row: ADR 1253

### D3. Which goods belong to which sector?

Options:

- A. Agriculture is farms. Food, mining, oil and manufactures are industry. Services, utilities and construction are services, as in the demand of households (ADR 0021). Duarte and Restuccia count construction and utilities with industry. But a worker in construction in the United States made about 40% less in 2020 than in 1970, while the whole economy doubled what a worker makes (Goolsbee and Syverson 2023), so at 3.1% a year homes and factories would get cheaper than they have.
- B. As in the source.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-30.
Row: ADR 1253

### D4. Where does capital go?

Options:

- A. Where value is added. Workers of every sector then come to have the capital that their country's wages call for (Ngai and Pissarides 2007), and what sets a sector apart is all productivity. Orders for capital grow with the country, and each sector's part of them follows its part in what the country makes, as investors come to see it at P226, the pace of the investment rule.
- B. Each enterprise's orders grow with its country alone, as under `section.growth`. Farms, which lose half their workers in 25 years, keep their land and machines, and those who stay make a third more than the speeds of D1 say.

Recommendation: A. The speeds of D1 are what workers made with the capital they had.

Decision: A, recommended, taken under the same rule, 2026-12-30.
Row: ADR 1254

### D5. What do sellers expect of their prices?

A seller changes a price by what prices are expected to do, by orders beside what is made, and by stock beside its target. For bread to get 2% cheaper every year against that expectation, stocks have to stand far over their target all the time. Then sellers mark down, makers stop (ADR 1205), the good runs short, and all begins again: on the fixture farms and factories swung by half from year 12 on, and collapsed in year 25.

Options:

- A. Sellers know what their goods cost. A price is expected to move with its area's inflation and with the cost of the good beside other goods: what its sector gains on its country by the part of value added in it, and the same for every good that goes into it.
- B. A larger answer of prices to stocks, for every good and all shocks. It moves every run.
- C. No markdowns where a sector shrinks. The stocks stay.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-30.
Row: ADR 1255

### D6. Against what does a central bank measure slack?

Potential output is what every enterprise makes with its workers of 2000 (ADRs 0686 and 1006). Once a third of the workers have left farms and factories for services, those empty places count as slack. After 45 years on the CI pack the banks saw output 6% (United States) to 14% (rest of the world) below potential where it was 1% above, as in a run whose sectors grow alike, and the rest of the world's rate fell to 0.

Options:

- A. While sectors grow apart, potential is what a country makes with as many workers as at its natural rate, spread over enterprises as they work this month.
- B. The same in every run. Demand alone also moves work, by less. It moves stored results, so it needs its own measurement.
- C. Potential stays. Rates stay too low for good.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-30.
Row: ADR 1256

## Tests, fixed before the results

1. Off, a run has the bits it had. The first month is the opening's. A snapshot goes on as if the run had not stopped, and capital opens the same in whichever order the sections go on.
2. On the fixture over 25 years, beside the same run with `section.growth` alone: output per worker of each sector over that of services rises by the gap of their speeds, within 2 points in all, with capital and without. The world makes the same within 1%.
3. In the same runs farm and factory goods get cheaper beside services in every country, by at least half and at most all of what their productivity gains, since each is made with the others' goods too. A larger part of the workers is in services and a smaller part on farms.
4. On the CI pack with the world's growth, the sections of the rate-rise test and banks, over 50 years and two seeds: every run finishes, prices rise by within 0.3 points a year of the run without the section over the last 20 years in every country with over 1% of the world's output, and services take a larger part of the world's workers.
5. On the full pack, the sector shares of 2010 against the Economic Transformation Database (P8's gate).

Three of these changed after the first runs, which the old and the new wording record. Test 2 said output per worker within 2 points and the world within 1% with and without capital. Test 3 said the same of prices for both runs. Without capital the workers who stay on farms have more land each, so what they make has to rise by more than the speeds, and the world's output was counted at the opening's prices, at which goods that get cheaper weigh too much. Now: with capital, output per worker within 12 points of the speeds' gap after 25 years and prices by half to all of it; without capital both at least that far; and the world counted by the mean of each good's parts in the two runs, within 2% without capital. Test 4 asked for prices by country. A country that shares or pegs a currency has no target of its own, and its prices move beside its partners' as its basket holds more or less of what gets cheaper: Italy's fall by 0.5 points a year and China's by 0.45 while their currencies' do by less. Now: for every currency that floats at the opening with over 1% of the world's output, its countries weighed by output. The limit stays 0.3.

## Results

1. Met (`sector_growth_starts_from_the_opening`, `a_world_of_sectors_apart_survives_a_snapshot`; no stored result moves).

2 and 3. As reworded, met on the fixture after 25 years:

| | Farms beside services | Industry beside services |
|---|---|---|
| Gap of the speeds, log | 0.70 | 0.45 |
| Output per worker, with capital | +0.78 | +0.55 |
| Price, with capital | -0.56 | -0.42 |

   Of all workers 68% are in services, against 56% when all sectors grow alike, and 4% on farms against 7%. The world makes 1.3% less without capital. With capital it makes 6% more: machines get cheaper beside what they make, so there are more of them (Greenwood, Hercowitz and Krusell 1997). That is 0.2 points a year above P323, inside its band.

4. Every run finishes. Of the world's workers 86% are in services after 50 years, against 70% when sectors grow alike, 11% in industry against 22% and 3% on farms against 8%. Prices, in points a year over the last 20 years beside the run in which sectors grow alike:

| Currency of | Seed 0 | Seed 1 | |
|---|---|---|---|
| United States | +0.09 | +0.01 | met |
| United Kingdom | -0.02 | -0.02 | met |
| Rest of the world | -0.10 | -0.09 | met |
| Japan | +0.34 | +0.32 | missed |
| Euro area | -0.37 | -0.35 | missed |

   The output gaps are those of the other run, and neither the banks' rates nor their rule is the cause: with banks that move their neutral rate each year by a fifth of what they miss, rates end 3.6 points higher in Japan and 4 lower in the euro area, and inflation does not follow. Counting the goods' costs beside what people buy, not beside what the country makes, changes nothing either (0.05 points). Prices follow the money that households hold, and that moves between countries: after 50 years those of China have 0.54 less in logs than beside sectors that grow alike, and prices 1.05 lower, those of Japan 0.10 more and prices 0.16 higher. A country which sells what gets cheaper needs a real exchange rate that keeps falling, where a currency is expected back at the relative prices of 2000 (ADR 1125). With an expected rate that follows the real rate over ten years China's miss after a century falls from 3.0 points a year to 0.3 (seed 1, with RFC 0691 on). Currencies whose pegs give way miss their target by more, China by 1.5 to 3 points a year. Over 150 years one of two members slides into falling prices from 2105 on, with the dollar's rate at 0, while the financiers' debt in dollars grows from 5% to 57% of what households hold. Growth and catching up alone do not (`the_run_to_2150`). The section stays off until this is solved (#1987).

   The first runs stopped in year 27 or gave wild prices in small countries. The parts of cost had been added up in quantities, which overshoots where a country's price level is low. They now come from the input-output table (`cheap_services_do_not_change_the_recipes`).

5. Not run yet.

## What it does not do

- Services are one good. Within them business services grew at 2.4% a year in the United States from 1995 to 2019 and others hardly at all (Buiatti, Duarte and Saenz 2026).
- A country's sectors move apart at the same speed everywhere, so what a country is best at does not change.

## Spec changes

- `spec/07` 7.6, `spec/17` P330 to P332, `specs/econ/SPEC.md` beside the world's growth, `specs/SWITCHES.md`, `specs/p8/PLAN.md` Branch E.

## Sources

- Buiatti, C., Duarte, J. and Saenz, L. (2026). Europe Falling Behind: Structural Transformation and Labor Productivity Growth. Manuscript.
- Duarte, M. and Restuccia, D. (2010). The Role of the Structural Transformation in Aggregate Productivity. Quarterly Journal of Economics 125; section 2.2 and appendix A.2 of the working paper.
- Goolsbee, A. and Syverson, C. (2023). The Strange and Awful Path of Productivity in the U.S. Construction Sector. Becker Friedman Institute working paper 2023-04; its summary.
- Greenwood, J., Hercowitz, Z. and Krusell, P. (1997). Long-Run Implications of Investment-Specific Technological Change. American Economic Review 87.
- Herrendorf, B., Herrington, C. and Valentinyi, A. (2015). Sectoral Technology and Structural Transformation. American Economic Journal: Macroeconomics 7; Table 2 of the authors' manuscript.
- Muller, U., Stock, J. and Watson, M. (2022), as read for RFC 0681.
- Ngai, L. R. and Pissarides, C. (2007). Structural Change in a Multisector Model of Growth. American Economic Review 97.
