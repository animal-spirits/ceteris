# ADR 0228 x10 collapse mechanism (#694)

Status: written from the runs recorded on #694 (2026-11-28). No rule or parameter change. Run 3 of
the issue (knife-edge, #673) is not done; spike patches are in the project files, not merged.

Fixture: `small_world`, x10 border shock, 1,500 ticks, E3 package, frictionless, currency layer on
(`with_currencies`, no `with_fx` unless stated). Gate: index max <= 1.07, output min >= 0.9.

## Findings

| run | index max | output min | halt |
|---|---|---|---|
| layer off (E3 alone) | 1.0712 | 0.9892 | none |
| layer on, one currency, rates at 1 | 1.0712 | 0.9892 | none |
| island own currency, rates at 1 | 1.2867 | 0.0000 | none |
| map [0,0,1,2], rates at 1 | 1.2806 | 0.0000 | none |
| all separate, rates at 1 | 1.3426 | 0.0000 | tick 1196 |
| all separate, world anchor, rates at 1 | 1.0712 | 0.9892 | none |
| world anchor, own-past rule | 1.5562 | 0.9844 | none |
| world anchor, PPP rule (RFC 0367) | 1.8178 | 0.0000 | tick 1291 |

1. Border conversion at e = 1 is neutral. Splitting off only the island collapses the world with
   rates fixed, so the failure is the per-currency money anchor (#692), not the rate rule. The
   island's own index and money stock are ill-conditioned (almost nothing bought or sold).
2. A world-level anchor (one index over numeraire-converted prices, money = sum of each currency's
   issue at its rate) restores the 1.0712 / 0.9892 baseline at fixed rates and keeps the unshocked
   PPP base exact. It is the right structure.
3. With it, neither rate expectation passes x10. Common cause: under x10 the island's output is
   zero from about tick 5 (E3 zero-output trap, ADR 0341, still open), its deficit (about +186
   million local units) is never earned back, and any rule that prices a permanent unpaid deficit
   depreciates its currency without bound. The gate premise that the deficit returns toward zero
   cannot hold while the island produces nothing.

## Consequences

- The blocker for the gate is the island's zero output (ADR 0341), separate from the rate rule.
- The next rate-rule RFC cites this note, adopts the world-level anchor (amends ADR 0404 and the
  trade SPEC statement), and must first match 1.0712 / 0.9892 layer-on at fixed rates.
- Gate numbers, P184 and P185 stay fixed.

## Open

The knife-edge test (1e-5 change in fixture BALANCE against the PPP spike's collapse tick, #673)
is in [Border x10 on the fixture is a knife-edge](x10-knife-edge-2026-11-30.md): the collapse tick
moves (134 to 560) and so does the outcome (10 of 18 states survive at main 470f0fc).
