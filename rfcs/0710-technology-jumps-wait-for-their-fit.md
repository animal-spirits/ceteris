# RFC 0710. Technology jumps wait for their fit

Status: accepted
Date: 2026-12-31
Design sections: 7.5, 21.1; ADR 0242
Release: 1.0, from P8 to P9 (#220)
Research: two studies of American industries, named below

## Summary

ADR 0242 (D6) has part of the growth of what workers can make arrive in jumps by sector, with a fat tail, and asks that how often, how large and how much of it be fitted to industry accounts since 1970. P8's plan lists the jumps and P9's lists the fits of all hazards (B3). Nothing in the P8 gate needs them. This RFC moves them to P9, beside their fit, and says what the fit needs. P8's growth stays smooth: P323 for the world, the catch-up of countries, and sectors at their own speeds.

## What the record holds

American productivity comes in waves. Contributions to the growth of all factors' productivity, percent a year (Eldridge et al. 2020, table 11.7):

| | 1947 to 1963 | 1963 to 1973 | 1973 to 1995 | 1995 to 2000 | 2000 to 2007 | 2007 to 2016 |
|---|---|---|---|---|---|---|
| Whole economy | 1.18 | 1.31 | 0.15 | 0.92 | 0.57 | 0.10 |
| Factories | 0.39 | 0.56 | 0.17 | 0.52 | 0.46 | -0.07 |
| Trade | 0.23 | 0.25 | 0.16 | 0.48 | 0.08 | -0.01 |

About two thirds of the slow swings of the whole belong to single sectors (Foerster, Hornstein, Sarte and Watson 2022). So the idea of D6 holds. But the same study counts eight independent observations of such swings in 69 years and calls it a small-sample problem. A jump process has four figures a sector: how often, the size, the tail, and how long a jump takes to spread. Eight observations can't tell them apart, and the table's six even less.

## Decision

### D1. When are the jumps built?

- A. In P9, with their fit (B3). It takes the yearly accounts of 63 American industries from 1947 on (BEA and BLS) and those of other countries (EU KLEMS), so that hundreds of industry decades carry what one economy can't.
- B. Now, at figures picked by hand. The run to 2010 of the P8 gate would then miss the record by the luck of its draws, some 0.5% a year by the spread of the table above, with nothing gained that a gate tests. And the world's growth already comes with its own uncertainty: P323's range is that of a mean over many decades, waves included (Muller, Stock and Watson 2022).
- C. Never. Then no run has a boom like that of 1995 to 2004, and runs are too much alike for the hindcast, which scores how wide they spread.

Recommendation: A. What decides it in P9 is the score of the hindcast with jumps and without, as ADR 0113 has it for every such choice.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-31.
Row: ADR 1286

## Spec changes

- `spec/07` 7.5, `specs/p8/PLAN.md`, `specs/p9/PLAN.md`, ADR 1286. ADR 0242 stands but for the phase of D6.

## Sources

- Eldridge, Garner, Howells, Moyer, Russell, Samuels, Strassner and Wasshausen (2020), Toward a BEA-BLS integrated industry-level production account for 1947-2016.
- Foerster, Hornstein, Sarte and Watson (2022), Aggregate implications of changing sectoral trends, Journal of Political Economy 130 (12).
- Muller, Stock and Watson (2022), as read for RFC 0681.
