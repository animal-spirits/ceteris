# RFC 0368. Accept the E3 gap for P5a and defer the currency closure to P5b

Status: accepted
Date: 2026-11-28
Design sections: 8.8, 9.2, 9.9, 12.2; money SPEC (P5a rule)
Release: 1.0, P5a
Research: [ADR 0228 gate run](../docs/research/p5-bop-gate-2026-11-28.md); [RFC 0365](0365-accept-adr-0228-external-balance-closure.md); [RFC 0366](0366-adr-0228-build-design.md); [RFC 0367](0367-ppp-anchor-for-the-rate-rule.md); issue #694

## Summary

RFC 0365 D1 chose to build ADR 0228 in full so that the P5a x10 gate (index at most 1.07 for
1,500 ticks, output at least 0.9) passes with an external-deficit closure. The build is done
(rate rule, financiers, border conversion, per-currency anchor, all off by default) and the gate
was run in every variant the structure allows, each once and none tuned:

| anchor | rate expectation | index max (gate 1.07) | output min (gate 0.9) |
|---|---|---|---|
| per currency | own past (ADR 0405) | 1.0522 | 0.8867 |
| per currency | PPP (RFC 0367) | 1.4946 | 0.0000 |
| per currency, rates held at 1 | none | collapses with the island split off | 0.0000 |
| world, numeraire | own past | 1.5562 | 0.9844 |
| world, numeraire | PPP | 1.8178 (halts tick 1291) | 0.0000 |
| world, rates held at 1 | none | 1.0712 | 0.9892 (E3 baseline) |

No variant passes, and the failures have one common cause: under x10 the island's wedge lifts its
imported input prices 9x, its value added is negative and it idles by tick 5 (ADR 0341, E3
diagnosis, accepted economics of the package, not a bug), so its external deficit never earns back
and any rule that prices a permanent unpaid deficit moves its currency without bound. The gate
premise that q returns toward zero does not hold on this fixture. Further rule variants would be
open-ended tuning, which the calibration rule forbids.

## Decisions

### D1. After the gate no-go in every variant, what does P5a do about the 0.0012 gap?

Options:

- A. Keep building rate-rule variants until one passes the gate.
- B. Accept the E3 package as the P5a closure: the 1.0712 against 1.07 gap gets this written
  reason, a pinning test and an owner; the currency layer, rate rule and per-currency anchor stay
  in the code, off by default, as the nesting reference for the P5b demand system (9.9), where
  the rate is cleared by financier demand rather than a one-line rule; the RFC 0350 bands are
  rescored once on the E3 package (#667, #668).
- C. Drop the currency code from the tree.

Recommendation: B, because six runs show the failure is the premise (an island that cannot
produce cannot repay), not a parameter; A is open-ended tuning; C throws away a tested layer
that the P5b nesting test needs.

Decision: B, picked under Antonio's standing rule of 2026-11-28 (proceed on the recommended
option without waiting on the card); he can overrule it by card.
Row: ADR 0414

## Spec changes

- money SPEC P5a rule: states the outcome and the P5b nesting role (ADR 0414).
- `docs/calibration-tolerances.md`: the x10 index gap row with its pinning test
  (`e3_x10_border_shock_1500_ticks_pins_the_index_gap`) and owner.
- RFC 0366 build steps 6 and 7 are superseded: no default-on switch; the rescore runs on the E3
  package.
