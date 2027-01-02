# P5a gate report (specs/p5/PLAN.md)

**Every line passes on its own commit; one run of all of them on a single commit comes before the verdict.** The full pack ran
on a Mac with 14 cores, the CI pack on a Linux host with 4, on 26 to 28 December 2026. Each row says which commit it ran on.

| Item | Asked | Measured | Commit | Met |
|---|---|---|---|---|
| 1 | Every state's matrices close every month and equal its agents' claims | CI pack: 32 states over 1,200 months, in the default model and with the sections of the rate-shock score (`sfc_ci`, `SFC_TICKS=1200`). Full pack: 242 states, the same two models and months | CI 58c09bd0, full a35fa227 | yes |
| 2 | A rise of the policy rate moves output, prices and the currency as RFC 0451 fixed it, 32 members | Full pack: every criterion met, no member stops; output lowest in month 22 at -0.22%, prices -0.11% over months 24 to 48, the dollar up 1.7% at once. CI pack: the same signs, output lowest in month 22 at -0.20% (`policy_shock_ci`) | full 4e3bf56b, CI 90e659b8 | yes |
| 21.2 | No invariant breaks in 100 years | CI pack: 32 runs of 1,200 months with banks. Full pack: 32 runs of 240 months with banks, and 1,200 months without friction after borders ten times dearer; 1,200 months in one run each of the default model and with the P5a sections | CI 54ad3dec, full 1e9b4080 and a35fa227 | yes |
| ADR 1131 | Borders ten times dearer, frictionless, with households that save, output targets and markdowns: prices weighted by sales move by at most 0.42% over the last 50 months, 0.1% a year, on both packs | Full pack 0.23%, 0.05% a year; 0.38% on 1e9b4080. CI pack 0.12%, 0.03% a year (`border_report`) | full 5da9bcfe, CI 1e9b4080 | yes |
| #1848 | Calm runs swing less than the record (RFC 0648) | Full pack: 32 runs of 20 years with banks, inflation, growth and policy rates below the record in every one; United States inflation 0.11 points in the middle run and 0.15 in the worst, 1.20 in the record (`swings_report`) | 5da9bcfe | yes |
| ADR 0080 | Every coupling in the tick has a test (`specs/COUPLINGS.md`) | `cargo run -p ceteris-rows -- check` | this one | yes |
| ADR 0354 | Every switch is on by default, has a dated issue or goes | Reviewed 27 December 2026 (`specs/SWITCHES.md`); three kernels have no path from a run, as many as ADR 0353 allows, since the state's part of oil, gas and power has a switch (RFC 0677) | this one | yes |
| 19.2 | The tick within its budgets with the P5a sections on | Full pack, every core: 31.6 ms where 35 is asked, finance 2.8 of 8, `reprice` 1.4 of 2, below | 5da9bcfe | yes |
| G1 | A month as fast after 100 years as at the start, with the P5a sections on | Full pack, one thread: 195.0 ms in years 1 to 5, 201.7 in the last five, ratio 1.034 | a35fa227 | yes |
| 21.2 | No system more than 20% slower than its baseline | One thread, 10, 20 and 45 goods: the largest ratio is 1.16, `distribute` at 45 goods | a35fa227 | yes |

## Settings that differ from the defaults

A run that switches nothing on has none of the money sections, since they become the default after this gate. The tests of three lines switch
on more:

| Line | Switched on | Without it |
|---|---|---|
| 2, the policy rate | `monetary`, `currencies`, `fx`, `capital`, `investment_rule`, which the line needs; households that save (`consumption`) and slow trade (half-life 30.6 months) | CI pack: every criterion met with the last two off, 32 members: output lowest in month 8 at -0.49%, prices -0.17%, the dollar up 1.8% at once (beddab4d) |
| #1848, calm runs | the sections of line 2, banks and slow trade | with trade that answers at once 0.06 and 0.10 points, all 32 finish (5da9bcfe); without `consumption` not measured |
| ADR 1131, dear borders | `consumption` and `output_target` | prices run away and the run stops in month 317 (full pack, 5da9bcfe), as ADR 1131 expects |

## The tick with the P5a sections on

Full pack, ten goods, 14 threads, ms a month, the median of years 6 to 10, commit a35fa227. The sections are `monetary`, `currencies`,
`fx`, `capital`, `investment_rule`, `local_refill`, `full_cost` and `consumption`.

| Budget line | Asked | With the sections | Without |
|---|---|---|---|
| tick | 35 | 52.1 | 30.3 |
| finance, fiscal, monetary | 8 | 10.3 | 0 |
| province markets | 2 | 6.95 for `reprice` alone | 0.23 (`clear_reprice`) |

Without the sections every other line is within its budget too: consumption 1.9 of 10, production and labour 5.0 of 12, trade 20.0
of 30, of which `source_dispatch` 7.6 of 8, and the tick at 45 goods 152.0 of 160.

The time went to work that ran on one core: `reprice` 6.95 ms, `investment` 6.87, `distribute` 3.50, `monetary` 2.60 and the check of
public budgets at the month's end. #1939 spreads it over the cores with every result the same to the bit. On the CI pack with 4
threads a month then takes 65 ms instead of 79. `flatness` with the sections and every core on the owner's machine tells whether
the budgets are met.

On 28 December at dea811a6, with #1939 and #1942 in, `flatness` ran twice with the sections on. Other work ran on the machine
the first time (load average 10 to 22), so the lines of that run are upper bounds; the second time it was quiet (2.6 to 3.0).

| Budget line | Asked | With the sections, first run | Second run | Without |
|---|---|---|---|---|
| tick, years 1 to 5 | 35 | 44.7 | 37.2 | 31.0 |
| tick, the last five years | 35 | | 38.4 | |
| finance, fiscal, monetary | 8 | 4.2 | | 0 |
| province markets, `reprice` alone | 2 | 1.6 | | 1.2 |

What is left over is in trade. `dispatch` takes 13.3 ms without the sections and 15.7 with them. A good's shipments were one
task, so 5.7 ms of it waited for the largest of seven goods on one core each, and the payments of the crossings were one task
per good as well. Both are now shared out within a good, and `investment` (2.9 ms in the first run) joins its independent
parts; no result moves. With twice as many threads as goods, two goods on 4 threads, that part of `dispatch` takes 1.65 ms and
took 2.17; with one good 1.57 and 2.10. With more goods than threads nothing is gained. The machine of the gate has 14 cores
and 7 traded goods, so 2 to 4 ms less a month is expected there (an estimate, not measured).

Not in this gate: borders twice as dear and more with currencies, central banks and banks on stop a
run after 6 to 31 years (#1904).

On 29 December at 9ce8e48d the full pack ran three times for 20 years on 14 threads (`speed-dec29.sh`), and then for 6 years on 1
to 14 threads. The load stayed below 3.

| Budget line | Asked | Without sections | With the sections |
|---|---|---|---|
| tick | 35 | 31.05 | 37.8 |
| finance, fiscal, monetary | 8 | 0 | 2.9 |

| Threads | 1 | 2 | 4 | 8 | 10 | 14 |
|---|---|---|---|---|---|---|
| Without sections, ms a month | 186.5 | 103.2 | 58.6 | 34.8 | 32.1 | 30.8 |
| With the sections | 213.3 | 119.4 | 68.9 | 42.5 | 38.4 | 37.3 |
| With banks (P5b) | 222.6 | 128.6 | 76.1 | 49.3 | 46.1 | 46.9 |

So the last four threads, the machine's slow cores, give 0 to 4%, and `dispatch`, `refresh_early` and `labour` take over half of a
month at every number of threads.

`flatness` ran with the system's memory allocator until 29 December, though section 19 asks for the program's (ADR 0297). So every figure
above is that of a slower program than the one that ships. On the CI pack with 4 threads the allocator alone makes a month with money 5.8%
shorter (44.9 to 42.3 ms, the best of three runs each), and with banks 6.4%.

What else is faster since 9ce8e48d, on the same machine, with every result the same to the bit (best of two or three runs of 12 months):

| System, ms a month | Before | After |
|---|---|---|
| ships at sea, in `dispatch` | 3.3 | 2.5 |
| writing the snapshot, spread over a year | 0.9 | 0.5 |
| the checks at a month's end | 1.5 | 1.1 |
| hiring | 7.4 | 6.6 |
| schooling (P4) | 0.87 | 0.27 |

On top of these, a month with banks is shorter by 6% on 4 threads and by 11% on one (CI pack, the best of four and of two runs), since it now
runs on a thread of the pool and no longer wakes the pool at each parallel step, the snapshot is compressed beside the next month, and naming
the trade's payments no longer waits in the first good's task.

Tried without gain: the loop over a country's legs in `dispatch` written so that the compiler works on several legs at once (22.0 and 22.5 ms on one
thread), and payments of taxes, loans and mortgages as blocks of the journal by country, and a budget check that looks up fewer
accounts. What is left of that check is reading the month's payments once.

On 29 December at 5da9bcfe the full pack ran again for 20 years on 14 threads (`full-dec30.sh`):

| Budget line | Asked | Without sections | With the sections |
|---|---|---|---|
| tick | 35 | 25.5 | 31.6 |
| finance, fiscal, monetary | 8 | 0 | 2.8 |
| province markets, `reprice` alone | 2 | | 1.4 |

`scripts/p5-gate.sh` runs every line on one commit, with the gate's settings and with the defaults.

## When firms answer the cost of capital four times as strongly

RFC 0477 D3 asks for one run of the rate shock with the user-cost elasticity P211 at 1.0, the long-run answer of Gilchrist and Zakrajsek
(2007), beside 0.25. CI pack, 2 January 2027, 32 worlds, the code of this page's commit with that one number changed:

| Line | P5a at 0.25 | P5a at 1.0 | P5b at 0.25 | P5b at 1.0 |
|---|---|---|---|---|
| Output below | -0.00087 | -0.00229 | -0.00135 | -0.00300 |
| Depth of output, at least 0.001 | 0.00189 | 0.00591 | 0.00231 | 0.00717 |
| Month of the trough | 22 | 22 | 22 | 22 |
| Prices below | -0.00163 | -0.00250 | -0.00244 | -0.00312 |
| Credit below | | | -0.00216 | -0.00184 |
| Every line met | yes | yes | yes | yes |
| Household purchases, months 6 to 24 (reported beside the lines) | -0.00030 | +0.00081 | -0.00181 | -0.00306 |

So no line of the gate hangs on the value. At 1.0 without banks, households buy more after a rate rise in 26 of the 32 worlds, where
RFC 0640 D3 asks for less. P211 stays 0.25.
