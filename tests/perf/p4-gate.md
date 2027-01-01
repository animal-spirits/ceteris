# P4 gate report (specs/p4/PLAN.md, Branch H)

**Open: the first item is missed on births and on lives, met on people, with the mends of RFCs 0674 and 0676 in.** The other items have not run.

| Item | Asked | Measured | Commit | Met |
|---|---|---|---|---|
| 1, births | Births per woman of 2010 within 0.3 of the United Nations' for 90% of people (ADRs 0335, 0610) | Full pack, incomes held, nobody moves: 79.9%; 79.9% and 77.7% in the runs before | dea811a6 | no |
| 1, lives | Life expectancy of 2010 within 1.5 years for 90% of people | The same run: 85.3%, on average 0.5 years too short by people; 80.6% and 65.7% in the runs before | dea811a6 | no |
| 1, people | The world's people within 3% | The same run: 0.54% too few | dea811a6 | yes |
| 1, cities | The share of people in cities and towns within 3 points of WUP 2025's, 76.3% in 2000 and 78.2% in 2010 (ADR 0611) | not measured; `p4_report.rs` prints it on a pack with `econ_settlement` | | |
| 21.2 | People conserved over 100 years on the full pack | 1,200 months end without a person lost or gained, checked every month | 9ce8e48d | yes |
| 19.2 | The tick within its budgets with the population on | Full pack, 14 threads: 31.3 ms where 35 is asked, below | 5da9bcfe | yes |
| ADR 0257 | The literature benchmark on the P4 pack | not measured | | |

The runs took the full pack of 2000 built at 6b9f23fe, which was not calibrated, on a Mac on 28 December 2026
(`p4_report.rs`). Two faults that the first showed are mended (RFC 0674): every country counted as equally rich, which made
the lives of poor countries grow by one to two years too much, and very small families stayed as small as in 2000. RFC 0676
mends a third: the country that the others' lives follow was Monaco.

What is left, by share of the world's people in 2010 and run minus United Nations:

- Births: Pakistan 2.8% (+0.32), Nigeria 2.4% (-0.49), Ethiopia 1.3% (+0.74), Egypt 1.3% (-0.45), DR Congo 1.0% (-0.56).
  Indonesia, 3.5%, misses by less than 0.005 births.
- Lives: Bangladesh 2.2% (-2.9 years), Mexico 1.6% (+1.9), the Philippines 1.4% (+1.8), Ethiopia 1.3% (-4.9), and countries
  with much AIDS around 2000, South Africa (+4.1), Tanzania (-3.8) and Uganda (-5.9), whose epidemic the model does not have.

The tick, on 29 December at 9ce8e48d (full pack of 2000, calibrated on the machine, 14 threads, three runs of 20 years): 37.9 ms a
month with the population on against 35 asked, 31.05 without it. Demography takes 4.0 and schooling 1.9. 100 years with it on ended
without a person lost or gained, the check of every month.

At 5da9bcfe, later that day, a month with the population on takes 31.3 ms, 25.5 without it.
