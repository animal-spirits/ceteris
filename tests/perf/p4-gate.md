# P4 gate report (specs/p4/PLAN.md, Branch H)

**Open: the first item was missed on both its runs. The second is with the mends of RFC 0674, and RFC 0676 mends one more fault it showed.** The other items have not run.

| Item | Asked | Measured | Commit | Met |
|---|---|---|---|---|
| 1, births | Births per woman of 2010 within 0.3 of the United Nations' for 90% of people (ADRs 0335, 0610) | Full pack, incomes held, nobody moves: 79.9%; 77.7% in the first run | 3a301c94 | no |
| 1, lives | Life expectancy of 2010 within 1.5 years for 90% of people | The same run: 80.6%, on average 0.2 years too short by people; 65.7% in the first | 3a301c94 | no |
| 1, people | The world's people within 3% | The same run: 0.46% too few | 3a301c94 | yes |
| 1, cities | The share of people in cities | needs a table of settlement classes | | |
| 21.2 | People conserved over 100 years on the full pack | not measured | | |
| 19.2 | The tick within its budgets with the population on | not measured | | |
| ADR 0257 | The literature benchmark on the P4 pack | not measured | | |

The run took the full pack of 2000 built at 6b9f23fe, which was not calibrated, on a Mac on 28 December 2026
(`p4_report.rs`). Two faults account for part of the misses: every country counted as equally rich, which made
the lives of poor countries grow by one to two years too much, and very small families stayed as small as in 2000.
