# RFC 0704. Lenders pay for a peg's deficits

Status: accepted
Date: 2026-12-30
Design sections: 9.2, 9.5, 17
Release: 1.0, P8 (#1981)
Research: the papers named below

## Summary

A central bank that pegs its currency pays for every deficit of its country from its reserves (RFC 0454), and those stay as they are while the economy grows. So every peg of a country with a lasting deficit ends, and when it does up to 12 of 100 workers lose their jobs within a month. In the runs with every finished section on, the lowest employment of any country is always that of a peg that gave way: Bulgaria's in year 5, Lithuania's in year 6, Estonia's in year 8, Croatia's in year 9. In the record all four held. Lenders abroad paid for their deficits, which were much larger, and reserves grew with the economy. This RFC has the model do the same.

## What the record says

Who paid. In four countries with a peg or a currency board more came in from abroad than the current account needed, and reserves took the rest (von Hagen and Siedschlag 2008, tables 4A and 4B; percent of output a year):

| | Deficit 2000-03 | Money from abroad | Deficit 2004-06 | Money from abroad |
|---|---|---|---|---|
| Bulgaria | 4.7 | 10.6 | 11.5 | 19.5 |
| Estonia | 8.8 | 9.9 | 12.4 | 14.0 |
| Latvia | 8.4 | 9.6 | 15.9 | 20.1 |
| Lithuania | 5.6 | 7.9 | 8.5 | 9.7 |

Croatia ran a deficit in every year from 2000 to 2007 and its reserves rose in every one (Vukšić 2010, table 3). In 58 developing countries, 1978 to 1995, 53% of the money from abroad paid for deficits and 34% went into reserves (Bosworth and Collins 1999, table 1).

What reserves follow. In 134 countries, 1980 to 2004, the logarithm of reserves over output depends on trade, money and openness over output, and a peg adds 0.095 (0.077), so nothing certain (Obstfeld, Shambaugh and Taylor 2010, table 1). Reserves of the rich countries stayed near 4% of output from 1990. A country that grows and otherwise stays as it is keeps its share.

When lenders stop. In 70 countries, 1970 to 2011, the risk of an external crisis rises steeply where a country owes more than half a year's output, net: 49% with that variable alone, 53% beside others (Catão and Milesi-Ferretti 2014, section IV.C and table 4). On average countries owed about 50% when a crisis began before 2007 and near 70% after.

## Decisions

### D1. Who pays for the deficit of a country that pegs?

Options:

- A. The bank keeps its reserves at the share of output that they had at the opening. What is over goes first, lenders pay for the rest, and where the economy has grown the bank buys reserves with its own currency. All that comes in from abroad goes into the reserves, as now. Once lenders hold P347 = 0.5 of a year's output of the currency, they take no more, and the reserves pay until they are gone and the peg falls, as in RFC 0454.
- B. Reserves grow with output and pay for every deficit. A deficit of 1% of output a year still ends a peg that starts with 9% in about nine years.
- C. As A without a limit. No peg would ever fall, and the currency crises of 9.12 need some that do.
- D. As now.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30, behind `section.lent_deficits`, off by default until the P5a gate is through.
Row: ADR 1277

## What this leaves open

- What a country owed in 2000 isn't in the pack, so P347 counts from the opening. Lenders ask for no interest on what they hold.
- China took in more than any rule on shares gives (Obstfeld, Shambaugh and Taylor 2010). Here its surpluses go into its reserves, as they did.

## Results

On the CI pack with every finished section on, member 0, seed 106, the four pegs that used to give way hold for 40 years. What lenders hold peaks at 20% of a year's output in Bulgaria in year 11 and at 11% in Croatia in year 10, and falls again as exports recover.

The test of every part over 40 years (`every_part_together`), with the limits that it had before this RFC. The lowest months are now those of a slow recovery under a peg and not of one that gives way:

| Seeds | Runs | Pass | World's workers with a job, least | Any country, least | China's prices off target, most, points a year |
|---|---|---|---|---|---|
| Limit | | | 90% | 72.5% | 2.3 |
| 0 and 1, the defaults | 2 | 2 | 91.2% | 79.0% (Bulgaria, year 6); 77.7% before | 1.49 |
| 101 to 108, seen before | 16 | 16 | 90.4% | 75.9% (Bulgaria, year 27); 72.9% before | 1.51 |
| 301 to 308, seen in RFC 0703 | 16 | 16 | 90.3%; 91.0% before | 77.7% (Bulgaria, year 6); 72.7% before | 1.74 |
| 401 to 408, unseen, run once | 16 | 14 | 91.0% | 76.3% (Bulgaria, year 27) | 1.55 |

The two misses are both members of seed 402, in year 19: a pandemic takes 12.4% of the world's hours of that year, and output falls by 6.1% where the test allows the 3.1% of 2020. The same pandemic gives 6.0 and 6.1% without this RFC. No other line of the test is missed.

The room in the world's workers gets smaller by 0.3 points: in member 0, seed 304, China's peg to the dollar now holds through a slump in years 20 to 27, where it used to give way in year 21, and China has a quarter of the world's workers.

Bulgaria goes through a slow swing: its trade balance moves from +2% of output in year 16 to -3% in year 25 and +5% in year 35, because pay adjusts slowly and its bank can't answer. The Baltic states ran deficits of 8 to 16% of output in 2004 to 2006.

No stored result moves.

**Runs to 2150** (31 December, #2027). `the_run_to_2150` had no lenders. Since inflation follows what people buy (RFC 0709) it missed one of its limits: China's prices rose by 0.45 and 0.69 points a year more than their target from 2100 to 2150, where 0.5 is allowed. China's reserves are those of 2000 while its economy grows for 130 years, they run out in the 2130s, its currency falls by 15 to 30% (log), and prices follow. That is what this RFC mends, so the run now has the section on, with its limits as they were:

| Member | China's prices | The most of the other five | Per worker, % a year | With work |
|---|---|---|---|---|
| Limit | 0.5 | 0.5; the United States 0.3 | within 0.3 of P323 | 80% |
| 0 | +0.05 | +0.15, Japan | 1.90 | 98.4% |
| 1 | -0.22 | +0.29, United Kingdom | 1.88 | 95.1% |
| 2, run once | +0.18 | +0.25, Japan | 1.98 | 99.9% |
| 3, run once | +0.10 | +0.24, Japan | 1.82 | 95.5% |

## Spec changes

- `spec/09` 9.5, `spec/17` P347, `specs/money/SPEC.md`, `specs/SWITCHES.md`, ADR 1277.

## Sources

- von Hagen and Siedschlag (2008), Managing capital flows: experiences from Central and Eastern Europe, ADB Institute discussion paper 103.
- Vukšić (2010), Unrecorded capital flows and accumulation of foreign assets: the case of Croatia, Financial Theory and Practice 34 (1).
- Bosworth and Collins (1999), Capital flows to developing economies: implications for saving and investment, Brookings Papers on Economic Activity 1999:1.
- Obstfeld, Shambaugh and Taylor (2010), Financial stability, the trilemma, and international reserves, American Economic Journal: Macroeconomics 2 (2).
- Catão and Milesi-Ferretti (2014), External liabilities and crises, Journal of International Economics 94 (1).
