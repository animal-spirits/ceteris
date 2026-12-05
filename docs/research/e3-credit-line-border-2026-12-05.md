# E3 at border x1.1 on the full pack: the credit line on traded input orders (2026-12-05)

Status: cause found; fix decided in [RFC 0430](../../rfcs/0430-e3-without-the-input-credit-line.md).
Issue: #999 (from #942). Related: #985, #989, #561.

Setup: the 2000 pack calibrated at 310ae68d with the anchor off
(`~/ceteris-logs/flagship/run-d2a-967/pack`), `benchmark::world`, frictionless, drift off,
`CETERIS_PRICE_ANCHOR=e3`, main f1e695fa (with the frictionless wage floor of #998 and the
frictions-on floor of #1004). Harness: a per-tick trace of one province's prices, D, Q, wage,
employment and income, and of the world's largest |d ln p| and |d ln w|, with env toggles for the
E3 parts (not committed; `~/ceteris-logs/999-e3-f1e695f/` on the owner's Mac).

## What fails

The base is still: max |d ln p| under 4e-7 per 50 ticks over 1,200 ticks. Under border x1.1 the
run at f1e695fa panics near tick 1,000 (`payment 5002471607620065 does not fit the ledger`). At
9ec17a47, before the two wage floors, it completed with max |d ln p| 6.07 over the last 50 ticks,
and the welfare of DEU, NLD, HRV and MLT (and TWN, STP) came out at -15 to -69 log points: the
EU27 figure of -2317.6% and the G3 correlation of -0.653 of #942. The floors keep wages up where
they used to halve toward 0, so the same runaway now reaches the ledger.

## Mechanism

Malta goes first, then STP, DEU, HRV, NLD, KNA and IND. Province 2565 (MLT), per tick:

| Tick | Employment | Local good 7 D | Local good 7 Q |
|---|---|---|---|
| 1 to 35 | 1,199.6 (natural rate) | about 1.0e6 | 6.4e5 to 1.3e6, alternating tick to tick |
| 33 | 1,199.6 | 1.14e6 | 3.6e5 |
| 46 | 1,146 | 9.6e5 | 0 |
| 50 | 1,199.6 | 2.0e6 | 4.1e6 |
| 53 | 8.7e-3 | 2.0e4 | 4e-25 |
| 59 on | 0 | > 0 and shrinking | 0 |

Labour does not bind: output follows the traded-input cap (`input_output`), which swings period 2
with a growing amplitude until the province's local chain stops at 0 (RFC 0423's same-tick cap
passes the stop on). The province's enterprises reach their credit line after the shock raises
their import costs; the line cuts their traded orders, next tick's inputs and output fall, pay on
sales refills their cash and the next order overshoots (an order on a short input is sized on
notional output, which makes it larger). A firm at the line with no output sells nothing, so it
cannot leave the line: output 0 is absorbing, as #985 found on the CI pack (province 553).

Once output is 0 every market of the province reads Q = 0 and a small D > 0. The anchored gap
of ADR 0340 is then +2 every tick and the price rises at about 0.128 a tick without bound (g3 at
7.7e3 by tick 110); ADR 0564 holds a price only where D + b + Q = 0. The chained index of ADR
0343 keeps those cells out of the level, as designed, but the country's welfare reads them.

## Tests of the cause

Same pack and trace, province 2565, 80 ticks:

| Variant | Province 2565 |
|---|---|
| e3 as built | collapses at t53, prices run away |
| e1 (same anchored rule, no E3 package) | converges, D = Q = 1.02e6 by t70 |
| off | converges |
| e3 with the fixed-weight local index for the chained one | collapses at t60 |
| e3 without the credit line on traded input orders | converges |

Border cases on the full pack, E3 without the line (env toggle), f1e695fa:

| Case | E3 as built | E3 without the line | Anchor off (#977, cc9a16c) |
|---|---|---|---|
| x1.1 run | panics (ledger) | completes, max d ln p 1.2e-3 | completes |
| G3 ACR province form (0 wrong, median [0.8, 1.25], corr >= 0.9) | no value | 0 wrong of 80, 1.161, 0.985: pass | 0, 1.168, 0.984 |
| F3 EU27 at x1.1 | no value | -2.151% | -2.176% |
| F3 JPN at x1.1 | no value | -0.486% | -0.501% |
| Hard Brexit | no value | GBR -1.615%, EU27 -0.272% | |
| x10 | not reached | 1,200 ticks, no panic, max d ln p 0.20 over the last 50 | |

On the `small_world` fixture at x10 (RFC 0378 ensemble, the line's original case, RFC 0342 D2),
main gives C1 and C2 31 of 32 (member 8, kick -4: index 2.40 at t700); without the line also
31 of 32 (member 27, kick 14: index 9.39, output 0). The record band (27 to 32) holds either way;
the strict on-demand tests fail on main as well. The other E3 tests hold without the line:
`e3_steady_state_unchanged`, `e3_nominal_shock_returns_within_30_ticks`, `e3_snapshot_replays`,
the five `p5_bop` tests that run by default, the two `p5_anchor_currency` tests.

## Reading

The line was chosen on the fixture to close the island's money leak at x10 together with pay on
sales and the chained index; on the fixture the index carries that today, and on the full pack the
line is what turns a 10% border cost into a permanent stop of production in import-dependent
provinces. Cash alone deadlocked (RFC 0342 D2 C); no line at all does not on either fixture.
#985's view, keep the line until A9 credit with interest, repayment and exit (#575, #217, #535),
leaves E3 unable to score G3 and F3 until then.

## Open

- The unbounded rise at cells with Q = 0 and D > 0 under the anchored rule stays (RFC 0342 D1 B
  rejected a stop there); with the line gone no province reaches it at x1.1. Recorded, not fixed.
- x10 on the full pack completes without settling (max d ln p 0.20); it remains #985 and #989.
- `base_scorability_is_reported_per_price_rule` pinned the E3 base as not stationary (#667); it
  is now stationary (7.35e-8 against the tolerance 1e-6) and the test is unpinned with this change.
