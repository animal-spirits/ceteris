# RFC 0701. A peg follows its anchor in part

Status: accepted
Date: 2026-12-30
Design sections: 9.2, 17; ADRs 1060, 1257
Release: 1.0, P8 (#1997, #2004)
Research: the papers named below

## Summary

A pegged central bank takes its anchor's rate in full (ADR 1060). When American rates rise to 7% or 8%, China has them too, though its own rule asks for 2%. In member 0 of the CI pack its prices then fall, its reserves run out in year 22 and the peg breaks. After that the yuan gets dearer, since the market expects the parity of prices, and prices fall 3 points a year behind their target for five years. In the record a peg takes over about half of its anchor's rate, and a currency whose bank ran out of reserves does not start its float dearer. This RFC gives the pegged bank the part of its rate that the record leaves it, and has the market expect a cheaper currency once the reserves are gone.

## What the record says

How much of a change in the base country's rate a country takes over:

| Pegs | Coefficient | Observations |
|---|---|---|
| With an open capital account, 1973 to 2011 (Klein and Shambaugh 2013, table 3) | 0.68 (0.08) | 435 |
| In between, the same | 0.54 (0.06) | 439 |
| With a closed one, the same | 0.25 (0.07) | 530 |
| All three, weighted by observations | 0.47 | 1,404 |
| After Bretton Woods (Obstfeld, Shambaugh and Taylor 2005, table 1) | 0.46 | 748 |
| With capital controls, three eras (the same, table 2b) | 0.36 | 739 |
| Without them, the same | 0.61 | 613 |

China kept its rate to 8.28 yuan a dollar from 1997 to 2005, and the influence of American rates on its own was "quite weak" (Cheung, Tam and Yiu 2006). It did not run out of reserves: from 2004 to 2006 it bought about 10% of its output in foreign money a year (Goldstein and Lardy 2007).

## Decisions

### D1. What rate does a pegged bank set?

Options:

- A. P342 = 0.47 of its anchor's, and the rest as the rule on which it would float, moved as slowly as a floating bank's (P269). How dear money is there (RFC 0624) is then measured from its own rule and its own neutral rate, and a surprise by the anchor counts for the same part. One share for all pegs.
- B. A share for each country by how open its capital account is. The Chinn-Ito index would tell, and it is "all rights reserved", so the pack can't ship it.
- C. The anchor's in full, as now. No group of pegs in the record does that.

Recommendation: A, and B once a measure with a licence is found (#2004).

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30, behind `section.own_rates`, off by default until the P5a gate is through.
Row: ADR 1272

### D2. What does the market expect of a currency whose bank ran out of reserves?

Today it expects the average of past real rates (ADR 1257). In member 0 China's prices fall short of the dollar's for 20 years while the rate stands still, so at the break the market expects the yuan 8% dearer. Its trade deficit is by then 3% of output.

Kamin (1988) follows 107 devaluations by 15% or more of 1953 to 1983. In the year before them the trade deficit was 3.1% of output and reserves were leaving. In the year itself the price of a dollar over a country's own prices was 11% higher than in the year before, in logs, by the mean of 72, while in all countries together it fell by 4%, since prices rose everywhere. Beside the others the currency was so 15% cheaper, and it stayed 14 to 17% cheaper for the three years that the study follows. By medians it is 14% in the first year.

Options:

- A. When a bank runs out of reserves, the market expects its currency at P344 = 0.15 in logs below the rate it held, and that rate counts as parity from then on. After that the average of past real rates goes on from there.
- B. Each month that the bank holds the peg, the parity moves by the premium that financiers would have asked for what the bank bought or sold. Tried: the bank had bought before it sold, so the two nearly cancel, and the yuan still started its float dearer.
- C. A fall by what trade needs to close the deficit. For decades that is 4% for China by P341. For the first years it would be 20 to 27% by the record's answer of trade after one to three years (Boehm, Levchenko and Pandalai-Nayar 2023), and the value would hang on which year is meant.
- D. Nothing, as now. China's prices then do the work, 2 to 3 points a year below their target for ten years.

Recommendation: A, under `section.moving_parity`.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30.
Row: ADR 1273

## Results

`every_part_together` on the CI pack with the rules of RFCs 0699 to 0702, 40 years. The limits are those of RFC 0698 and did not change.

| | Limit | Before, seeds 101 to 108 | Seeds 0 and 1 | Seeds 101 to 108 | Seeds 201 to 208 |
|---|---|---|---|---|---|
| Runs | | 16 | 2 | 16 | 16 |
| Runs that miss a limit | 0 | 4 | 0 | 0 | 0 |
| Largest miss of a price target over ten years | 2.3 | 2.70, China | 1.54, China | 1.62, China | 1.64, China |
| Least of the world's workers with work | 90% | 89.7% | 92.0% | 91.9% | 90.4% |
| Least in any country | 72.5% | 72.9%, Bulgaria | 77.9%, Bulgaria | 77.4%, Bulgaria | 77.6%, Bulgaria |
| Worst year of the world's output | -3.1% | -0.3% | -2.2% | -0.1% | -2.4% |

The repairs were chosen on seeds 0, 1 and 101 to 108. Seeds 201 to 208 ran once, after the last change.

With the first three rules and a pegged bank that sets part of its rate itself, 15 of the 16 runs of seeds 101 to 108 passed, and seed 0 missed by 0.01. What set the bad runs apart was the break of China's peg: of member 0's nine runs those in which the reserves lasted had no second fall of China's prices. That led to D2. Tried for the same runs and dropped, since the fall stayed:

- Banks that learn their neutral rate by the filter of ADR 0877. China's trend growth raises the rate that they aim at.
- People who come to expect a rate that has lasted (#2005).
- Exports that grow with the size of the exporter, as the wider range of goods of large economies suggests.

Bulgaria's least is a quarter of a year: its peg breaks in year 5, inputs from abroad get dearer at once, and its factories hire again three months later.

## What it does not do

- A rate that stays high for years hardly cools demand, so the United States of member 0 runs hot for 20 years at a rate of 8% (#2005).
- A pegged bank with an open capital account follows its anchor more than 0.47, and one with a closed account less. #2004 stays open for that.
- Reserves have no return of their own, and a bank that sets its own rate doesn't attract or lose money for it: the model has no flows between rates on a peg.

## Spec changes

- `spec/09` 9.2, `spec/17` P342 and P344, `specs/money/SPEC.md`, `specs/SWITCHES.md`, ADRs 1272 and 1273.

## Sources

- Cheung, Tam and Yiu (2006), Does the Chinese interest rate follow the US interest rate?, Hong Kong Institute for Monetary Research working paper 19/2006.
- Goldstein and Lardy (2007), China's exchange rate policy: an overview of some key issues, Peterson Institute for International Economics.
- Kamin (1988), Devaluation, external balance, and macroeconomic performance: a look at the numbers, Princeton Studies in International Finance 62.
- Klein and Shambaugh (2013), Rounding the corners of the policy trilemma: sources of monetary policy autonomy, IMES discussion paper 2013-E-14.
- Obstfeld, Shambaugh and Taylor (2005), The trilemma in history: tradeoffs among exchange rates, monetary policies, and capital mobility, Review of Economics and Statistics 87(3).
