# RFC 0465. Prices that clear every market (S01), built and compared before 1.0

Status: accepted
Date: 2026-12-26 (first draft 2026-12-11)
Design sections: 8.2, 14, 17.2 (S01), 22; trade SPEC (deviations, Clearing prices)
Release: 1.0, P9 (#207)
Research: [Walrasian clearing in 1.0, after the Branch E and L results](../docs/research/walrasian-clearing-scope-2026-12-11.md)

## Summary

Section 8.2 describes a second way to form prices: a Walrasian mode that solves for clearing prices each month, for nesting tests and as a robustness switch. It was never built. The first draft of this RFC recommended leaving it out of 1.0, since the reference model solves the same equations and a solve in every month looked too slow. Antonio decided on 2026-12-25 to build it before 1.0 and compare it with the stock-flow rule. This RFC says what the mode solves, and holds the comparison.

## Decisions

### D1. Is the mode built before 1.0?

Options:

- A. Out of 1.0, kept as an option of S01.
- B. Built before 1.0 and compared with the stock-flow rule, which stays the default.

Decision: B, Antonio, 2026-12-25 (#207).
Row: ADR 1109

### D2. What do clearing prices clear?

Options:

- A. The orders and the goods of the month itself: what enterprises make in the month with the workers and the stocks of inputs they have, against what is ordered, stocks being filled included. In a month output can hardly change, and an enterprise that makes 1% more orders 3% more while it fills its stocks. In the first months of a run on the CI pack a third of the 11,366 markets need more than the clip of 30%, prices rise by a quarter in a month, and United States output moves between 0.65 and 1.03 of the start.
- B. The orders and the output that enterprises would choose at the prices and the going wage with their inputs at hand. The price of a market is then the marginal cost of the output that is ordered, and orders are what households, governments and investors want at the prices, plus the inputs of that output. Stocks and rationing still absorb what a month cannot make. It is the state the stock-flow rule comes to rest in, and the equations of the reference model at the month's wages, budgets and capital.

Recommendation: B. The option that 8.2 nests is the rest point of the rule.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26.
Row: ADR 1110

### D3. How are they found?

The unknowns are the log price and the log output of every market with an enterprise. A trial copies the world, sets them, pays the wages of the output, and runs the month's orders (E3) and sourcing (T2) as they stand, so every section that changes demand counts. Two gaps come back for each market: marginal cost over price, and orders over output. Each market closes its two gaps together at its own slopes (orders fall by 1 + theta per unit of price for a traded good and by a half for a local one, marginal cost rises by its own derivative), and Anderson's mixing over ten trials handles the ties between markets. The search ends when no gap is wider than 0.1%, or after 60 trials with the best one, whose gaps have the smallest sum of squares (the widest gap until #1869). A price moves by no more than the clip of the price rule (P03c) around expected inflation, so the two modes have the same largest step, and a market that would need more is counted.

Decision: as described, under the same rule, 2026-12-26.
Row: ADR 1111

### D4. The switch

`econ.price_formation`, 0 for the stock-flow rule and 1 for clearing prices, at tick 0. It excludes the money anchor, fixed prices, the storage switch and `section.output_target`, each of which sets prices or output another way. The parts of the price rule (`section.full_cost`, `section.markdowns`, its gains) do nothing under it. The rule stays the default until Antonio has seen the comparison.

Decision: as described, under the same rule, 2026-12-26.
Row: ADR 1112

## Results

All on the CI pack with the sections of the rate-shock gate on (RFC 0626), by `clearing_report` and `policy_shock_ci`.

The steady state of a calibration, where the stock-flow rule rests, clears at its own prices: one trial a month for five years on the toy world of `zoo_clearing`. So the two modes share their long run and differ on the way.

Twenty years without a shock, ensemble members 0, 3, 22 and 29 (the last three swung before RFC 0626), means over the four. Standard deviation in percent of the twelve-month change:

| | Prices, years 3 to 10: rule | clearing | Prices, years 11 to 20: rule | clearing | Output, years 11 to 20: rule | clearing |
|---|---|---|---|---|---|---|
| United States | 0.86 | 0.52 | 0.35 | 0.16 | 0.26 | 0.10 |
| Germany | 1.23 | 0.27 | 0.48 | 0.18 | 0.33 | 0.09 |
| Japan | 1.06 | 0.36 | 0.98 | 0.21 | 0.58 | 0.11 |
| United Kingdom | 0.70 | 0.30 | 0.46 | 0.18 | 0.52 | 0.07 |

All eight runs finish. The widest inflation of any country over a year is 4.9 to 9.9% under the rule and 4.3 to 5.3% with clearing prices. With no shock, whatever moves after the first years is made by the model itself, and most of that is the rule's.

The same four runs again on 5a7c336f with the fixes of #1869, on 2026-12-26, after RFCs 0630 to 0636 steadied both modes:

| | Prices, years 3 to 10: rule | clearing | Prices, years 11 to 20: rule | clearing | Output, years 11 to 20: rule | clearing |
|---|---|---|---|---|---|---|
| United States | 0.06 | 0.04 | 0.10 | 0.09 | 0.10 | 0.09 |
| Germany | 0.10 | 0.04 | 0.12 | 0.09 | 0.11 | 0.07 |
| Japan | 0.32 | 0.09 | 0.36 | 0.14 | 0.24 | 0.11 |
| United Kingdom | 0.16 | 0.05 | 0.21 | 0.10 | 0.20 | 0.06 |

The widest inflation of any country over a year is 2.8 to 3.3% under the rule and 2.4 to 2.7% with clearing prices. Every month's search ends within the tolerance. In the first comparison 36 of member 29's 240 months did not; member 29 gives the same figures with and without the fixes. The rate-shock table that follows is from before these fixes.

A policy rate one point higher in the United States, members 0 to 7 of the P5a gate (the gate itself asks for 32), means:

| | Rule | Clearing | Asked |
|---|---|---|---|
| Output lowest, months after | 7 | 4 | 6 to 30 |
| Depth of the fall | 1.12% | 0.55% | 0.1 to 3% |
| Prices after a month | -0.09% | -0.46% | |
| Prices lowest | -0.82%, month 9 | -0.61%, month 3 | |
| Prices, mean of months 24 to 48 | -0.11% | -0.07% | below 0 |

With banks on (the P5b gate, the same members) the response has the same shape: output is lowest after 8 months under the rule and 4 with clearing prices. Prices stay below in months 24 to 48 with clearing prices (-0.04%) and just miss it under the rule (0.00%). Real credit does not fall under either (0.00% and +0.06%), so what holds it up is not the price rule (#217).

Clearing prices jump in the month of the shock and output turns after four months. In the data prices hardly move in the first year and output falls for one to two (Christiano, Eichenbaum and Evans 2005; the gate's windows, ADR 0619). The rule has the slower response, and overshoots.

The search takes 10 to 22 trials a month on average. It ends within the tolerance in every month but 36 of member 29's 240, where 60 trials leave a wider gap, and a market is at the clip of its price 37 to 79 times in 240 months of 11,366 markets. A run takes 6 to 11 times as long.

So the rule stays the default on the evidence as well, and the comparison names its weakness: the swings it makes of its own.

### Again on 2026-12-27

RFCs 0641 to 0645 stopped the runaway prices, so everything was taken again on 9d66d7d0, before RFC 0646.

| | Prices, years 3 to 10: rule | clearing | Prices, years 11 to 20: rule | clearing | Output, years 11 to 20: rule | clearing |
|---|---|---|---|---|---|---|
| United States | 0.05 | 0.05 | 0.07 | 0.10 | 0.08 | 0.08 |
| Germany | 0.08 | 0.05 | 0.08 | 0.10 | 0.07 | 0.07 |
| Japan | 0.13 | 0.11 | 0.15 | 0.13 | 0.11 | 0.12 |
| United Kingdom | 0.10 | 0.09 | 0.10 | 0.12 | 0.07 | 0.07 |

The two modes are now equally calm: the swings that the rule made of its own are gone. The widest inflation of any country over a year is 2.5 to 3.0% under the rule and 2.3 to 2.7% with clearing prices. Every month's search ends within the tolerance, in 6 to 8 trials on average, and a run takes 5 to 7 times as long.

The rate-shock score, a policy rate one point higher in the United States, all 32 members. Means against no rise:

| | Without banks: rule | clearing | With banks: rule | clearing | Asked |
|---|---|---|---|---|---|
| Output lowest, months after | 22 | 20 | 22 | 20 | 6 to 30 |
| Depth of the fall | 0.20% | 0.24% | 0.21% | 0.23% | 0.1 to 3% |
| Prices after a month | -0.10% | -0.12% | -0.10% | -0.23% | |
| Prices lowest | -0.18% | -0.25% | -0.23% | -0.28% | |
| Prices, mean of months 24 to 48 | -0.13% | -0.09% | -0.14% | -0.08% | below 0 |
| Real credit, mean of months 12 to 36 | | | -0.33% | -0.14% | below 0 |
| Household purchases, mean of months 6 to 24 | +0.04% | +0.10% | -0.03% | +0.07% | below 0 with banks |
| Members that finish | 32 | 32 | 32 | 32 | 32 |

Both modes meet every criterion of both gates. They part on two points. With banks, households buy less after a rate rise under the rule, in 20 of 32 members, and more with clearing prices in all of them; the household comparison of gate P5b (RFC 0640 D3) asks for less. And with banks prices fall twice as far in the first month with clearing prices, where the data show almost no move in the first year.

So the rule stays the default, now with its weakness of the first comparison gone: it makes no larger swings of its own, it answers a rate rise more as the data do, and a run takes a fifth to a seventh of the time.

## Tests

1. A world at rest stays at rest: the opening prices of a calibrated world clear in one trial.
2. After a search every market is within the tolerance or at its bound, at any number of threads the same bits.
3. The switch survives a snapshot, and is refused beside what it excludes.
4. The comparison (`clearing_report`, `policy_shock_ci` with `POLICY_SHOCK_PRICES=clearing`), report-only.

## Spec changes

- 8.2, 14, 17.2 (S01), 22; trade SPEC (deviations, Clearing prices), SWITCHES.
