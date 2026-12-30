# P5b gate report (specs/p5/PLAN.md)

**Open: the budgets are left.** Measured on the CI pack or the small test world on a 4-core Linux host, unless the row says otherwise.

| Item | Asked | Measured | Commit | Met |
|---|---|---|---|---|
| 3 | Households answer as in the reference of unequal households (ADRs 0025, 1128, 1129, 1134 to 1136) | After a payment to all, with clearing prices and foresight, the extra income added up over 1, 2, 3 and 5 years is 1.53, 2.66, 3.79 and 6.07 of the payment, 2 to 7% above what the model's own households give by their rule alone: met. Of a lasting rise the rule spends 54 to 70% in the year it starts, the survey 64%: met. The reference households give at least 1.97, 3.06, 3.94 and 5.36. After a rate rise, 32 members with banks and with households that buy less while money is dear (RFC 0653): output and household purchases are lower on average over months 6 to 24, by 0.15% and 0.18%, prices are 0.19% lower over months 24 to 48, and purchases are lowest in month 3, within a year of the reference's third quarter: met. All 32 members have the fall of purchases | RFCs 0643 and 0653 | yes |
| 4 | Spreads answer debt and stress | A new public loan costs 0.45, 0.26 or 0.03 points more a year for each 10% of GDP that a poorer country, a rich one that shares its bank and a rich one with its own owes, and the first two also pay what lenders ask of all in bad times (`spreads_respond_to_debt_and_stress`). Members 0 to 3 for fifty years with a made-up budget: poorer countries default 1.9% of the time a year, 2.2% in the data, and lending is 4.6% lower a year later (RFCs 0654 to 0656) | RFC 0656 | yes |
| ADR 0774 | A rise of the policy rate lowers real private credit over months 12 to 36, 32 members, beside the P5a criteria | CI pack: -0.21%, and every other criterion holds with banks on (RFCs 0642, 0643, 0653). Full pack, 32 of 32 members, months 6 to 24 unless said: credit -0.23% over months 12 to 36, output lower by 0.15% on average and lowest in month 22, household purchases lower by 0.18% and lower in all 32, prices 0.17% lower over months 24 to 48, the currency 1.7% dearer in the month of the rise | CI RFC 0653, full 05d3dcd2 | yes |
| ADR 0080 | Every coupling in the tick has a test (`specs/COUPLINGS.md`) | `cargo run -p ceteris-rows -- check` (#1878) | #1878 | yes |
| ADR 1081 | How often crises start, reported, no limit before P9 | far too seldom, below | 30766d70 | reported |
| 19.2 | The tick within its budgets with the P5b sections on | Full pack, 14 threads: 38.2 ms a month where 35 is asked, finance 7.3 of 8, below | 5da9bcfe | no |

## Crises (26 December 2026)

`crises_start_as_often_as_in_the_data`: members 0 to 3 for 20 years on the CI pack, 32 countries, with the sections of the
rate-shock score, banks, homes, risk appetite and firms that open and close. Starts a year per 100 countries. The run of
25 December is the one in RFC 0614, before the fixes of runaway prices (RFC 0626) and of the opening boom (RFCs 0628, 0629).

| Kind | By member | 25 December | Data, the same countries | Data, all |
|---|---|---|---|---|
| Banking | 0.00, 0.00, 0.00, 0.00 | 0.00, 0.16, 0.00, 0.47 | 2.28 | 1.10 |
| Currency | 0.00, 0.00, 0.00, 0.00 | 0.00, 0.00, 0.00, 0.16 | 0.00 | 1.31 |
| Housing | 0.62, 0.31, 0.47, 0.47 | 0.16, 0.32, 0.16, 1.41 | - | 4.36 |

| | Part of the time falling | Mean quarters of a fall | Median fall |
|---|---|---|---|
| Real credit, model | 40%, 34%, 44%, 31% | 7.8, 6.7, 7.0, 6.6 | 0.9%, 0.6%, 0.6%, 0.6% |
| Real credit, data | 30% | 5.5 | 4.0% |
| Real house prices, model | 20%, 24%, 31%, 25% | 12.6, 18.3, 22.8, 16.6 | 0.5%, 2.2%, 3.3%, 1.3% |
| Real house prices, data | 41% | 8.5 | 6.0% |

The model is now calm: no bank or currency fails in 20 years, where on 25 December banks failed
in two of the four runs, in Malta for one, whose runaway prices have since been fixed. What else changed was not traced. What sets crises off in the data is still missing: banks that lend to each other's
countries (#575) and budgets, which the CI pack does not have: with a made-up one governments default (RFC 0654) and take their banks' capital
with them (RFC 0656). Every house price bust is in Bulgaria, Romania or
Czechia, most of them within the first six years.

## The tick with the P5b sections on (29 December 2026)

Full pack, 14 threads, 9ce8e48d, the median of three runs of 20 years: 49.6 ms a month against 35 asked, and finance 11.7 against 8.
Over the 20 years a month grew 12% slower. The threads are in `p5a-gate.md`.

The month grew slower on the clock (44 to 49.5 ms) while its processor time stayed the same (437 to 443 ms, 1.5%), so it was work of one core
that grew. The likely cause, to be confirmed on the full pack: banks that call in loans searched every firm of the world for those of their
own country, once per country, and more banks do so as the run goes on. They look only at their own country's firms now.

At 5da9bcfe, later that day, it is 38.2 ms, and finance 7.3 of 8 (`full-dec30.sh`):

| Threads | 1 | 6 | 10 | 14 |
|---|---|---|---|---|
| With banks, ms a month | 182.9 | 44.9 | 38.2 | 37.7 |

Beyond six threads nothing gets faster but the trade in goods. Losses and new loans of banks, mortgages, transfers, prices and the
clearing of markets still ran on one core in part. They now run on all of them, with every result the same to the bit. The work that
one core does alone, on the CI pack with banks, falls from 30.9 to 16.1 million instructions a month (callgrind, 5 months).

That alone made no month shorter on 4 threads: the new steps are short, and between two of them the pool puts its threads to sleep. A
run now keeps them awake until it ends (`ceteris_core::awake`). Best of three runs of 30 months, CI pack, 4 threads, ms a month:

| | Before | Work spread | Spread and awake |
|---|---|---|---|
| With banks | 38.1 | 40.0 | 35.0 |

On 2 threads nothing is gained. The full pack has not been timed since.
