# RFC 0454. B1, a country price term on the external balance: deferred to the credit limit

Status: deferred
Date: 2026-12-11
Design sections: 9.2, 9.9; trade SPEC Money-anchored rule
Release: 1.0, P5a (#1164)
Research: [B1, a country price term on the external balance: does the E3 package need it?](../docs/research/b1-price-closure-two-islands-2026-12-11.md)

## Summary

The modelling note of 2026-11-11 proposes B1: kappa_e (x_c - xbar) added to every price of
country c, x_c its net money inflow over its income, so a surplus country's prices rise against
a deficit country's (Hume's price-specie flow). Its open question 1 asks whether B1 is wanted
in P5a, and its T1 (zoo Z13) was to answer it. RFC 0341's follow-up records Antonio's note that
the model needs both a credit limit and a balance-of-payments price; RFC 0365 made ADR 0228 that
price for floating currencies, so B1 would serve countries sharing a numeraire or a peg.

The study measured T1 under the E3 package and B1 on a spike. Without B1 the external balance
closes within ten ticks on the two-island toy and the run settles at the shocked world's
frictionless equilibrium; kappa_e from -0.2 to 0.2 moves country 1's lowest output by at most
0.0013 and only adds sign changes. T1's miss is country 1's transient (0.936 of the twin at tick
11, 0.958 of its own settled level) from the wage rule's speed, and its settled 0.977 is the
wage floor binding in the shocked equilibrium. On the fixture, B1 at 0.05 shortens an ntb x3
adjustment a little, and at border x10 it doubles the island's drain, the unbounded deficit the
credit limit (#985) is for. B1's sign also rests on the Marshall-Lerner condition, which fails
where goods have a sole origin.

## Decisions

### D1. Is B1 built in P5a?

Options:

- A. Defer: no price term on the external balance; the E3 package's quantity closure and the
  markets and wages carry the adjustment, ADR 0228 prices floating currencies, and B1 is
  revisited when the credit limit (P5b, #985) bounds the island case or when a currency union
  needs a channel beyond markets and wages.
- B. Build B1 at a small gain behind a switch, capped at the stability edge derived in the
  study: helps the fixture's ntb x3 slightly, does nothing on T1, makes the x10 island drain
  faster, and kappa_e has no verified source.
- C. Reject B1 outright: closes the question even for a future currency union, against the
  record of RFC 0341's follow-up.

Recommendation: A, because the balance already closes without it, it does not touch the case it
was proposed for, and its sign depends on an elasticity condition that the model's own sole-origin
worlds violate; deferring keeps the record's "both" open for the union case without adding an
unsourced gain now.

Decision: A (deferred), under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: none (deferred).

## What a revival must show

- A world where markets, wages and the quantity closure leave an external deficit unbounded
  after the credit limit is in, and B1 bounds it.
- kappa_e from a published adjustment speed, inside the study's stability edge on that world,
  with the Marshall-Lerner condition checked on it.
- T1 and the fixture's ntb x3 and border x10 rerun against this study's numbers.

## Follow-ups

- T1 (Z13) stays not met under E3: country 1's transient output dip is the wage rule's speed,
  filed as its own issue.
- The fixture at border x10 with E3 collapses near tick 1,150 from its steady state; recorded on
  #985.

## Spec changes

None.
