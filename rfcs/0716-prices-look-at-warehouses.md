# RFC 0716. Prices look at warehouses

Status: accepted
Date: 2026-12-31
Design sections: 8.2, 17.1 (P03b, P261); trade SPEC (Stability region, Per-market inventory gain)
Release: 1.0, P8 (#2034)
Amends: RFC 0458 (the note on ADR 0090's stability region)

## Summary

The price rule of 8.2 has two terms: this month's orders against what is made (kappa1), and the stock in the warehouse against its target (kappa2). Every run so far has kappa2 at 0, its start value until E2 fits it (ADR 0508), so nothing brings a market's stock back to its target. Over a few years that hardly shows. Over 150 years it does. In a world of the run to 2150 the warehouses of China, which grows fast, are empty from about year 50 on, while Germany's hold two to four times their target. That makes prices answer to the wrong thing, and it is one of the two faults that the exact count of what is shipped (RFC 0715) uncovered. The other, inputs that eat the whole price of a good after a century, is RFC 0717's.

This RFC gives the stock term its strength from the record, with no new number, and keeps it inside the stability region at the speed with which the run's buyers change their seller.

## Decisions

### D1. How strong is the stock term?

- A. 0, until E2 fits it. The pre-registration asks for an inventory half-life that is finite and at most 24 months, and leaves kappa2 at 0 only where that meets it (`specs/inference/PREREGISTRATION.md`). At 0 there is no half-life.
- B. What closes the gap at the pace of the record. While a gap closes slowly the price is near where its two terms cancel, kappa1 (D - Q) / Q = kappa2 (S - S\*) / S\*, and the stock loses D - Q a month, so the part of the gap that goes in a month is kappa2 / (kappa1 s\_g). P261 has it at 12.5% a quarter (Ramey and West 1999), ln(1 / (1 - 0.125)) / 3 = 0.0445 a month. So kappa2 = 0.0445 kappa1 s\_g in each market, at its own kappa1.
- C. One kappa2 for every market. The half-life would then differ by market with kappa1 and s\_g, which spread threefold.

Recommendation: B. The half-life comes to about 18 months, inside the pre-registered band, and P03b leaves the free parameters of a run that has it on.

Decision: B, under the owner's standing rule (law 9, ADR 0528).
Row: ADR 1296

### D2. What keeps it stable when buyers change their seller slowly?

ADR 0506 caps each market's kappa2 at a share of its stability limit. That limit is worked out for buyers who react at once, and RFC 0458 wrote that slow ones only widen the region. That holds for kappa1. For kappa2 it is wrong: the stock term adds up what the flow has left, and an answer that comes late makes such a rule swing. At a half-life of 30.6 months the limit is 0.001 to 0.05, where it is 0.11 to 0.36 for buyers who react at once.

- A. Leave the cap as it is.
- B. The cap at the run's rho: the same linearized market with the demand of a price that follows the posted one at rho, a fourth state. At rho = 1 it is the region of ADR 0019. A market among others of its own country faces buyers who react at once (ADR 1295), so the cap is the lower of the two.

Recommendation: B.

Decision: B, under the owner's standing rule (law 9, ADR 0528).
Row: ADR 1297

The switch is `section.stocked_prices`, off by default: it moves every stored result with sticky prices. The run to 2150 has it on.

## Limits

Written before any run to 2150 with the section on had been read.

1. With the section off no stored result moves.
2. After a tenth is added to the stock of every traded good in the United States, half of the gap is gone within 24 months (the pre-registered band), in members 0 to 3.
3. The run to 2150 meets its limits as they stand, in worlds 0 to 3, and in worlds 4 to 7 that nobody has run.
4. Over the last 50 years of those runs the stock of each traded good in each of the six large economies is on average between a half and one and a half of its target. The United States' ratio of stocks to sales has stayed within 1.25 times its median since 1992.
5. Every line of the P5a and P5b gates is met with it on too.

## Results

1. Met: the section is off by default.

2. Missed. Months until half of the stock added is gone (`stock_added_to_warehouses_goes`):

| World | Farm goods | Oil, gas and fuels | Coal and mining | Food | Light manufactures | Chemicals and metals | Machinery |
|---|---|---|---|---|---|---|---|
| 0 | 26 | over 60 | 48 | 22 | 23 | 22 | 22 |
| 1 | 22 | 33 | 32 | 19 | 19 | 18 | 18 |
| 2 | 20 | 19 | 20 | 17 | 16 | 17 | 16 |
| 3 | 33 | over 60 | 44 | 24 | 26 | 23 | 23 |

   World 2 meets it for every good. In the others the cap of D2 holds the term back where buyers and sellers answer prices most, which is where goods can be stored longest. A stronger term would make those markets swing. The limit stands, and the miss goes to the fit of the price rule (E2).

3. Met in all eight worlds, with RFCs 0717 and 0718: 1.83 or 1.84% a year per worker, 94.2 to 99.7% at work, prices within 0.2 points a year of their targets.

4. Met in worlds 1 and 4. Missed in the six others, in 12 of 336 markets:

| World | Country | Good | Stock over its target |
|---|---|---|---|
| 0 | United Kingdom | oil, gas and fuels | 1.66 |
| 2 | Germany | farm goods, oil, coal, food | 2.04, 2.12, 2.69, 2.36 |
| 2 | Japan | coal and mining | 2.43 |
| 3 | United Kingdom | oil, gas and fuels | 7.61 |
| 3 | Germany | oil, gas and fuels | 1.81 |
| 5 | Germany | coal and mining | 1.77 |
| 6 | Germany | oil, coal | 1.51, 2.10 |
| 7 | Germany | coal and mining | 2.09 |

   Every other market of the six economies is between 0.78 and 1.5 of its target. These industries lose ground to the rest of the world for a century, in Germany coal to a twentieth and oil to less than a hundredth of what they made in 2000. From about 2045 on their markets swing by half and more within a few months and do not stop. How strongly a seller's price reacts is capped at three quarters of what its market takes without swinging, but that is worked out in 2000 and never again. Makers in these industries come to answer their price more than twice as much, as pay becomes a larger part of what they make and inputs of their price. With both reactions halved, coal and oil in world 2 start to swing 40 years later and farm goods and food not at all by 2130. The limit stands. The reactions have to follow the market (#2039).

5. Met. Means over 32 worlds on the CI pack:

| Line | P5b, off | P5b, on | P5a, off | P5a, on |
|---|---|---|---|---|
| Trough of output, month | 22 | 22 | 22 | 22 |
| Output below the path | -0.00136 | -0.00148 | -0.00087 | -0.00097 |
| Depth of output | 0.00232 | 0.00251 | 0.00189 | 0.00205 |
| Prices | -0.00242 | -0.00247 | -0.00161 | -0.00163 |
| Exchange rate | 0.01853 | 0.01853 | 0.01856 | 0.01856 |
| Credit | -0.00211 | -0.00170 | | |
| Purchases of households | -0.00189 | -0.00168 | -0.00030 | -0.00017 |

By itself, without RFCs 0717 and 0718, the section does not mend the run to 2150: world 2 meets its limits, world 1 stops in month 1606 with a payment past the ledger's range, and world 3 has 74.3% at work.

## Spec changes

- 8.2 and 17.1: the strength of the stock term under the section, and its cap at the run's rho.

## References

- Ramey, V. and K. West (1999). Inventories. Handbook of Macroeconomics 1B.
