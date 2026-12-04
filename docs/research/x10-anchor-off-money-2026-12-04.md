# Border x10, anchor off: where the excess demand's money comes from (#975)

Status: measured 2026-12-04 on main d2874a6 (with RFC 0423's chain cap), the CI pack calibrated
from the repository's CI data as `scripts/pack-ci.sh` does, `benchmark::world` with `border 10`,
frictionless, 1,200 ticks budgeted. Harness: an ignored test that steps the world and sums, per
tick, the ledger's money by sector (pops, enterprises, province markets, the rest) and the
journal's flows by sector pair, with a per-country dump of pop balances, market inventory and
excess demand. Three spikes were switched by an environment variable in `systems.rs` and
reverted. No code change; no band or test moved.

## Reproduction

The run stops in step 474 with a payment past the ledger (`world.rs:95`), as #975 recorded at
a1e7bee (469 on main, 473 with the chain cap). Border x1 holds every balance exactly to tick 60:
no pop with negative money, no retained loss, the money stock constant.

## Mechanism

1. Off the E3 package each province market pays its enterprises the posted price for all their
   output on delivery and holds what does not sell. The x10 wedge closes exporters' markets, so
   their origin markets keep buying output that no longer ships: traded market inventory is
   0.68 ticks of output at tick 2, 0.65 at 20, 0.83 at 100, 1.84 at 300 and 2.63 at 460.
2. A market's signed cash flow goes to its country's profit pool and on to the pops (ADR 0112,
   Markets). Market losses are 4.2% of market payments to enterprises at tick 20 and 1.0 to 1.3%
   from tick 200 to 460.
3. Pops below zero buy nothing and do not repay (econ SPEC, debt overhang). By tick 20, 2,447 of
   4,020 pops are negative; among the 15 countries with the largest debts every pop is negative in
   13 (Hungary, Slovenia, Belgium, Slovakia, Croatia, Malta, Spain, Bulgaria, Greece, Portugal,
   Estonia, Latvia, Finland) and 300 of 303 in France. From tick 100 to 460, 1,900 to 2,160 pops,
   led by Italy, the Netherlands, Hungary and Slovenia.
4. The counterpart is positive money held by the other pops, and only positive balances are
   spent. Spendable pop money over the starting stock tracks the world price index at about 1.1
   times throughout, while the negative balances grow with it.

| Tick | World index | Expected inflation a tick | Positive pop money / M0 | Negative / positive | Pops negative | Market losses / payments to enterprises |
|---|---|---|---|---|---|---|
| 20 | 1.20 | 0.0012 | 1.74 | 0.27 | 2,447 | 4.2% |
| 100 | 5.23 | 0.0079 | 9.40 | 0.83 | 2,159 | |
| 200 | 26.4 | 0.0115 | 30.1 | 0.91 | | 1.05% |
| 300 | 122 | 0.0133 | 140 | 0.95 | 1,894 | 1.10% |
| 460 | 1,917 | 0.0158 | 2,135 | 0.94 | 1,898 | 1.29% |

Spendable money growing as fast as prices keeps a few percent of excess demand in the rest of the
world, and with no nominal anchor the price rule turns a persistent excess into rising expected
inflation, the accelerationist path that ends in the overflow.

## Spikes: moving the loss does not remove it (negative results)

Each variant puts the loss of unsold output on another balance. All inflate at about the same
rate and overflow the ledger.

| Variant | Who carries the loss | Pops negative, tick 100 | Index, tick 400 | Stop |
|---|---|---|---|---|
| Main | pops, as negative dividends | 2,159 | 657 | step 474 |
| S1: markets keep a negative cash flow (limited liability for markets) | the market's overdraft | 0 | 2,261 | step 409 |
| S2: a pop's negative dividend capped at its positive money, the rest kept in the pool | the country's pool | 131 | 431 | step 509 |
| S3: pay on sales without the rest of E3 (unsold units stay with the producer) | the enterprise's overdraft (6.7e18 at tick 400, matching positive pop money) | 0 | 567 | step 489 |

Under the E1 anchor (ADR 0338) the run completes 1,200 ticks with the index at 0.977 and pop
money at 1.08 M0, but output goes to 0 (market value of supply 1.0e5 at tick 1,200 against 5.1e12 at the start)
with 1,622 pops still negative: the anchor stops the inflation, not the debt, and the economy
deadlocks, as E3 does (#976).

## Reading

The root is not the dividend rule or the price rule but finance: every account may run a
negative balance at an interest-free clearing facility with no limit (econ SPEC, A9
alternative), so production for markets that no longer buy is paid for by debt that never
binds, and its counterpart is spent. That is the open question the econ SPEC already assigns to
P5 ("how merchants finance stock, interest and repayment terms", A9 banks), and the x10 case is a
P5 criterion (ADR 0090), reported only until then. No change to the 1.0 rules follows: each
measured patch moved the debt without bounding it. The x10 case becomes the acceptance run of
the credit limits A9 brings (#985).
