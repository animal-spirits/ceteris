# RFC 0719. Prices react by how much their makers answer

Status: accepted
Date: 2026-12-31
Design sections: 8.2
Release: 1.0, P8 (#2039)
Amends: RFC 0716 (prices look at warehouses), RFC 0664 (which part of a shortage counts)

## Summary

How strongly a seller's price reacts to demand and to its stock is capped at three quarters of what the market takes without swinging (8.2, ADR 0263). The cap is worked out for the economy of 2000. Two things take a market past it as a century goes by (#2039). Its makers come to answer their price more, as they lose workers and as bought goods leave them less of the price. And sellers with nearly full warehouses count as short of goods and ask what the last unit of their orders costs, a third reaction that the cap doesn't count. Markets that lose ground then start to swing and don't stop. The reactions now follow the makers, and a market asks that cost only for orders that it can't fill from its stock either.

## Background

RFC 0716 asks that stocks stay between a half and one and a half of their target from 2100 to 2150. In eight worlds 12 of 336 markets miss it: German oil, coal, farm goods and food, British oil and Japanese coal, with 1.5 to 7.6 times their target. Their output, price and stock move by half and more within a few months, from about 2045 on. In world 2 with both reactions halved from the start, German farm goods and food never swing, and coal and oil start 40 years later.

The limit of a market falls with J = E r + eta eps / (2 - eta), E being what its buyers and eps what its makers answer. A maker's answer is eps = sigma s_L / (1 - s_L) times its price over what bought goods leave of it, s_L being pay as a part of what is left. Two things raise it:

- With sigma = 0.8 pay becomes a larger part as an industry loses workers faster than capital. In 2070 of world 2 German farms have a tenth of their workers of 2000. With the value added of 2000 their eps is 11.5, where the cap has 4.6; for food makers it is 19.3 for 9.4.
- An industry that shrinks keeps its capital for long, so its price falls towards what its bought goods cost. In 2065 of world 13 makers of Japanese coal have eps 11 to 17, where the workers alone give 4 and the cap has 1.4.

E has hardly moved (8.1 for 8.2 and 3.6 for 3.6 in Germany).

The third reaction is that of `section.full_cost`. A market with more orders than it made, and a stock below its target, moves toward the cost of the last unit of its orders by the part of the orders beyond what it made (ADR 1193). That cost is above the price by the excess of orders over eps, so the step is the square of the excess over eps. For British oil, with eps of 0.4 and in world 15 a kappa1 of 0.056, that is more than the price rule's own step as soon as orders are 2% above output. It acts at any stock below the target, however little below. Until RFC 0716 nothing else answered such a stock; now kappa2 does.

## Decisions

### D1. What do the reactions follow?

- A. Nothing, as now.
- B. J. Both reactions of a market are what they are at the opening times J of the opening over J now, at most 1, with eps of the workers that its makers have and of what bought goods leave of their price. The share P03d of the limit then stays what it is at the opening. It needs no new number and no memory.
- C. The limits measured again each year, blocks of markets included. A measurement takes a minute and more.

Recommendation: B. Prices of commodities have not come to swing more since 1700, while farms went from most of what people make to a few percent of it (Jacks, O'Rourke and Williamson 2011: "there is little evidence of trend").

Decision: B, under Antonio's standing rule (law 9, ADR 0528).
Row: ADR 1303

It acts under `section.sector_growth`, off by default, where industries shrink for as long as a run lasts. A market whose makers come to answer less keeps its reactions.

### D2. Which orders ask what they cost?

- A. As now: all orders beyond what was made, whenever the market's stock is below its target. RFC 0664 keeps the stock that a seller wants to hold out of the count, because a seller that waits until its shelves are bare has turned buyers away by then.
- B. Those orders times the part that the stock lacks of its target, as the part of the sellers that have run out.
- C. The orders that neither what was made nor the stock can fill.

Recommendation: C, where prices look at warehouses (`section.stocked_prices`). RFC 0664's reason was that nothing else answered a stock that runs down. Now kappa2 does, from the first unit below the target and at the pace of the record, so what is left for the cost is a warehouse that runs out. B was tried first. It calms British oil in worlds 12 to 15, but not in world 3, where demand swings with pay every four years (#2037), stocks fall to half their target each time, and the cost then takes the price up by 12% in half a year. With B its oil swings in Germany, Britain and Japan, with C in Germany alone. C has a cost: in world 12, whose prices hardly react, the push toward cost was what kept British oil from running low, and with C nothing does (see Results). Without the section the rule stays.

Decision: C, under Antonio's standing rule (law 9, ADR 0528).
Row: ADR 1304

### D3. Until when do sellers cut the price of far too much stock?

`section.markdowns` has the sellers of a stock over twice its target cut the price by up to 2.75% a month "until it clears, whatever the flow" (ADR 1030). The number is from Kim (2021): firms cut off from credit priced 15 to 18 points below the others within two quarters, and ran down their stock. The rule kept the pace and left out the end.

With every part on and D1 and D2, world 0 shows what that does. A strait closes in year 26, and Japan's one oil market runs dry and then makes too much. Sellers cut its price for 30 months on end, to a third of where it was, although orders come to four times what is made. Buyers from importers follow prices slowly (S12), so they are still coming when the stock is gone. The price then rises fivefold, everyone leaves, and it starts again. By year 39 Japan's factories stand still for want of oil. On main the same swing runs at a steady size of about 1.3 log points, within the limits of the run.

- A. As now.
- B. Sellers cut the price as long as orders are no more than what is made. Once they are more, the stock sells, and as long as it is over twice the target its price stays: no further cut, and no rise for orders that the stock fills. No new number.
- C. Sellers stop at 16.5 points below the price that buyers pay on average, the depth that Kim measures.
- D. No cuts where prices look at warehouses, whose stock term answers a surplus too.
- E. Sellers cut the price only for the stock that is still there after six months at the month's orders and output, Kim's two quarters.
- F. As B, but orders above what is made may raise the price while the stock sells.

Recommendation: B. Buyers come back slowly, so a cut that goes on after orders have passed output brings in more of them than the stock and the makers can serve. That is the month at which B stops. The others were tried:

- C lets the swing grow, since a market that its country turns to is most of that average itself.
- D calms most, but the runaway of small industries behind borders that RFC 0592 ended needs the cuts: kappa2 is capped by what the small market of 2000 could take.
- E was the first choice. Its first version counted the orders and left out what is made in the six months. In world 3 Bulgaria's makers then fell from 12 billion a year to 2 million after year 50: full warehouses were never far enough above what six months of orders take, so no price came down, the runaway of RFC 0592. With the output counted that is gone, but with the chances 826 Japan's sellers cut the price for seven more months after orders had passed output, the swing of its oil price grew to 3.5 log points, and Japan's prices rose by 2.5 points a year over ten years.
- F keeps that swing at 0.9 log points, the calmest of all. But with a border ten times as dear prices are 9% up after 33 years and households owe 2.2 times the money of the start, where they owe 0.3% of it without D3. A seller whose makers have stopped asks more there every month although its warehouse is full.

Decision: B where `section.stocked_prices` is on, under Antonio's standing rule (law 9, ADR 0528). Without it the rule stays, and no stored result moves.
Row: ADR 1305

## Limits

Written before any run with D1 had been read. The first version of D1 took the value added of 2000 and had no D2. It met every limit in 6 of the worlds 0 to 7 and then in 2 of 8 to 15, which nobody had run. Both causes above, and the choice of C over B, come from those 16 worlds. The limits stay. Worlds 16 to 23, which nobody had run, were then read once with D1 and D2 (see Results). D3 came after them, from a run with every part on, so the worlds that nobody had run were then 24 to 31, and for every part the chances 811 to 818. They were read once with the first version of D3. The second version of D3 came after them, from world 3. Worlds 32 to 35 and the chances 821 to 828 were read with it, and the chances 826 missed. The version that stands came from those, so the worlds that nobody has run are now 36 to 43, and for every part the chances 829 to 836.

1. Without `section.sector_growth` and `section.stocked_prices` no stored result moves, and with them the first month is as it was.
2. Limit 4 of RFC 0716 as it stands: from 2100 to 2150 the stock of each traded good in each of the six large economies is on average between a half and one and a half of its target. In worlds 0 to 35, which are known, and in worlds 36 to 43.
3. The limits of the run to 2150 as they stand, in the same worlds.
4. In those runs no market of the six economies swings more late than early: the standard deviation of the monthly change of the log price from 2100 to 2150 is at most one and a half times that of 2001 to 2050, or 0.01 where that is more. The source is the record above.
5. Every line of the P5a and P5b gates is met with both on, and 40 years with every part on pass, in both worlds with their own chances and with the chances 821 to 836.

6. A border ten times and twice as dear for 100 years on the CI pack (`border_report`, RFC 0592), with both sections and with `section.stocked_prices` alone. The price index and the world's output at every line that the report prints are within 10% of those without D3, and prices are at rest at the end wherever they are without D3. Added on 2026-12-31 at the review of this RFC, before the runs with D3 as it stands.

## Results

CI pack with the data of #1529, 2027-01-01, commit of this PR.

1. Met. The sections are off by default, `pack_ci_golden` passes, and the first test of `world/tests/rfc0719.rs` holds the factor at 1 at the opening.

2. to 4. Limit 2 is not met in every world, and neither is limit 4. In 44 runs to 2150 10 miss the limit on stocks, in 70 of 1848 markets, and 8 the one on late swings. 30 worlds meet all three limits: 0, 1, 2, 4, 5, 6, 7, 8, 10, 11, 13, 14, 15, 16, 17, 20, 21, 23, 24, 25, 26, 28, 31, 33, 34, 37, 38, 40, 41, 42. Worlds 0 and 1, which the run of the P8 gate takes, are among them. Limit 3 is met in all 44: the world makes 1.83 to 1.86% more a year per worker, 94 to 100% of workers have a job, and prices stay within 0.44 points a year of their targets.

These worlds miss a limit. P03d is the part of what a market takes without swinging that the world's reactions use. 36 to 43 had never been run.

| World | P03d | Stock over target outside 0.5 to 1.5 | Price swings more late than early, a month |
|---|---|---|---|
| 3 | 0.310 | none | German oil 0.57% to 1.11% |
| 9 | 0.053 | British farm goods 1.62; British oil 0.18; British coal 1.82; Japanese farm goods 0.46; Japanese oil 1.91; other countries' oil 0.32 | none |
| 12 | 0.072 | British oil 0.26; British coal 1.61; Japanese oil 1.70; other countries' oil 0.36 | none |
| 18 | 0.076 | British oil 0.28; British coal 1.80; Japanese oil 1.65 | none |
| 19 | 0.144 | British oil 0.37 | none |
| 22 | 0.034 | German farm goods 0.10; British farm goods 1.72; British coal 1.84; British light goods 1.57; Japanese farm goods 0.41; Japanese oil 1.57; Japanese food 0.37 | British oil 0.06% to 1.09% |
| 27 | 0.978 | German coal 1.94 | none |
| 29 | 0.856 | none | German oil 0.1% to 1.24% |
| 30 | 0.569 | none | American coal 0.36% to 1.13%; Japanese coal 0.26% to 9.14%; Japanese chemicals 0.2% to 1.46% |
| 32 | 0.336 | British oil 1.67 | British oil 0.09% to 3.92% |
| 35 | 0.559 | none | American coal 0.46% to 1.39%; Japanese coal 0.26% to 8.97%; Japanese chemicals 0.26% to 3.6%; Chinese chemicals 0.38% to 1.52% |
| 36, new | 0.043 | German farm goods 0.25; British farm goods 1.69; British coal 1.68; British light goods 1.59; Japanese farm goods 0.39; Chinese oil 2.29; other countries' oil 0.43 | British oil 0.06% to 1.17%; Chinese oil 0.26% to 1.47% |
| 39, new | 0.033 | American oil 0.45; German farm goods 0.09; German coal 0.47; British farm goods 1.65; British coal 1.54; British light goods 1.79; Japanese farm goods 0.27; Japanese coal 0.33; Japanese food 0.41; Japanese light goods 1.61; Chinese oil 0.47; other countries' oil 0.39 | British oil 0.07% to 2.41% |
| 43, new | 0.003 | American light goods 0.45; American chemicals 0.48; German farm goods 0.35; German oil 1.83; German coal 1.58; German light goods 1.87; German chemicals 1.62; German machinery 1.82; British farm goods 1.69; British coal 1.87; British food 1.78; British light goods 1.92; British chemicals 1.83; British machinery 1.93; Japanese light goods 1.80; Japanese chemicals 1.62; Japanese machinery 1.83; Chinese oil 0.08; Chinese coal 0.06; Chinese food 0.32; Chinese light goods 0.31; Chinese chemicals 0.27; Chinese machinery 0.30; other countries' coal 1.69; other countries' food 0.18; other countries' light goods 1.95; other countries' chemicals 1.89; other countries' machinery 1.92 | none |

Four causes are left. None is a reaction that grows with the century, which is what this RFC mends. On the data before #1529 and without it eight worlds missed the limit on stocks, with up to 7.6 times the target.

- **Reactions near zero.** Eight worlds (9, 12, 18, 19, 22, 36, 39, 43) drew a P03d under 0.15, and all of them miss. A stock that has left its target is hardly called back there (#2196).
- **Reactions near the most a market takes.** World 27 draws 98% of it at the opening, so any later change takes it past.
- **Industries that die out.** In world 35 Japan's coal makers fall from 620 million a year to 0.4 million by 2130. Their price nears the cost of what they buy, output answers a price 5,000 times as strongly as in 2000, and coal swings, with chemicals behind it. World 30 has the same swings. In worlds 3 and 29 it is German oil, whose workers fall from over 100,000 in 2010 to one or two by 2150; in world 3 it also swings from the start, with pay (#2037). An industry has no way to close (#2194).
- **A cycle of one oil market.** In world 32 Britain's oil goes round in about three years after 2110. A shortage takes the price up, buyers abroad leave by half within a year, stock reaches five times its target, makers send 98% of their workers home, and then the stock runs out. Buyers who look abroad follow prices with a half-life of 31 months (S12), so they leave and come back late and together. It is the swing that Japan's oil has after a strait closes (#2195).

5. Met. Every line of the P5a and P5b gates is met with both sections on (`policy_shock_ci`). The 40 years with every part on pass in both worlds with their own chances, with 821 to 828 and with 829 to 836, which nobody had run.

6. Met. D3 makes no difference that shows: the price index and output are within 1% of those without it at every line of all four runs (10% asked). With `section.stocked_prices` alone prices are at rest at the end, with D3 and without. With both sections they aren't in either case: they move by 0.42% a year at ten times and 0.34% at twice, and as they rest with the second section alone, that comes from `section.sector_growth`, under which costs go on changing by sector. The runaway that the border test was written against stays away: at ten times the index ends at 1.08 and 1.04, where it more than doubles with no section on.

The runs also have the sections that the test always switches on (`section.consumption`, `section.output_target`, `section.markdowns`); the last column has none.

| Border | Sections | Month | Index, output with D3 | Without D3 | With no section |
|---|---|---|---|---|---|
| ten times | both | 100 | 0.969, 0.974 | 0.968, 0.977 | 3.605, 0.919 |
| ten times | both | 400 | 0.991, 0.986 | 0.990, 0.984 | 1.771, 0.976 |
| ten times | both | 800 | 1.052, 1.002 | 1.052, 0.999 | 2.083, 0.985 |
| ten times | both | 1200 | 1.082, 1.035 | 1.082, 1.035 | 2.311, 0.986 |
| twice | both | 100 | 0.965, 1.004 | 0.965, 1.004 | 1.062, 1.012 |
| twice | both | 400 | 0.995, 1.001 | 0.995, 1.001 | 1.046, 1.013 |
| twice | both | 800 | 1.022, 1.015 | 1.022, 1.016 | 1.060, 1.013 |
| twice | both | 1200 | 1.052, 1.047 | 1.052, 1.047 | 1.069, 1.013 |
| ten times | `stocked_prices` | 100 | 0.941, 0.988 | 0.943, 0.988 | 3.605, 0.919 |
| ten times | `stocked_prices` | 400 | 1.020, 0.974 | 1.021, 0.975 | 1.771, 0.976 |
| ten times | `stocked_prices` | 800 | 1.042, 0.977 | 1.042, 0.977 | 2.083, 0.985 |
| ten times | `stocked_prices` | 1200 | 1.043, 0.977 | 1.044, 0.977 | 2.311, 0.986 |
| twice | `stocked_prices` | 100 | 0.974, 1.007 | 0.974, 1.007 | 1.062, 1.012 |
| twice | `stocked_prices` | 400 | 0.998, 1.007 | 0.998, 1.007 | 1.046, 1.013 |
| twice | `stocked_prices` | 800 | 0.998, 1.006 | 0.999, 1.007 | 1.060, 1.013 |
| twice | `stocked_prices` | 1200 | 0.998, 1.007 | 0.999, 1.006 | 1.069, 1.013 |

Households owe at most 1.1% of the money of the start at any line with the sections on, and up to 2.1 times it with none.

## What it does not do

- E stays at the opening. What buyers answer rises at most to theta + 1 as a seller's part of their purchases goes to 0, and most sellers are near it from the start.
- The parts of the price rule that the money-anchored variant has are left alone.
- The rule of `section.full_cost` without `section.stocked_prices` stays.

## Spec changes

- `spec/08` 8.2, `specs/econ/SPEC.md` beside `section.sector_growth`, `specs/SWITCHES.md`, `specs/p8/PLAN.md`.

## References

- Kim, R. (2021). The effect of the credit crunch on output price dynamics: the corporate inventory and liquidity management channel. Quarterly Journal of Economics 136; as RFC 0592 read it.
- Jacks, D., O'Rourke, K. and Williamson, J. (2011). Commodity Price Volatility and World Market Integration since 1700. Review of Economics and Statistics 93(3); read as IIIS Discussion Paper 284.
