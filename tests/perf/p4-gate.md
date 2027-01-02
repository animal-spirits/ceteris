# P4 gate report (specs/p4/PLAN.md, Branch H)

**Missed on births and on lives, and on 2 of the 9 lines of the literature benchmark. Met on people, cities, the tick and people conserved.** The verdict is the owner's.

The run: `scripts/p4-gate.sh` on 1 and 2 January 2027 at 08fc2cc93, full pack of 2000 calibrated at that commit, 14 threads, a Mac.

| Item | Asked | Measured | Met |
|---|---|---|---|
| 1, births | Births per woman of 2010 within 0.3 of the United Nations' for 90% of people (ADRs 0335, 0610) | 89.2% | no |
| 1, lives | Life expectancy of 2010 within 1.5 years for 90% of people | 86.7% | no |
| 1, people | The world's people within 3% | 0.49% too few; 117 countries are further than 3% off; migration on | yes |
| 1, cities | The share of people in cities and towns within 3 points of WUP 2025's (ADR 0611) | 73.6% against 76.4% in 2000, 74.7% against 77.3% in 2005, 75.4% against 78.3% in 2010 | yes |
| 21.2 | People conserved over 100 years on the full pack | 1,200 months without a person lost or gained, checked every month | yes |
| 19.2 | The tick within its budgets with the population on | 33.73 ms a month where 35 is asked; 28.05 without it | yes |
| ADR 0257 | The literature benchmark on the P4 pack (RFC 0350) | 7 of 9 within their bands | no |

The two lines of the benchmark that miss:

- Borders ten times as dear: the run stops at tick 266 where 1,500 are asked, since a payment no longer fits the ledger. RFC 0730 proposes to read this line in the world with savings. There it still misses on the small map.
- The United States and China in 2018: the United States' welfare is 0.353 of the yardstick where at most 0.30 is asked. The other three parts of the line are met.

By country, cities are further off: within 3 points in the countries of 45.7%, 43.9% and 39.8% of people in the three years. Some islands lose their towns (#2040, #2187).

The births and lives of the runs before, nobody moving and incomes held:

| Commit | Births | Lives | What changed |
|---|---|---|---|
| first run, 28 December 2026 | 77.7% | 65.7% | |
| second run, 28 December 2026 | 79.9% | 80.6% | every country counted as equally rich, and very small families stayed as small as in 2000 (RFC 0674) |
| dea811a6 | 79.9% | 85.3% | the country that the others' lives follow was Monaco (RFC 0676) |

## Who misses, and why

The share of the world's people in 2010, and the run less the United Nations. The run's own table by country has not been read yet. Births are RFC 0722's rule worked by hand on the run at dea811a6, which gives the same 89.2%, and lives are that run's. In the six rows of the new table that were read, births differ by at most 0.02 and lives by at most 0.6 years.

- Births: Ethiopia 1.3% (+0.86), Egypt 1.3% (-0.50), South Africa 0.75% (-0.42), South Korea 0.70% (+0.30, just outside), Algeria 0.5% (-0.90), Morocco 0.5% (-0.40), Uganda 0.5% (+0.34), Malaysia 0.4% (+0.42), Afghanistan 0.4% (+1.14), Nepal 0.4% (+0.61), Yemen 0.4% (+0.41) and 57 smaller ones.
- Lives: Bangladesh 2.2% (-2.9 years), Mexico 1.6% (+1.9), the Philippines 1.4% (+1.8), Ethiopia 1.3% (-4.9); South Africa, Tanzania, Uganda, Malawi and Zambia, with much AIDS around 2000, 2.3% together (from -7.0 to +4.1); eight countries after or in a war 1.7%; Haiti's earthquake of 2010, 0.1% (+16.7).

Each rule is judged on the years before 2000 alone, and not by what it does to this line (RFC 0731):

| | On the record before 2000 | In the model | On the gate's line |
|---|---|---|---|
| A country's own pace of births goes on (RFC 0722) | better | yes | births 79.9% to 89.2% |
| The same for families below 1.77 children | better, by 4% in the 1990s; the share of these countries' people within 0.3 rises from 82.5% to 94.7% in the 1980s and from 96.9% to 99.9% in the 1990s | `section.small_families`, off until the full pack has run with it | births 89.2% to about 87.6%, by hand |
| A country's own pace of lives goes on, weighed by how steady it was | mixed: 7% better over countries, which is the AIDS countries'; people within 1.5 years fall from 76.6% to 68.0% in the 1990s | no | lives 85.3% to 81%, by hand |

**So the honest figure for births is about 87.6%, not 89.2%.** Russia goes out and South Korea comes in. Small families also go back up towards 1.77 children, at a speed known only from countries that had turned up by 2010 (RFC 0674), and nothing in the record before 2000 supports it. Without that births are 86.5%.

**AIDS and its treatment are the cause that the model lacks for lives (#2043), and they bring lives to about 89%, not to 90%**, if the five countries above came right. Treatment reached them from about 2004, so a run from 2000 needs it as an event or a policy. All 23 African countries where more than 5% of adults had HIV in 1999 make up 4.1 points of the miss, Ethiopia 1.3 of them. If treatment brought every one of them within 1.5 years, lives would come to about 91% at most. Ethiopia's miss is unlikely to be AIDS alone, since its lives grew longer all through the 1990s, from 45.1 to 50.9 years.

How far simple forecasts go that know only the years before 2000, % of people right in 2010:

| | Births | Lives |
|---|---|---|
| Nothing changes | 52 | |
| A country's own last ten years again | 51; 77 if nobody goes on below 1.77 | 77 |
| One pace for all, the middle country's of the 1990s | 75 | 77 |
| What countries did that stood at the same level ten years before | 71 | 64 |
| The model | 89, and about 88 with RFC 0731 | 87 |

The model knows more than a forecaster of 2000 did: the pace of births at the same schooling and where their fall ends come from later studies (RFC 0662).

## The tick before

The tick, on 29 December at 9ce8e48d (full pack of 2000, calibrated on the machine, 14 threads, three runs of 20 years): 37.9 ms a
month with the population on against 35 asked, 31.05 without it. Demography takes 4.0 and schooling 1.9. 100 years with it on ended
without a person lost or gained, the check of every month.

At 5da9bcfe, later that day, a month with the population on takes 31.3 ms, 25.5 without it.
