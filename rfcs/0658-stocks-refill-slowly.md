# RFC 0658. Stocks refill as slowly as in the aggregate record

Status: accepted
Date: 2026-12-27
Design sections: 7.3, 17.1 (P261); econ SPEC (Labour)
Release: 1.0, P5a (#1904)
Research: none of its own; the sources are read below

## Summary

With `section.output_target` on, enterprises plan to close 35% of the gap between their market's stock and its target in a quarter (P261, RFC 0621). In long runs that starts a stock cycle of four to five years that grows: in 9 of 32 members, one country's inflation swings more than in the record after some decades, against 1 without the section (#1904). P261 came from one study's later years. This RFC takes it from a survey of the literature instead.

## Decisions

### D1. How much of a gap of stock closes in a quarter?

What the sources say, as a share of the gap a quarter:

| Source | What | A quarter |
|---|---|---|
| Ramey and West (1999), survey | quarterly flexible-accelerator studies: the gap keeps 0.80 to 0.95 | 5% to 20% |
| Blinder (1981) | what such studies usually find | 10% to 20% |
| Feldstein and Auerbach (1976), in Coen-Pirani (2004) | durable goods, United States | under 6% |
| Coen-Pirani (2004) | durables 2% and nondurables 3% a month, 1967 to 1997 | 6% and 9% |
| Becker and Stanley (1992) | factories, wholesalers and shops, to 1981 | 9%, 14%, 28% |
| The same | 1981 to 1991 | 37%, 20%, 47% |
| Schuh (1996), in Coen-Pirani (2004) | single firms, 40% a month at the median | 78% |

Options:

- A. P261 = 12.5%, the middle of the survey's range. A market of the model is the sum of many firms, so the sums' speed is the one to use. Single firms close their gaps faster, but not at the same time, and sums of them look slow (Schuh 1996; Khan and Thomas 2004 get 15% from firms of which 27% adjust fully in a quarter).
- B. Keep 35%. It is the mean of three estimates for ten years, and outside what the survey reports.
- C. A speed for each good. The sources give no figures by the model's goods.

Recommendation: A. Ramey and West conclude that there is little evidence that the return to the target "takes place rapidly".

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27.
Row: ADR 1178

The question came up because the runs swing, and slower refills were seen to calm one member (at 10%) before the literature was read. The value is the survey's and was fixed before any run with it.

### D2. Does the section go on by default now?

The first criterion below is missed: with P261 = 12.5% members 7, 11 and 15 still swing (Results). What they share is a fast wage. All nine members that swung at 35% draw a wage speed (P39) of 0.08 a month or more, and the estimates that P39 cites come to 0.01 to 0.05 a month in this rule (`docs/research/c4-settled-horizon-2026-12-09.md`). P39's prior goes up to 0.15 until the E2 search sets it.

Options:

- A. The section stays off until P39 is fitted (ADR 0512), then this RFC's criteria are run again on the fitted draws.
- B. Narrow P39's prior to 0.01 to 0.05 now and switch the section on. That redraws the members on which the gates of P3 and P5 are scored.
- C. Switch it on as it is. It would put cycles into 3 or more of 32 members.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-28.
Row: none; `specs/SWITCHES.md` carries it.

## Pass criteria

Fixed before the first run with the new value. CI pack, `section.output_target` on, with the sections of the P5b gate.

1. Over 100 years, no member of 32 swings more than the record (RFC 0648 D1) that does not do so without the section.
2. The rate-shock score of the P5b gate meets every criterion.
3. No stored result moves.

## Results

Measured 27 and 28 December 2026 on the CI pack, at main 2ae2da84 (before RFC 0656 had banks without capital lend less), with `swings_report`: 100 years, the sections of the P5b gate and `section.output_target`. The figures are the largest standard deviation of yearly inflation in a decade, in points, where it passes the record; "calm" means it never does.

| Member | P39 | P261 = 35% | P261 = 12.5% | 12.5%, P39 drawn from 0.01 to 0.05 |
|---|---|---|---|---|
| 3 | 0.081 | Japan 3.00 | calm | calm |
| 7 | 0.134 | Japan 1.10 | Japan 1.09 | calm |
| 11 | 0.118 | Japan 3.38 | Japan 3.39 | calm |
| 15 | 0.112 | Japan 2.65 | Japan 2.63 | calm |
| 25, 26, 29 | 0.096, 0.129, 0.149 | Japan 1.64, 1.93, 3.21 | not run | calm |
| 9, 22 | 0.125, 0.111 | Germany 1.00, 1.08 | not run | calm |

1. Missed: members 7, 11 and 15 swing as before. The run stopped there. With wages as slow as the estimates have them, all nine are calm.
2. Met: all eight criteria, 32 of 32 members. Output bottoms 24 months after a rise of the policy rate, 0.43% down, prices are 0.27% lower in the third and fourth years, credit is 0.13% lower, and households buy 0.06% less (in 24 members of 32).
3. Met: the section is off by default, and the tests of the default runs do not change.

Holding what enterprises pay out steady in bad years was tried first and makes the swings larger (member 3 up to 1.45 points where it had 0.53 over the first 30 years; member 11 up to 4.2). It is dropped.

## Known limits

- Many estimates of slow speeds are thought to be too low: markups that move the target (Coen-Pirani 2004) and sums of unlike firms both make them so. The range stays wide, 5% to 35%.

## Spec changes

- 7.3, 17.1 and econ SPEC: P261 = 0.125.

## Tests

`output_target.rs`: a quarter closes P261 of a gap.

## References

- Becker, D. M. and S. Stanley (1992). Evidence of improved inventory control. Federal Reserve Bank of Richmond, Economic Review, January/February.
- Blinder, A. (1981). Retail inventory behavior and business fluctuations. Brookings Papers on Economic Activity 1981(2).
- Coen-Pirani, D. (2004). Markups, aggregation, and inventory adjustment. American Economic Review 94(5). Read in an author's copy.
- Feldstein, M. and A. Auerbach (1976). Not read; quoted from Coen-Pirani (2004).
- Khan, A. and J. Thomas (2004). Inventories and the business cycle: an equilibrium analysis of (S,s) policies. Federal Reserve Bank of Philadelphia Working Paper 04-11.
- Ramey, V. and K. West (1999). Inventories. Handbook of Macroeconomics 1B, chapter 13. Read in an author's copy.
- Schuh, S. (1996). Not read; quoted from Coen-Pirani (2004) and Ramey and West (1999).
