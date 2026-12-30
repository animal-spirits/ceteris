# RFC 0695. Fuel saved as countries grow, and how close 2010's emissions have to come

Status: accepted
Date: 2026-12-30
Design sections: 7.7, 13.1, 17, 21.1; ADRs 1223 to 1225
Release: 1.0, P8 (#221)
Research: the papers named below

## Summary

P8's gate holds the emissions of 2000 to 2010 against the record, within a tolerance that nobody had set. In the model, fuel use rises one for one with what a country makes, and in the record it does not. This RFC adds the part that is missing: as a country's workers make more, its firms and households burn less fuel for the same work. It also sets the tolerance, before any run is held against the record.

## What is missing

On the CI pack from 2000 to 2010, with every section of growth and people as they were in 2000, fuel follows output:

| | Output | Oil and gas burnt | Coal burnt |
|---|---|---|---|
| United States | +22% | +21% | +24% |
| Germany | +22% | +24% | +24% |
| Japan | +26% | +34% | +25% |
| China | +44% | +45% | +43% |

## Decisions

### D1. How does fuel use follow growth?

Between 1971 and 2010 a country whose income per person was 1% higher used 0.7% more energy per person, and one that grew by 1% came to use 0.7% more. The link was the same in all four decades, in 99 countries, so energy use for what is made falls by 0.3% per 1% of income (Csereklyei, Rubio-Varas and Stern 2016). Over ten-year periods in 131 countries the long-run figure is 0.71, and over 39 years 0.68 (Burke and Csereklyei 2016). Few countries did better than that, the United States and the United Kingdom among them.

Options:

- A. For each log unit that a country's workers come to make more, its firms and households burn 0.3 log units less fuel for the same work (P335). It counts from the growth of what workers can make, not from output, so a slump saves nothing.
- B. A fixed saving a year in all countries. It gives poor countries that stand still a saving that the record doesn't show.
- C. Saving that answers the price of fuel (Hassler, Krusell and Olovsson 2021). The better model: it would say why the 1970s and the 2000s saved more. It needs a price of oil that moves as the real one did, which waits for Branch B's OPEC and capacity. Energy's part of costs then has to stay level over the long run. A is what that comes to when prices are steady.
- D. Nothing.

Recommendation: A, and C once oil has its market.

It covers oil, gas and coal that is burnt. Crude in a refinery, ore and building stone are not fuel, by the rule of the emissions count. Electricity is left as it is, since its use has kept up with income, and the fuel that makes it is saved like other fuel. What is saved lowers costs. At a 6% part of fuel in costs that adds 0.03 points a year to growth.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30.
Row: ADR 1259

### D2. How close do the emissions of 2010 have to come?

The model starts in 2000 and knows nothing of what came after, so it is held to what a forecaster of 2000 could have done.

- The world's total. Editions of the World Energy Outlook from 1994 to 2018 differ by up to 9% on the world's energy use in 2010 (Sustainability 13, 7432). That of 2000 had CO2 from fuels rise by 31% from 1997 to 2010, to 29.6 Gt.
- Each country. Two forecasts need no model: nothing changes, and the trend of the 1990s goes on. A model that does worse than either has no use as a forecast.

Options:

- A. The world's CO2 from burnt fuel in 2010, from what each country burnt in 2000, within 10% of PRIMAP-hist's. And a smaller miss by country than both simple forecasts, a miss being the root mean square of the difference in logs, weighed by what a country burnt in 2000. The table of all countries over 150 Mt is printed.
- B. A limit for each large country. China's emissions rose far faster than anyone foresaw in 2000, so the limit would be one that no forecast of that year met.
- C. The world's total alone. Two wrongs can make it right: here China grows too little and the United States too much.

Recommendation: A.

P335 is the value for play. It rests on years up to 2010, so the gate's run takes one estimated on 1970 to 2000 in its place, and leaves the two sections of RFC 0694 out (RFC 0696, D3).

The run has the world's growth, catching up, sectors that grow apart, people who are born, age and die, fuel saved, and the two sections of RFC 0694, on the full pack. Migration joins it when the pack has its table.

Decision: A, recommended, taken under the same rule, 2026-12-30.
Row: ADR 1260

## Tests, fixed before the results

1. Off, a run has the bits it had. A run read back from a snapshot goes on as if it had not stopped, into a world that saves and into one that doesn't. A change of what households want leaves what is saved in place.
2. On the fixture over 25 years of the world's growth, firms burn P335 of the growth less than without the section, within 3%, and the world makes the same within 2%. A world that doesn't grow saves nothing.
3. Households burn as much less at the same prices, to the last digits. In the run they buy more of a cheaper fuel, by P06 times what it got cheaper, within 3%.
4. `the_run_to_2150` holds its limits with the section on.
5. `emissions_2000_2010_match_within_tolerance` on the full pack, with the limits of D2.

Test 3 first asked for the same 3% from households in the run as from firms. They bought back half of what they saved: with less burnt, fuel got 8 to 11% cheaper, and at P06 = 0.6 that is 5 to 7 of the 14 points. A first version also gave part of the fuel's weight back to fuel when the weights were made to sum to 1 again. That was wrong and is mended.

## Results

1 to 3. Met (`world/tests/rfc0695.rs`; no stored result moves).

4. Met. From 2100 to 2150, points a year beside the target:

| | Per worker, % a year | With work, % | United States | Germany | United Kingdom | Japan | China | Rest of the world |
|---|---|---|---|---|---|---|---|---|
| Member 0 | 1.70 | 98.8 | +0.02 | +0.16 | +0.12 | +0.13 | +0.02 | +0.08 |
| Member 1 | 1.80 | 95.4 | +0.01 | +0.12 | +0.25 | -0.20 | -0.05 | +0.16 |

5. Not run yet. It needs a full pack with `econ_emissions`, which #1529 brings, and PRIMAP-hist's file, which can't be fetched from the cloud. The test ran end to end on the CI pack with a made-up table and record, which says nothing of the model.

On the CI pack to 2010, people as in 2000, with the section on:

| | Output | Oil and gas burnt | Coal burnt |
|---|---|---|---|
| United States | +22% | +17% | +19% |
| Germany | +23% | +19% | +17% |
| Japan | +26% | +27% | +16% |
| China | +44% | +32% | +30% |

With people who are born, age and die, China's output rises by 59% and its oil and gas by 45%, and those of the rest of the world by 44% and 43%.

## What it does not do

- The price of oil tripled in the 2000s and rich countries burnt less. Here it stays near where it was, so rich countries will burn too much in 2010.
- Catching up takes China to 1.6 times its output of 2000, by the rule that the record of 1960 to 2000 picked (RFC 0691). It really did better than that rule has any country do.

## Spec changes

- `spec/07` 7.7, `spec/17` P335, `spec/21` P8's acceptance, `specs/econ/SPEC.md`, `specs/SWITCHES.md`, `specs/p8/PLAN.md`.

## Sources

- Burke, P. and Csereklyei, Z. (2016). [Understanding the energy-GDP elasticity: A sectoral approach](https://crawford.anu.edu.au/sites/default/files/2025-03/45_2016_burke_csereklyei_word.pdf). CAMA Working Paper 45/2016, Tables 1 and 5 and Appendix A5.
- Csereklyei, Z., Rubio-Varas, M. and Stern, D. (2016). [Energy and Economic Growth: The Stylized Facts](https://www.iaee.org/ej/ejexec/ExecSumEJ372_Stern.pdf). The Energy Journal 37(2); its executive summary.
- [Historical Variation of IEA Energy and CO2 Emission Projections: Implications for Future Energy Modeling](https://www.mdpi.com/2071-1050/13/13/7432) (2021). Sustainability 13, 7432; section 3.2.1.
- Hassler, J., Krusell, P. and Olovsson, C. (2021). [Directed Technical Change as a Response to Natural Resource Scarcity](https://www.journals.uchicago.edu/doi/abs/10.1086/715849). Journal of Political Economy; named for option C, not read in full.
- International Energy Agency (2000). [World Energy Outlook 2000](https://iea.blob.core.windows.net/assets/ecbb1607-2c53-4b72-b2c2-bdd2d2fedf48/WorldEnergyOutlook2000.pdf), Table 2.4.
