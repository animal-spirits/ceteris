# P8 gate report (specs/p8/PLAN.md)

**Open.** The record of 2000 to 2010 and the full pack are left. Measured on the CI pack on a 4-core Linux host.

The gate reads a run whose numbers come from years up to 2000 alone (ADR 1263).

| Item | Asked | Measured | Commit | Met |
|---|---|---|---|---|
| 1 | Growth from 2000 to 2010: the world within 10% of the record, by country closer than two simple forecasts (ADR 1261) | Not run. `scripts/p8-decade.sh` runs it on the full pack | | open |
| 1 | Farms, industry and services: closer than two simple forecasts (ADR 1262) | Not run, the same script | | open |
| 1 | Emissions: the world within 10% of the record, by country closer than two simple forecasts (ADR 1260) | Not run, the same script | | open |
| 2 | Runs to 2150 stay stable (`the_run_to_2150`) | The test's worlds 0 and 1 meet every limit, with every section of growth, lenders who pay for a peg's deficits (RFC 0704) and the data of #1529: from 2100 to 2150 a worker makes 1.83% more a year, 98.3 and 95.4% have work, prices in the six large economies rise by at most 0.18 points a year more or less than their target, and stocks and price swings are within theirs. **Of 44 worlds 14 miss a limit**: 10 the one on stocks and 8 the one on late price swings (RFC 0719 has the table; #2194, #2195, #2196). No run to 2150 on the full pack exists yet | #2191 | worlds 0 and 1, CI pack |
| 2 | The same with every finished section on (`every_part_together`, `YEARS=150`; shown beside the line above; whether the gate requires it is Antonio's) | Every member runs to its end. Member 1 meets every limit. Member 0 does not: China's prices swing by up to 3.6 points a year around their target over ten years, where 2.3 is allowed, and 56% of Bulgaria's workers have work in year 89, where 72.5% is asked. With pegs that end by chance (`section.peg_spells`) it misses by less in the one run made (seed 801), 2.9 points in year 138 and 66% in year 28. Both wait for the fit of the speeds of pay and hiring in P9 (#2018). On 30 December, before RFCs 0699 to 0709, both members met every limit (RFC 0698) | #2027 | open |
| 3 | Pandemics and closed straits come by chance | `diseases_break_out_by_chance`, `passages_close_by_chance` (RFCs 0669, 0679) | #1991 | yes |
| 3 | Without a hazard a run is the one it was | To the bit, until a disease breaks out or a passage closes: `a_healthy_run_is_unchanged`, `an_open_sea_changes_nothing` | #1991 | yes |
| 21.2 | Every coupling in the tick has a test (`specs/COUPLINGS.md`) | Growth and emissions added, rows 49 to 54 | this file's | yes |
| 21.2 | 100 years without a broken invariant | `the_run_to_2150` runs 150 years and stops at a broken one | #1991 | CI pack |
| 19.2 | The month within its budgets with the sections of growth on | A month with money, banks, homes and people takes 1.282 billion instructions, and 1.285 with the sections of growth and epidemics on, 0.2% more (callgrind, one thread, months 13 to 24, no disease running). The time on the full pack is P5b's | this file's | open |
