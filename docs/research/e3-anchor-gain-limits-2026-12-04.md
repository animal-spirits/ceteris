# E3 on the CI pack: the anchored gains past their stability limits (#976)

Status: measured 2026-12-04 on main d2874a6 (diagnosis) and on main c0e504b with RFC 0426's
change applied (fix), the CI pack calibrated as `scripts/pack-ci.sh` does, `benchmark::world`,
frictionless, `CETERIS_PRICE_ANCHOR=e3`. Harness: an ignored probe test (not committed) that
steps the world and prints the index, pop money against M0, the E3 chain and the ledger by
sector, with each anchored gain scaled by an environment variable; and the stability radius
tool (`crates/ceteris-calibrate/src/radius.rs`, `e3_linear_mode_on_the_ci_pack`). The mechanism
with the per-sector numbers is on #976.

## What fails

#976 recorded E3 on the CI pack drifting at border x1 from tick 40, running away at x1.1 (index
7.7e5 at tick 200) and ending with no output at x10, while the fixture's E3 x10 ensemble meets
its gate numbers. Three causes, one per case:

1. x1: the good-level gain kappa_b (P178, 0.3) is past its edge on this pack. The markets' signed
   cash flow alternates sign and grows about 1.5 times a tick from rounding noise; the swings put
   enterprises into overdraft up to E3's credit line, and nominal sales halve. Scaling one gain at
   a time by 0.2: kappa_b alone stops it (index 0.9460, pop money 1.0000 M0 at tick 120); kappa_m
   or kappa_r local do not. kappa_b at 0.21 holds 120 ticks exactly; at 0.255 it drifts from tick
   80.
2. x1.1: with cause 1 off, local-good cells (goods 7 to 9) with demand and no sales climb at the
   clip (1.4e6 to 2.2e6 times base at tick 200) and lift the reported index to 240, while every
   cell that sells holds within 0.89 to 1.07 and E3's chained index stays at its base. Off and E1
   at x1.1 have no such cells (index 1.035 and 0.952): their producers are at E3's credit cap.
3. x10: debt flat at 3.6e15 to 4.9e15, no output; enterprises at the credit cap buy no inputs,
   so produce nothing, so repay nothing.

## Why kappa_b's edge is where it is

The trade SPEC derives P178 on one market (the (x, q) block with E = E_b at most 0.6, limit 0.63).
On the pack the good-level loop runs through the good's markets, whose J (`MarketElasticity::j`,
E + eta eps / (2 - eta)) is far above 0.6. Its J2 edge is 2 / J_g with J_g the mean J of the
good's markets weighted by p (Q + D) / 2, as lbar_g weights them:

| Good | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 |
|---|---|---|---|---|---|---|---|---|---|---|
| J_g | 10.17 | 8.97 | 6.41 | 5.68 | 11.54 | 5.92 | 8.28 | 1.51 | 9.52 | 2.51 |
| 2 / J_g | 0.197 | 0.223 | 0.312 | 0.352 | 0.173 | 0.338 | 0.242 | 1.33 | 0.210 | 0.798 |

Five goods have their edge below 0.3, the lowest at 0.173 (good 4) and 0.197 (good 0); the
measured edge between 0.21 and 0.255 sits among them. The origin gain a_o has the same gap: 177
good-1 cells have a_o J = 5.2 against the J2 limit 2 (J 374, a_o 0.014), bounded only because
their volume is near zero. The off rule caps every cell's gain at the share P03d of its limits
(ADRs 0263, 0267); the anchored rule (`Markets::reprice_anchored`) applied its gains uncapped.

## With the gains capped (RFC 0426)

a_o capped per cell and kappa_b per good at the share P03d (0.5) of their limits, as the off
rule caps kappa1; a cell with no supply, demand or stock keeps its price:

- Stability radius of E3 on the CI pack: 4.19 (alternating, carried by kappa_r traded in crude
  oil, Slovenia; the RFC 0342 measurement of 2026-11-30) to 0.9984 (same sign), a local mode in
  Slovenia, Malta and Latvia. The off rule's radius on the same pack is 0.992.
- Border x1: index 0.9460 and pop money 1.0000 M0 to tick 200, flat.
- Border x1.1: index 257 at tick 200, pop money 1.0016 M0: cause 2, unchanged.
- Border x10 (200 ticks): index 1.068, pop money 1.26 M0, excess demand 706 times supply: cause
  3, unchanged.
- The fixture's anchor tests (`p5_price_anchor` with the E3 x10 ensemble record: C1 and C2
  each 32 of 32, band 27 to 32; `p5_anchor_currency`; `p5_bop`) and the trade market tests pass unchanged: the fixture
  inputs carry no calibration, so its caps are open, and its markets always trade.

Causes 2 and 3 are E3's credit line, not its price rule: both need producers out of the credit
trap, the A9 question (credit limits and repayment) of #985.
