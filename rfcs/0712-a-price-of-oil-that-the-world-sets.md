# RFC 0712. A price of oil that the world sets, and fields that answer it slowly

Status: accepted
Date: 2026-12-31
Design sections: 7.7, 8.2, 13.4; ADRs 0019, 0028, 0091, 0338
Release: 1.0, P8 Branch B (#2031)
Research: the sources below

## Summary

Every seller of a traded good in the model sets its own price and moves it by what it lacks. The speed is held low, since buyers leave a dear seller for others: theta of oil is 16.9. So the price of oil all over the world is as slow as that of one seller. When the rest of the world made 10% less oil for six months, the world made 8% less and paid 2.7% more at most. In the record it is 2 to 5% more for each 1% less.

This RFC has the price of oil move each month by what the whole world lacks, and has fields make what they can with an answer to the price as slow as in the record. OPEC and fields that run down have RFCs of their own.

## Decisions

### D1. Which prices move with the world's market?

98.9% of the prices of raw materials change in a month, 48.7% of those of fuels and power, and 10.8% of those of finished goods (Nakamura and Steinsson 2008, table VI, 1998 to 2005).

Options:

- A. Crude oil and gas; among the ten goods, the one that holds them with refined fuels. Its elasticities are the best measured of all raw materials.
- B. All raw materials that exchanges trade. The same rule fits them, but the short-run elasticities of each have to be found first, and crops have a harvest.
- C. Every good, by prices that clear all markets (`econ.price_formation`). Finished goods don't behave so, and the owner keeps today's rule.

Recommendation: A, with the rule written for a list of goods, so that B can follow.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-31.
Row: ADR 1290

### D2. By how much does the price move in a month?

Beside each seller's own step, the price moves everywhere by

```
ln((U + lambda (m V - S)) / Q) / (E_d + E_s),    V(t) = V(t-1) + g (U(t) - V(t-1))
```

U is what the world uses up in the month, V what it usually does, Q what it makes, S all stocks of oil, those of its users and on the way included, and m the months of use that they held at the first repricing. That is the move that would close the gap within the month if use and fields answered as in the record.

- E_d = 0.26 (P352) for use (Kilian and Murphy 2014; others have 0.18, 0.28 and 0.35), and E_s = 0.02 for fields within a month, which is P353 times P54 (D3; Newell and Prest 2019 have 0.017 within a quarter).
- lambda = 0.15 a month (P354), the part of the gap in its stocks that the trade closes (Gorton, Hayashi and Rouwenhorst 2013, as in P144).
- g = 2/13 a month (P190). The autocorrelation of 0.85 behind lambda is that of stocks over their mean of the last twelve months, and 2/13 is the pace with that mean's age.

Options:

- A. This, with every number from the record and none fitted.
- B. The same with the month's orders for U and the sellers' stocks for S. Tried first, and it missed (Results). A firm that makes 8% less needs less of everything and skips orders until its stocks of two to three months fit, so orders fall by 11% in the first month and swing for half a year.
- C. A, with stocks sized by the month's use and not by the usual. Tried second (Results). When everyone needs 4% more, sellers then want 4% more in store as well, at once, and the price moves by half as much again.
- D. The speed of the anchored rule's term for a whole good (P178), at most 0.3 and 0.09 to 0.18 after its caps. The price would take years to get where the record has it in three months.
- E. A price that clears the world's market within the month, solved for. It needs what each buyer would order at every price, and costs as much as another month's trade.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-31.
Row: ADR 1291

### D3. How do fields answer their price?

Today a field hires until its last worker earns their pay, like a factory. By that rule the output of the oil makers outside the rest of the world rose by 11% within five months of a price 10% higher.

Fields that are open pump what they can. Over years with a price 1% higher they give 0.21% more (Bornstein, Krusell and Rebelo 2023, 14,000 fields, 1970 to 2019), and within a month 0.02% (D2).

Options:

- A. A field makes what its wells and machines allow, times its price over its country's prices to the power P54 = 0.21. It closes a tenth of the way there each month (P353), so that the first month's answer is 0.02. It stops only where stocks are full, inputs lack or hands are missing.
- B. A lower elasticity between workers and machines at fields. It gives the size but not the slowness, and moves every place that reads that elasticity.
- C. Output that nothing but investment moves. The record has some answer.

Recommendation: A. P54 leaves its guess of 0 to 0.2.

Decision: A, recommended, taken under the same rule, 2026-12-31.
Row: ADR 1292

### D4. How do those who use oil answer its price?

The rule of D2 closes the gap within a month if use falls by 0.26 for each 1 that the price rises. In the model it falls by half of that, 0.15 after four months when everyone needs more. Households take other goods when oil is dear, but firms burn a fixed amount for each unit of what they make, and answer only by making less.

Options:

- A. A firm burns less oil for the same work by P352 = 0.26 for each 1 that oil costs more, over the other prices of its province. It is the figure of D2, so that rule and users agree. Coal and gas keep their amounts, and what crude a refinery takes for its fuel stays.
- B. A slower price, so that it moves less before half the loss is over. It would fit the limits by the speed that fits them, and the users' answer would stay half the record's.
- C. A choice between oil, coal, gas and power by their costs. It is what the switch to new energy needs (ADR 0035, Branch D). It takes years and is no answer for a month.

Recommendation: A. What firms do in place of the oil that they save costs them something, which A leaves out: for a price 25% higher that is half of 25% on the 6.5% saved, below a hundredth of the oil bill.

Decision: A, recommended, taken under the same rule, 2026-12-31.
Row: ADR 1293

## Limits

Written on 2026-12-31 before any run at these numbers was read. Seen before that: member 0 with 8% less oil for six months at speeds of 0.5, 1 and 2 in place of 1 / 0.28 = 3.6, whose prices were 21, 25 and 26 log points higher at most, five to eight months after the start.

**The range for the price.** Use falls by 0.18 (Inoue and Kilian 2020) to 0.35 (Baumeister and Hamilton 2019) for each 1 that the price rises, and fields answer by 0.02 (within a month) to 0.15 (Baumeister and Hamilton). So the price moves by 1 / (0.35 + 0.15) = 2.0 to 1 / (0.18 + 0.02) = 5.0 for each 1% of oil lost, both in logs. For 8% less that is 17 to 42 log points.

The runs are on the CI pack with the sections of the P5b gate, each beside the same run without the shock. All changes are in logs.

| | Shock, for six months | Limit | Source |
|---|---|---|---|
| 1 | every field makes 8% less | the price is 2.0 to 5.0 times the loss at its highest | above |
| 2 | the same | it is highest within eight months of the start, and less than a quarter of that 18 months after the start | Kilian and Murphy: highest after three months, gone within a year; their losses are half made up within six months |
| 3 | every field makes 5% more | 2.0 to 5.0 times the gain, downwards | above |
| 4 | everyone needs 4% more oil for the same work | 2.0 to 5.0 times the need | above |
| 5 | 1, held out: the world's output a year after the start | 0 to 1.0% less for each 10% that the price rose at its highest | Baumeister and Hamilton: 0.5% |

Shock 1 runs on member 0, which chose nothing but was looked at. Shocks of 5% less, 5% more and 4% more needed run on members 1, 2 and 3, which nobody has looked at. What stocks do is printed beside them.

**Added after the first form of D2 had missed on members 0 to 2, and before the second ran on any member but 0.** 6% less, 6% more and 5% more needed on members 4, 5 and 6. And 5% less for a whole year on member 7, whose output after a year stands beside Baumeister and Hamilton's: their figure is for a loss that lasts, and shock 1 has been over for six months by then. Limit 5 stays as it was written for shock 1, and its miss stands in the results.

**Added after the second form had missed on members 3 and 6, and before the third ran.** 7% less, 7% more, 6% and 3% more needed on members 8 to 11, and 4% less for a year on member 12. The third form missed on members 1 and 3 to 8 as well, before the others ran, and led to D4. Members 9 to 12 were run once, after every choice was made.

**A ninth limit, added after the first runs with D4.** The price must stay while oil lacks: its mean from the second month to the last of the shock is 2.0 to 5.0 times what lacks as well. The first runs with D4 met the limits for its highest value and were back to normal in month five of six, since firms took each price two months late.

6. With the section off every run keeps its bits.
7. A growing world and a still one keep the price of oil steady over 40 years: over other prices it moves by less than 0.5% a year from year 10 on.
8. The runs to 2150 and the lines of the P5b gate meet their limits with the section on. It stays off by default until they do and P5a's verdict is in.

## Results

CI pack, sections of the P5b gate with `section.fuel_saving` and `section.oil_market`, 2026-12-31. Columns 3 to 6 are over what lacks, in logs.

| Member | Shock | Price at its highest (2.0 to 5.0) | In month (by 8) | Mean while it lasts (2.0 to 5.0) | 12 months after the end (under a quarter of the highest) |
|---|---|---|---|---|---|
| 0 | 8% less | 2.93 | 2 | 2.05 | 0.06 |
| 1 | 5% less | 2.90 | 2 | 2.36 | 0.05 |
| 2 | 5% more | 2.82 | 2 | 2.17 | 0.04 |
| 3 | 4% more needed | 3.36 | 2 | 2.94 | -0.08 |
| 4 | 6% less | 2.91 | 2 | 2.08 | 0.06 |
| 5 | 6% more | 2.87 | 2 | 2.27 | 0.07 |
| 6 | 5% more needed | 3.26 | 2 | 2.44 | -0.08 |
| 7 | 5% less for a year | 2.92 | 2 | **1.90** | 0.14 |
| 8 | 7% less | 2.92 | 2 | 2.21 | 0.08 |
| 9, run once | 7% more | 2.89 | 2 | 2.19 | 0.05 |
| 10, run once | 6% more needed | 3.29 | 2 | 2.55 | -0.02 |
| 11, run once | 3% more needed | 3.24 | 2 | 2.49 | -0.30 |
| 12, run once | 4% less for a year | 2.96 | 2 | **1.91** | 0.12 |

Without the section the price rose by 0.3 for each 1.

**What misses.**

- Limit 9, by 0.1, for both losses that last a year. Among the ten goods two fifths of the oil good goes to its own makers, since wells and refineries are one, so everyone else lacks less than fields lose. The fifty have them apart. From month four on the price stands at 1.7 times the loss.
- Limit 5 as it was written for shock 1: a year after its start, six months after its end, the world makes 0.1% more than without it, where it should be no more. While the loss lasts output is up to 0.95% lower. In the two losses of a year it is 0.12 and 0.13% lower for each 10% of the price, inside the limit and a quarter of what Baumeister and Hamilton have.
- Limit 7 in a growing world. The price of oil falls by 0.74% a year beside others where 0.5% is allowed; in a still world it moves by 0.04%. Fields grow with everything else, but the need for fuel grows by 0.7 of that (`section.fuel_saving`). Fields that keep pace with what the world needs are the next part of #2031, and the runs of limit 8 come with it.

**What was tried on the way.** The limits did not move.

| | Price at its highest | |
|---|---|---|
| Orders for use, sellers' stocks alone | 5.8 to 6.7 | misses on members 0 to 2 |
| Use, stocks sized by the month's use | 3.8 to 4.3; 5.9 and 6.7 when more is needed | misses on members 3 and 6 |
| Stocks sized by usual use | 5.0 to 6.8 | misses on seven of members 0 to 8 |
| With D4, firms a month late | 4.2 to 4.9 | meets the limits of the highest value; back to normal while oil still lacks |

## What it does not do

- A dollar price. A seller's price in its own money moves by the world's gap and by its own, not at once with its currency.
- A price that jumps on news, before oil lacks. Stocks here follow use and not what people expect (#1138).
- OPEC, fields that run down, and gas apart from crude (#2031).
- Raw materials other than oil (D1, B).

## Sources

- Baumeister and Hamilton (2019), Structural interpretation of vector autoregressions with incomplete identification: revisiting the role of oil supply and demand shocks, American Economic Review 109(5).
- Bornstein, Krusell and Rebelo (2023), A world equilibrium model of the oil market, Review of Economic Studies 90(1).
- Gorton, Hayashi and Rouwenhorst (2013), The fundamentals of commodity futures returns, Review of Finance 17(1).
- Inoue and Kilian (2020) and Newell and Prest (2019), as Kilian (2020) gives them in Understanding the estimation of oil demand and oil supply elasticities, Federal Reserve Bank of Dallas working paper 2027.
- Kilian and Murphy (2014), The role of inventories and speculative trading in the global market for crude oil, Journal of Applied Econometrics 29(3).
- Nakamura and Steinsson (2008), Five facts about prices: a reevaluation of menu cost models, Quarterly Journal of Economics 123(4).
