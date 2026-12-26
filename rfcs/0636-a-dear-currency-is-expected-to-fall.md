# RFC 0636. A currency out of line with prices is expected to come back

Status: accepted
Date: 2026-12-26
Design sections: 9.2, 12.2, 17.1 (P185, P272); money SPEC (P5a exchange rates)
Release: 1.0, P5a (#1864)
Research: none of its own; the source is read below

## Summary

The financier of a currency expects next month's rate to be what the rate was lately (ADR 0405), so an exchange rate has no level to return to. That is harmless while trade answers a rate at once, since trade then pays for a position as fast as it opens. When trade takes years to answer, as it does in the data and with S12 on, the rate runs away. This RFC has the expected rate go back to purchasing power at the speed the data show, where central banks set rates.

## Why it runs away

Let x be the log of a rate over purchasing power, q its position over a year's output and s what buyers have taken in of x. Then x = m - q, m' = k (x - m), q' = b s and s' = (x - s) / T. With an expectation that follows the rate at k a month and trade that follows it at 1/T, the loop is stable only if k T < 1: the expectation must be slower than trade. P185 is 12 months and the small pack's fit of S12 is 30.6, so k T = 2.55. If m goes to purchasing power instead, the loop is stable at every k and T.

On the CI pack with S12 at 30.6 months, saving households (RFC 0634) and no shock, all four runs of 100 years stop, in years 36 to 72, or 37 to 86 with banks. Traced in member 3: Bulgaria's currency swings with a period of some ten years and then rises without end, since at any rate foreigners go on sending it the transfers of 2000. Valued in dollars these swamp the world's, the United States loses money, prices fall there and the policy rate reaches zero.

## Decisions

### D1. What does the financier expect of a rate?

Ca' Zorzi and Rubaszek (2020), ten currencies against the dollar, 1975 to 2017: real exchange rates go back to their mean, the nominal rate does all of it and prices none, and a half-life of three years, fixed in advance from the literature, forecasts better than a random walk by 13% for the euro and 15% for the pound at two years, and by 32% and 25% at five. Ca' Zorzi, Muck and Rubaszek (2013) find the same for nine effective rates with three years and with five. Rogoff's (1996) consensus is three to five.

- A. The rate at which the same money buys the same goods as when the run began: m closes its gap to it with a half-life of P272 = 36 months, wherever central banks set rates. Without them (`section.monetary` off) nothing holds prices, so prices cannot hold the rate, and m follows the rate as before.
- B. The rate's own past with a half-life of P185 (status quo).
- C. Both: m follows the rate and is pulled to purchasing power. Tried with a half-life of 48 months: Bulgaria's currency still rises to sixty times its value in twenty years.
- D. A everywhere. ADR 0413 tried this before the model had central banks and it broke a world at rest; it still does (the 1,500-month test of the fixture without monetary policy: a rate moves by 64%).

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26; amends ADRs 0405 and 1102, and takes up ADR 0413 where central banks set rates.
Row: ADR 1125

P185 keeps the value Antonio set.

## Results

**100 years without a shock**, CI pack, four members, S12 at 30.6 months, saving households, no banks, and the slower central banks and investment that #217 has in hand. Before, all four stop. With this RFC all four last. The standard deviation of inflation over a year is 0.04 to 0.14 points in every decade in the United States and at most 2.2 in any country and decade (Bulgaria).

**The rate-shock score** in the gate's configuration of today, 32 members:

| | Without banks | | With banks | |
|---|---|---|---|---|
| | Before (RFC 0629) | With this RFC | Before | With this RFC |
| Output at its lowest | -0.51%, month 6 | -0.51%, month 6 | -0.51%, month 6 | -0.52%, month 8 |
| Output, months 6 to 24 | -0.16% | -0.20% | -0.17% | -0.21% |
| Prices, months 24 to 48 | -0.03% | -0.23% | -0.02% | -0.24% |
| Currency on impact | +1.9% | +1.9% | +1.9% | +1.9% |
| Real credit of enterprises, months 12 to 36 | | | +0.25%, not met | +0.51%, not met |

P5a's criteria are all met, as before. Prices now stay lower for good, since the currency no longer keeps what the shock left. Real credit at P5b was missed and still is, by more, since debt is worth more at lower prices; #217 has its causes.

## Known limits

- The real rate of the year 2000 counts as the right one, though it may not have been, and countries that catch up grow dearer for good (Balassa 1964, Samuelson 1964).
- A union's index changes when a country joins; the parity is taken again there, so joining is no news of how dear the currency is.

## Tests

1. A currency whose prices rise by a tenth is expected to have lost half of that after 36 months, and a held position moves it once.
2. With trade that takes 30.6 months to go half the way a rate settles after a shock to its position; with the old expectation the loop swings ever wider.
3. Without monetary policy every rate is as before.

## Spec changes

- 9.2; 17.1, P185 and P272; money SPEC. `section.fx` is off by default, so no golden moves.

## References

- Ca' Zorzi, M. and M. Rubaszek (2020). Exchange rate forecasting on a napkin. Journal of International Money and Finance 104. Read as European Central Bank working paper 2151 (2018).
- Ca' Zorzi, M., J. Muck and M. Rubaszek (2013). Real exchange rate forecasting: a calibrated half-life PPP model can beat the random walk. European Central Bank working paper 1576.
- Rogoff, K. (1996). The purchasing power parity puzzle. Journal of Economic Literature 34(2). As cited in both.
