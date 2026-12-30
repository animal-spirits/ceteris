# RFC 0699. The jobless take work in other sectors

Status: accepted
Date: 2026-12-30
Design sections: 8.7, 17; ADRs 0523, 1267; Branch C of the pop SPEC
Release: 1.0, P8 (#1997)
Research: the papers named below

## Summary

With every finished section on, China's prices rise by about 2 points a year less than their target for two decades, and in 3 of 16 fresh runs they missed the limit of `every_part_together`. This RFC looks for the cause by leaving parts out and by changing one rule at a time. One rule turns out to be wrong beside the record: people without work stay in the sector that let them go. In the model nearly a fifth of China's farm workers have no job for decades while its services hire everybody they can find. Here the jobless find work in other sectors as often as they do in the record. The rest of the miss has two other causes, which get issues of their own.

## What was tried

Member 1 of the CI pack, points a year beside the target in years 11 to 20:

| Run | China | United States |
|---|---|---|
| Every finished part | -2.08 | -0.93 |
| without `section.sector_growth` | -0.93 | -0.98 |
| without `section.catch_up` | -1.70 | -0.93 |
| without `section.fading_transfers` | -1.42 | -0.02 |
| without any section of growth | -0.73 | -0.79 |
| China with a central bank of its own, not the peg | -1.83 | -0.92 |
| Pay that is expected to rise with what a worker makes | -2.04 | -0.83 |
| The jobless take work in other sectors (this RFC) | -1.83 | -0.73 |
| The same, and the neutral rate learnt by the filter of ADR 0877 | -1.78 | -0.65 |
| The same, and what sellers expect of a good's price counted against the country's basket | -1.71 | -0.71 |

What this says:

- China's goods do not get cheaper beside others'. By sector its prices move as those of the United States do: from year 3 to 27 farm goods fall by 0.66 in logs in China and 0.55 in the United States, and industry's by 0.29 and 0.34. The first guess, that a fast grower has to sell more of the same goods for less, is wrong here.
- Its bank holds the dollar for the whole run, so China takes over what the dollar's prices miss, 0.9 points. With its own bank nothing is gained: the rate stands at zero from year 10 to 20, and the currency keeps to the parity of prices.
- The rest is what people buy. Farm goods and industry's get cheaper everywhere, and they are a larger part of what China buys. At a fixed rate the prices of the two countries' baskets then drift apart.
- Pay that rises with productivity, a bank that learns and sellers who know their basket are each closer to the theory, and each changes the miss by about a tenth of a point at most. None is taken.

## Decisions

### D1. Where do the jobless look?

A worker who changes sector pays P187's cost, six times the dispersion, which was estimated on people who mostly have a job. Someone without one has less to lose. In the record they change often:

| Of those who find work after a spell without | Change | Source |
|---|---|---|
| United States, major occupation, corrected for errors | 44% | Carrillo-Tudela and Visschers 2023 |
| United States, displaced workers, nine industries, 1996 to 2019 | 44.3% | Jackson 2021 |
| United Kingdom, 15 industries, 1993 to 2012 | 56% | Carrillo-Tudela and others 2014 |

Of the jobless 16.4% find work in a month in the median of 14 countries: 4.3% in Italy, 56.5% in the United States (Elsby, Hobijn and Sahin 2013).

Options:

- A. Each month P340 = 0.164 x 0.44 = 7.2% of a sector's jobless find work in another sector of their province, in proportion to the jobs there. With as many jobless in every sector as many leave each as come, so the opening stays as it is. The moves on expected wages (ADRs 0523 and 1267) stay.
- B. A lower cost of leaving for the jobless in the choice of ADR 1267. It needs a cost that nobody has estimated.
- C. As before.

Recommendation: A. Both numbers are measured, and none is fitted here.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30.
Row: ADR 1270

### Left for issues of their own

- The dollar (#2001). As the deficit of the United States fades (RFC 0694) its currency should fall. The transfers never pass the currency market, and rates are expected back at parity, so prices have to do the work: 0.9 points a year for 15 years. A deficit of 5% of output that closes takes a real fall of the dollar by 33% (Obstfeld and Rogoff 2005), and in the run it falls by about 2%.
- Pegs that last for ever (#2002). The kernel for how regimes change (ADR 0242) is written and not used in a run. Of the pegs of 1973 to 2004 half lasted two years at most, and the mean was 4.7 (Klein and Shambaugh 2008).


## Results

In member 1 the part of China's farm workers without a job falls from 18% to 11%, and its prices miss their target by 0.25 points a year less in years 11 to 20 (the table above). That is not enough alone. What `every_part_together` does with this rule and those of RFCs 0700 to 0702 is in RFC 0701.

## Spec changes

- `spec/08` 8.7, `spec/17` P340, `specs/pop/SPEC.md` Branch C, ADR 1270.

## Sources

- Carrillo-Tudela, Hobijn, She and Visschers (2014), The extent and cyclicality of career changes: evidence for the U.K., IZA discussion paper 8602.
- Carrillo-Tudela and Visschers (2023), Unemployment and endogenous reallocation over the business cycle, Econometrica 91(3).
- Elsby, Hobijn and Sahin (2013), Unemployment dynamics in the OECD, Review of Economics and Statistics 95(2).
- Jackson (2021), Sectoral shocks and reallocation after displacement, Federal Reserve Bank of Boston.
- Klein and Shambaugh (2008), The dynamics of exchange rate regimes: fixes, floats, and flips, Journal of International Economics 75(1).
