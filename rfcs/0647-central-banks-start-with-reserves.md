# RFC 0647. Central banks start with reserves

Status: accepted
Date: 2026-12-27
Design sections: 9.2, 9.5, 17.1
Release: 1.0, P5a (#1894, #1848)
Research: none; one published study gives the starting level

## Summary

A peg is defended from its central bank's reserves (RFC 0454). No pack run gives a central bank any, so a peg falls for good in the first month in which its currency is sold on balance. On the CI pack China's falls in month 1, and those of Cyprus, Croatia, the three Baltic states and Slovenia within a year. Each of these countries then sets its own interest rate, where it should take the dollar's or the euro's. In member 29 of the rate-shock ensemble that starts a cycle of about five years in China which does not die down (#1848).

This RFC gives every central bank but the numeraire's reserves of 9.4% of a year's output at the start.

## Decisions

### D1. How much?

Options:

- A. 9.4% of a year's output (P280): total reserves less gold over GDP, the mean of 34 middle-income countries over 1975 to 2003 (Jeanne and Rancière 2006, Section IV.A). Later each currency's own reserves of December 1999.
- B. Each currency's own reserves now. The World Bank's Global Economic Monitor, which the pack build already fetches, has them. It needs a new column and a new cut of both packs, which only the owner's machine can make. #1894 keeps this open.
- C. A multiple of imports or of short-term external debt. Rules of three months of imports and one year of debt say what countries should hold, and the pack has no external debt.
- D. A peg that never falls. It takes from the model the currency crises that 9.2 asks for.

Recommendation: A, with B at the next pack build.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27.
Row: ADR 1146

### D2. Who gets them, and when?

Options:

- A. Every central bank but the numeraire's, once, when `section.monetary` and `section.fx` are both on. Floats held reserves too, and one that is moved to a peg later then has something to defend it with. The numeraire's mint issues them before the first tick, as RFC 0454 has it, so no account in any country pays for them.
- B. Pegs only.

Recommendation: A. A float's reserves are never traded, so B gives the same run until a regime changes.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27.
Row: ADR 1147

## Pass criteria

On the CI pack, in the sections of the rate-shock gate. Eight members were run with reserves put in by hand before these were written, and informed 1 and 4; 2 and 3 had not been run.

1. Without a shock and with banks, China's, Denmark's and Greece's pegs last twenty years in all 32 members.
2. The rate-shock score with 32 members meets every criterion, without banks and with them.
3. The same 32 members last twenty years with banks, and the middle member's standard deviation of yearly inflation is no higher than before in any of the five countries of `swings_report`.
4. In member 29 the standard deviation of China's yearly inflation in the second decade is below 0.5 points, from 2.4.
5. No stored result moves, and the sector matrices close.

## Results

CI pack, 27 December 2026.

1. **Met.** China's, Denmark's and Greece's pegs last twenty years in all 32 members, and so do Croatia's, Cyprus's, Latvia's, Lithuania's and Malta's. Before, China's and Cyprus's fell in month 1 in each of the four members looked at (0, 3, 9 and 29).
2. **Met.** Means over the 32 members:

| | Output, months 6 to 24 | Prices, months 24 to 48 | Dollar on impact | Credit | Household purchases, months 6 to 24 |
| --- | --- | --- | --- | --- | --- |
| Without banks | -0.090%, from -0.096% | -0.123%, from -0.126% | +1.85%, from +1.96% | | +0.03%, from +0.04% |
| With banks | -0.106%, from -0.112% | -0.136%, from -0.135% | +1.85%, from +1.96% | -0.350%, from -0.331% | -0.04%, from -0.03% |

3. **Met.** All 32 last. Standard deviation of yearly inflation, middle and highest member, in points:

| | Before | With reserves |
| --- | --- | --- |
| United States | 0.08, 0.15 | 0.08, 0.17 |
| Germany | 0.07, 0.16 | 0.06, 0.10 |
| Japan | 0.10, 0.59 | 0.09, 0.33 |
| United Kingdom | 0.06, 0.18 | 0.06, 0.17 |
| Sweden | 0.06, 0.17 | 0.05, 0.08 |

4. **Met.** 0.18 points, from 2.41.
5. **Met** (goldens of `ceteris-econ`, `pack_matrices_close_every_tick`). The three sections are off by default.

## Known limits

- Bulgaria's peg falls in months 96 to 109 in every member, where in the record its currency board lasted. Its output falls by about a third in ten years without any shock, as the growth of the years before 2000 carries on (P153), and foreigners sell its currency. Its own reserves may be larger than P280 (#1894). Estonia's falls in members 9, 12 and 22 and Slovenia's in member 22.
- A bank does nothing else for its peg: its rate stays the anchor's however few reserves are left (ADR 1060).
- One share for all, until the pack carries each currency's own.

## Tests

1. `central_banks_start_with_reserves`: D1 and D2, in whichever order the sections open, and once.
2. `a_peg_holds_on_its_first_reserves`: a peg whose currency is sold for a hundredth of a year's output holds, falls when its reserves are taken away first, and the matrices close every month.
3. `when_pegs_fall` in `member_report.rs` prints the month in which each peg of 2000 falls. It is run by hand, on the full pack too.

## Spec changes

- 9.2 and 9.5, the register (P280) and `specs/money/SPEC.md`.

## References

- Jeanne, O. and Rancière, R. (2006), The optimal level of international reserves for emerging market countries: formulas and applications, IMF Working Paper 06/229.
- RFC 0454 (reserves in the ledger, a peg's defence), RFC 0473 (regimes of 2000).
