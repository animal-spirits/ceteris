# RFC 0709. A country's price level is what its people bought

Status: accepted
Date: 2026-12-31
Design sections: 12.2, 9.2
Release: 1.0, P5a (#2015)
Research: none; a mistake in the code

## Summary

Each country's inflation follows a basket that nobody bought. The code takes what a country spent on a good in 2000, multiplies it with the price of the good and divides by the spending. That is an average of prices weighed by quantities only where every price of 2000 is 1. In a calibrated world a unit of services costs 0.26 in Bulgaria, 0.31 in China and 1.48 in Japan, and a unit of a traded good between 1 and 3. So services count for 16% of Bulgaria's price level, though they were 55% of its spending. Central banks, expected inflation, real pay, house prices and the currency's purchasing power all read this level.

## Decisions

### D1. What does a country's price level weigh?

Options:

- A. What was bought: spending over the base delivered price of each cell. The level is then what the base consumption costs, and a price that doubles raises it by the part of spending that went to the good. This is what spec 12.2 asks for, "weighted by base consumption", and what statistical offices do (Laspeyres).
- B. A, behind a switch that is off by default. Each part that keeps a price level would have to open after it, and the gates would go on reading the wrong one until it is on.
- C. As now.

Recommendation: A, without a switch, as ADR 1276 mended the rule for pay cuts.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-31.
Row: ADR 1278

## What this leaves open

- The world price index and the floor of the wage use spending as weights too. The calibration sets the level of prices by that index, and the reference model has the same floor, so both stay as they are.
- The basket stays that of 2000. Statistical offices renew theirs every few years.
- The basket is what the whole country bought for final use, public services and buildings included, as before.

## Results

CI pack, 2026-12-31. Limits as they were.

**One fall of a currency.** In a run for RFC 0705 Bulgaria's currency falls by 44% (log) when its peg ends. The old price level rises by 33% in the month after, the new one by 18%, and by 15 to 17% over the year. In five large devaluations consumer prices rose by 0.27 of the dollar within a year (Burstein, Eichenbaum and Rebelo 2005, table 1).

**The rate-rise tests, 32 members, both gates.** Every line is met before and after:

| Mean of the members | P5a before | P5a after | P5b before | P5b after |
|---|---|---|---|---|
| Month in which output is lowest (6 to 30) | 23 | 22 | 22 | 22 |
| Output at its lowest | -0.22% | -0.19% | -0.27% | -0.23% |
| Prices, as the test reads them | -0.13% | -0.16% | -0.21% | -0.24% |
| Currency on impact | +1.85% | +1.86% | +1.85% | +1.85% |

"Before" is main of 2026-12-30.

**Every part over 40 years (`every_part_together`).** The two default runs and both members on seeds 101, 102, 104 to 107 and 301 to 303, all seen before: all 20 runs pass.

| | Limit | Before, seeds 101 to 108 and 301 to 308 (RFC 0704) | After |
|---|---|---|---|
| World's workers with a job, least | 90% | 90.3% | 90.1% (member 0, seed 104, year 22) |
| Any country, least | 72.5% | 75.9% (Bulgaria) | 72.7% (Bulgaria, member 0, seed 104, year 28) |
| Prices off target over ten years, most, points a year | 2.3 | 1.74 (China) | 1.78 (China) |

The room in Bulgaria is thin. There a boom under the peg turns into a slump in which prices fall by 2 to 4% a year. The old price level showed almost no fall, because the services that got cheaper hardly counted. #2002 works on it.

**Stored results.** All 80 hashes of `tests/golden/p2-sections.txt` move: the fixture's runs with money, banks, people and the other sections on. The default run, the calibration and the runs of the CI pack keep theirs.

## Spec changes

- `spec/12` 12.2, `specs/econ/SPEC.md`, `specs/money/SPEC.md`, ADR 1278.

## Sources

- Burstein, Eichenbaum and Rebelo (2005), Large devaluations and the real exchange rate, Journal of Political Economy 113 (4).
