# RFC 0694. Exchange rates that follow lasting changes in prices, and transfers that fade

Status: accepted
Date: 2026-12-30
Design sections: 9.2, 9.5, 17; ADRs 0100, 0822, 1125
Release: 1.0, P8 (#1987)
Research: the papers named below; the record of current accounts in the pack

## Summary

With sectors that grow at their own speeds (RFC 0693) prices drift from their targets for a century, and in one member of two they fall for good from 2105 on (RFC 0693, result 4). Two rules that suit a decade cause it. A currency is expected back at the relative prices of 2000, however long those have moved. And each country gets or pays the same part of its income from abroad as in 2000, for ever. This RFC adds a section for each: a parity that is the average of a currency's own past real rates, and transfers that fade as current accounts did from 2000 to 2024. Both are off by default until the P5a verdict.

## What goes wrong

On the CI pack with every section of growth, the rate-rise sections and banks:

- China's prices end up to 3 points a year below their target. Its goods get cheaper than in 2000 for good, since industry gains most, and a currency held to the parity of 2000 is then too dear. China imports more than it sells, its households' money leaves (0.54 logs less in 50 years beside their income), and prices follow.
- Malta received 11.9% of its income from abroad in 2000, more than any other area. At a fixed rate that money raises its prices, its income counts for more in dollars, and so it receives more dollars. After 100 years its prices stand at 78 times those of 2000 and after 120 at 665 times. Its central bank takes in what comes: 0.07 of what all households of the United States hold after 100 years, 1.4 times it after 125. The dollars leave the United States, its prices fall 8% a year, and its rate is at zero.

## Decisions

### D1. What does a currency go back to?

The expected rate goes half the way to purchasing power in P272 = 36 months (ADR 1125). The question is what counts as purchasing power once relative prices have moved for good.

Forecasts that go back to the mean of a window of past real rates beat no change for seven of nine currencies with 15 years of past, and for eight with 20. With ten years they do less well, and "at least 15-20 years represents a good choice" (Ca' Zorzi, Muck and Rubaszek 2016). For ten advanced economies from 1975 to 2018 such a mean also beats models of what a current account can bear (Ca' Zorzi and others 2022). Productivity explains 43% of the real rate of sterling against the dollar from 1820 to 2001, and with it the half-life of a deviation falls from 6.8 years to 3.2 (Lothian and Taylor 2008), so parity does move, and slowly beside the return to it.

Options:

- A. The average of the currency's own past real rates, in logs, with weights that fall with age. A mean over 20 years is on average 10 years old, and so are these weights: parity goes 1/120 of the way to the real rate each month (P333). It needs no history, which the model doesn't have before 2000, and one number per currency.
- B. The mean of a window of 20 years. The same with 240 numbers per currency, and a jump whenever a crisis leaves the window.
- C. Parity from each country's productivity by sector. It covers one cause of a lasting change. A peg that held for 20 years and a transfer that ended are others.
- D. Parity stays that of 2000.

Recommendation: A.

A deficit that lasts now moves a currency on, year after year, until trade answers. With D it moved the rate once, by the financiers' premium.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30.
Row: ADR 1257

### D2. How long do the imbalances of 2000 last?

The pack holds the current account over GDP of 32 areas for each year from 2000 to 2024. The part that is left, least squares through the origin over all areas and years:

| After | Left | Half-life, years | Leaving one area out |
|---|---|---|---|
| 1 year | 0.85 | 4.2 | 4.0 to 5.0 |
| 3 years | 0.67 | 5.2 | 4.9 to 5.8 |
| 5 years | 0.51 | 5.2 | 4.8 to 5.8 |
| 10 years | 0.25 | 5.0 | 4.6 to 5.7 |
| 24 years | 0.09 | 7.0 | 5.0 to 11.1 |

From 2000 itself the way was less even: nearly all of it was left in 2005, 60% in 2010 and 7% in 2015, as the boom before 2008 widened imbalances and its end closed them. Malta's went from a deficit of 11.9% to a surplus of 7.1%.

Options:

- A. They fade with a half-life of 60 months (P334), from the month the section goes on. The path of the record after 2024 fades with the same number, where ADR 0100 had taken ten years without a source.
- B. They fade with ten years, as ADR 0100 has it. The record's half-lives are shorter at every horizon up to 15 years, whichever area is left out.
- C. The path of the record from 2000 to 2024 (`Transfers::ObservedPath`). A run would read dates after its start, which ADR 0241 leaves to replays.
- D. They end once currencies are on, which then bring imbalances about by themselves. The economy of 2000 would open with a jump of up to 12% of a country's spending.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-30.
Row: ADR 1258

### When do they become defaults?

After the P5a verdict, since both move the currencies that its lines test. The test then is that every line still passes with both on.

## Tests

1 and 2 were written before they first ran. The limits of 4 and 5 are those that earlier RFCs set. Trial versions of both rules, with a parity of 10 years' half-life and the path of the record, had run to 2150 before the code was written:

1. Off, a run has the bits it had. A snapshot goes on as if the run had not stopped.
2. A currency that starts 2% dear keeps the part `(1/P333) / (1/P333 + 1 - 2^(-1/P272))` of it, within half a percent, and nothing with the parity of 2000. A deficit that lasts moves it on.
3. Transfers that have faded to half are those of half the ratios, to the unit. The record's half-life over five and over ten years is within a year of P334 whichever area is left out.
4. `half_a_century_of_sectors_apart` with both sections in both runs, its limits as RFC 0693 set them: 0.3 points a year for each currency that floats.
5. `the_run_to_2150` with sectors that grow apart, its limits as before: per worker within 0.3 points of P323, the United States' prices within 0.3 points a year of their target from 2100 to 2150, four in five workers with work.

A limit of 0.5 points for the other large economies in 5 was added after two runs of the finished sections had been seen, so it guards against a relapse and proves nothing. The currency of 2 first started 20% dear and kept 31.4% where 30.4% was due: the return of ADR 1125 works on the rate and not on its log. It starts 2% dear since.

## Results

1 to 3. Met (`moving_parity_and_fading_transfers_survive_a_snapshot`, `a_moving_parity_keeps_part_of_a_real_change`, `a_lasting_deficit_moves_a_moving_parity_on`, `transfers_fade_with_their_half_life`, `current_accounts_fade_as_transfers_do`; no stored result moves).

4. Met. Points a year over the last 20 of 50 years, beside the run in which sectors grow alike:

| Currency of | Before, seeds 0 and 1 | Now |
|---|---|---|
| United States | +0.09, +0.01 | -0.05, -0.02 |
| United Kingdom | -0.02, -0.02 | -0.12, -0.07 |
| Rest of the world | -0.10, -0.09 | -0.16, -0.11 |
| Japan | +0.34, +0.32 | +0.02, +0.06 |
| Euro area | -0.37, -0.35 | -0.15, -0.08 |

5. Met. From 2100 to 2150, points a year beside the target:

| | Per worker, % a year | With work, % | United States | Euro area | United Kingdom | Japan | China | Rest of the world |
|---|---|---|---|---|---|---|---|---|
| Member 0 | 1.75 | 98.8 | +0.09 | +0.08 | +0.18 | +0.20 | -0.17 | +0.12 |
| Member 1 | 1.79 | 93.3 | +0.10 | +0.14 | +0.27 | +0.11 | -0.17 | +0.16 |

   The euro area is Germany here.

Each rule mends its own part. In member 1 with a parity that moves (a trial with a half-life of 10 years) and the transfers of 2000 for ever, China misses by 0.3 points a year after 100 years instead of 3.0, and the United States' prices still fall from 2105 on. With the parity of 2000 and transfers that fade (a trial with the path of the record), the United States' rate stays near 5% for 140 years, and China's prices still fall short.

In the first 20 years prices run 1 to 2 points a year under the target in China and up to 1.2 in the United States, whose deficit of 3.8% shrinks. China's miss while its peg holds was larger before (3.3 in the trial after ten years).

## What it does not do

- Transfers still go by income, so a country at a fixed rate whose prices rise gets more until they have faded.
- A current account comes from trade and the financiers' positions. Nobody borrows abroad for long, and no debt is served (9.5).

## Spec changes

- `spec/09` 9.2 and 9.5, `spec/17` P333, P334 and S22, `specs/money/SPEC.md`, `specs/econ/SPEC.md` (Transfers), `specs/SWITCHES.md`, `specs/p8/PLAN.md`.

## Sources

- Ca' Zorzi, M., Muck, J. and Rubaszek, M. (2016). Real Exchange Rate Forecasting and PPP: This Time the Random Walk Loses. Open Economies Review 27; [Dallas Fed working paper 229](https://www.dallasfed.org/-/media/documents/research/international/wpapers/2015/0229.pdf).
- Ca' Zorzi, M. and others (2022). [The Reliability of Equilibrium Exchange Rate Models: A Forecasting Perspective](https://www.ijcb.org/sites/default/files/journal/v18n3/ijcb-v18n3-reliability-equilibrium-exchange-rate-models-forecasting-perspective.pdf). International Journal of Central Banking 18(3).
- Lothian, J. and Taylor, M. (2008). [Real Exchange Rates Over the Past Two Centuries](https://warwick.ac.uk/fac/soc/economics/research/workingpapers/2008/twerp_768.pdf). Warwick Economic Research Paper 768.
- World Bank, World Development Indicators, BN.CAB.XOKA.CD, as in the pack.
