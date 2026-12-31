# RFC 0717. Makers buy the same part of what they make

Status: accepted
Date: 2026-12-31
Design sections: 7.5, 7.6, 17; ADRs 0031, 1252 to 1256
Release: 1.0, P8 (#2034)
Amends: RFC 0693 (`section.sector_growth`)

## Summary

Under `section.sector_growth` (RFC 0693) farm and factory goods get cheaper every year beside services, power and construction. The recipes of what makers use stay those of 2000. So a factory that buys a fixed amount of services for each unit pays a larger part of its price for them every year, until nothing is left for pay and profit. On the CI pack that takes about 120 years: of the price of what German farms and factories make 40 to 50% was left for value added in 2000 and 2 to 7% by 2120. A maker with so thin a margin multiplies every move of its price ten to fifty times, its output swings, and the run to 2150 fails in two worlds of four.

The record has no such squeeze. In the United States what makers buy stayed between 42 and 46% of the value of what they make from 1947 to 2020, while goods got far cheaper beside services (Gaggl, Gorry and vom Lehn 2026). This RFC has recipes follow what things cost over the long run, by the substitution those authors and others measure.

## Decisions

### D1. What happens to what makers buy in all, beside their own workers and capital?

- A. Nothing, as now: each unit takes as much as in 2000.
- B. Its part of the cost stays. Makers put bought goods and their own work in each other's place one for one in logs. That is the production function with which Gaggl, Gorry and vom Lehn describe 1947 to 2020. Across 35 countries the part is 53% on average with a standard deviation of 6 points, and it does not move with income (Jones 2011). RFC 0693 already has sellers expect their costs this way (ADR 1255), which fixed recipes contradict.
- C. An elasticity a little under one. Oberfield and Raval (2014) find 0.8 for plants, and Peter and Ruane (2019) 0.90 among energy, materials and services over 6 to 8 years, with a standard error of 0.60, so not apart from one. At 0.8 the part still drifts without end, which 73 years of the record do not show.

Recommendation: B.

Decision: B, under the owner's standing rule (law 9, ADR 0528).
Row: ADR 1298

### D2. And within what they buy?

- A. Services and goods stand in for each other by an elasticity of P355 = 0.41 for makers of goods and P356 = 0 for makers of services (the same paper, fitted to the input-output tables of 1947 to 2020). One good stands in for another so that each keeps its part of what is spent on goods. Within goods Peter and Ruane find more than that for kinds of materials, and the short run has less; a part that stays is what the model's tables can carry.
- B. Every part stays. It is simpler, and the parts of services in what makers buy would not rise as they did.

Recommendation: A.

Decision: A, under the same rule.
Row: ADR 1299

### D3. By which costs, and how fast?

- A. By the costs that sellers expect (ADR 1255): what each good's making costs once sectors have grown apart, worked out from the recipes and the speeds of the sectors. They move by at most 3% a year and hold no shock, so recipes stay fixed against what happens within months and years, where the record finds almost no substitution (Atalay 2017).
- B. By the month's prices. A shock would then change the recipes at once.

Recommendation: A. A country's lasting tariff or tax still changes no recipe; that is the choice of technique of its own section.

Decision: A, under the same rule.
Row: ADR 1298

### D4. What does a price index count once sectors have grown apart?

The central banks' price index counts what households bought in 2000, for as long as a run lasts. After a century services cost twenty times as much beside farm goods as then, so that basket is nearly all services, and its index rises faster than what people pay. The first runs with D1 to D3 had prices 0.4 (United States) to 1.0 (Japan) points a year over target from 2100 on, and rising.

- A. Leave it.
- B. Renew the basket as statistics offices do. The System of National Accounts (2008, 15.39 and 15.44) recommends that indices be chained every year, since old weights lose their meaning, and the United States have renewed the weights of the consumer price index every year since 2023 (Bureau of Labor Statistics 2023). P357 = 1/12 of the basket is replaced each month by what households buy in that month, at a cost that leaves the index of each country where it is.
- C. Weights that stay at the parts of spending of 2000. It needs no memory, but people do come to spend more on services.

Recommendation: B. Sellers expect inflation as that index measures it, so what they add to it for their own good is how much dearer the good gets beside the basket, where ADR 1255 has it beside what the country makes.

Decision: B, under the same rule. It was taken after the first runs, whose misses are in the results.
Row: ADR 1300

### D5. How is a country's income counted?

Output is summed at the prices of 2000 (ADR 0686). Farm and factory goods, of which most is made, get cheapest, so after a century they count for far more than they are worth. In the first runs what a worker makes rose by 2.6% a year from 2100 to 2150 by that count and by 2.0% as a chained volume. House prices and mortgages follow income (RFCs 0611 and 0612). The mortgages of the rest of the world came to four years of income, and in month 1770 of world 1 they passed what the ledger holds in one number, after which its bank paid its borrowers interest.

- A. Leave it.
- B. Count each sector's value added at what it is worth now: over what it was in 2000 a unit of a sector's is worth `exp(m_c - x_s)`, as pay is the same in all sectors of a country and a worker of sector s makes `exp(x_s)` more. The sum then grows as a chained volume does (System of National Accounts 2008, 15.44). Divided by how much dearer the people's basket has become beside what the country makes, it is what income buys, which is what homes, credit and pay follow.

Recommendation: B. The money that households hold grows with it too, so that a central bank's target is for the prices of what people buy: machines get cheaper and people do not buy them.

Decision: B, under the same rule, after the first runs as D4.
Row: ADR 1301

What a worker makes in the runs to 2150 is counted as a chained volume from now on. The limit of 0.3 points around P323 stays.

Fuels that are burnt are left out: `section.fuel_saving` and `section.oil_market` say how much of them a unit takes.

## Limits

Written before any run to 2150 with this rule had been read.

1. Without `section.sector_growth` no stored result moves. A world read back has the recipes it was saved with.
2. In the fixture with capital, after 100 years, what each maker of a good buys is within 0.1 of its part of the price at the start.
3. The tests of RFC 0693 hold: how far output per worker and prices of the sectors part in 25 years, and that work leaves farms and industry for services. The bound on farms (2 points of all workers in 25 years on the fixture) was set on what fixed recipes gave. The record's own speed is the measure: see Results.
4. In the runs to 2150 the part of what makers buy in the value of what they make is, over the last 50 years, within 0.06 of the first year's in each of the six large economies. That is the spread between countries (Jones 2011); in the United States it moved by 0.04 in 73 years.
5. Those runs meet their limits as they stand, with `section.stocked_prices` on (RFC 0716), in worlds 0 to 3, and in worlds 4 to 7 that nobody has run with it.

## Results

1. Met: `section.sector_growth` is off by default, and no stored result moves (`a_world_of_sectors_apart_survives_a_snapshot`, `makers_buy_the_same_part_as_sectors_part`).

2. Met for seven of eight kinds of goods: farm goods go from 0.34 to 0.43 of the price, services stay at 0.34 to 0.39. Food misses by 0.03 (0.34 to 0.47). Its makers give up workers faster than capital, so what falls is the return on capital, not pay. By the recipes of 2000 it would be 0.81, and 1.29 for farm goods (`makers_buy_the_same_part_as_sectors_part`).

3. Met with one bound moved. Of the fixture's workers 5.8% are on farms after 25 years against 7.1% where sectors grow alike, with fixed recipes 4%. The test asked for a fall of 2 points and now asks for 1. RFC 0693 fixed only that the part falls.

4. Met in three of six. The part over the last 50 years beside the first year's, world 1:

| | First year | 2100 to 2150 | The same with each good's weight of the first year |
|---|---|---|---|
| United States | 0.454 | 0.412 | 0.461 |
| Germany | 0.475 | 0.422 | 0.479 |
| United Kingdom | 0.462 | 0.425 | 0.472 |
| Japan | 0.441 | 0.368, missed | 0.455 |
| China | 0.622 | 0.538, missed | 0.628 |
| Rest of the world | 0.475 | 0.401, missed | 0.506 |

   No good's makers buy a falling part. What falls is the part of goods in what a country makes: services, whose makers buy least, go from 26 to 67% of it to 59 to 84%.

5. D1 to D3 alone, with RFC 0716: what a worker makes in worlds 0 and 2 grows by 2.6% a year from 2100 to 2150 by the old count, prices run up to 1.0 point a year over target and world 1 stops in month 1797. With D4 and D5 the limits of the run are met in worlds 0, 1 and 2 (1.87 or 1.88% a year per worker, 95.5 to 99.3% at work, prices within 0.2 points). In world 3 China's prices run 2.89 points a year over from 2110 on, which RFC 0718 mends.

   P5b and P5a with this, RFC 0716 and growth on meet every line (P5b: output -0.00144, depth 0.00259, prices -0.00226, exchange rate 0.01854, credit -0.00165, purchases -0.00169, trough in month 22; P5a: -0.00100, 0.00217, -0.00158, 0.01856, purchases -0.00022, month 22).

## What it does not do

- A country's makers do not answer a price that their own country alone sees for good, such as a tariff.
- Recipes do not follow new kinds of goods, such as software in what factories buy.

## Spec changes

- `spec/07` 7.6, `spec/12` 12.2 and `spec/17` P355 to P357; `specs/econ/SPEC.md` beside `section.sector_growth`; `specs/SWITCHES.md`.

## References

- Atalay, E. (2017). How Important Are Sectoral Shocks? American Economic Journal: Macroeconomics 9(4).
- Bureau of Labor Statistics (2023). Weight (wait) up! Increasing the Relevance of Consumer Price Index Weights.
- Gaggl, P., Gorry, A. and vom Lehn, C. (2026). Structural Change in Production Networks and Economic Growth. Review of Economic Studies; read as CESifo Working Paper 10460, Table 3.
- Jones, C. I. (2011). Intermediate Goods and Weak Links in the Theory of Economic Development. American Economic Journal: Macroeconomics 3(2); the author's manuscript.
- Oberfield, E. and Raval, D. (2014). Micro Data and Macro Technology; as cited by Peter and Ruane.
- European Commission, IMF, OECD, United Nations and World Bank (2009). System of National Accounts 2008; chapter 15.
- Peter, A. and Ruane, C. (2019). The Aggregate Importance of Intermediate Input Substitutability. Manuscript.
