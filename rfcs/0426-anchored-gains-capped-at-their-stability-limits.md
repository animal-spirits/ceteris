# RFC 0426. The anchored price gains capped at their stability limits

Status: accepted
Date: 2026-12-04
Design sections: 8.2 (price rule), 17 (P03d, P177, P178); trade SPEC Money-anchored rule and
Good-level gain kappa_b
Release: 1.0, P5 (#976; E3 package, RFC 0342)
Research: [e3-anchor-gain-limits-2026-12-04.md](../docs/research/e3-anchor-gain-limits-2026-12-04.md)
(#976)

## Summary

Under the E3 package the CI pack drifts at border x1 from tick 40, while the fixture holds. The
cause is the money-anchored rule's gains (ADR 0338): kappa_b (P178, 0.3) was derived on one
market with E at most 0.6 (limit 0.63), but the good-level loop runs through the good's markets,
whose J puts its edge at 2 / J_g, 0.173 to 0.352 for the eight goods whose mean J is above 5.6;
the pack's measured edge lies between 0.21 and 0.255. The origin gain a_o = kappa_r / E_g has the
same gap: 177 good-1 cells sit at 2.6 times their J2 limit. The off rule caps every market's gain
at the share P03d of its limits (ADRs 0263, 0267); the anchored rule applied its gains uncapped.
This RFC caps both anchored gains the same way, derived from the calibration rather than tuned,
and stops a market with no supply, demand or stock from moving on terms that carry no
information about it. With the caps the E3 stability radius on the CI pack falls from 4.19 to
0.998 (the off rule's is 0.992) and border x1 holds exactly to tick 200. The x1.1 and x10 failures
are E3's credit line, not its price rule, and stay with #985.

## Decisions

### D1. The origin gain a_o

Options:

- A. Cap a_o per market at the share P03d of the tighter of its J2 limit 2 / J and its coupled
  block's limit gain, exactly as kappa1_cell is capped (ADRs 0263, 0267); no cap on inputs
  without a calibration.
- B. Lower kappa_r traded and local for every market until the pack holds: a tuned value, too
  slow in the many markets far inside their limits, and wrong again on the next pack.
- C. Keep the uncapped gain (as built).

Recommendation: A, because it is the rule the off rule already follows and justifies, it is
derived per market from the calibration, it leaves markets inside their limit untouched, and it
gives every anchored market the same stability margin as an off-rule one.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-04.
Row: ADR 0562

### D2. The good-level gain kappa_b

Options:

- A. Keep P178 = 0.3 as the ceiling and cap kappa_b per good at the share P03d of the good-level
  loop's J2 limit, 2 P03d / J_g, J_g the mean J of the good's markets weighted by p (Q + D) / 2 at
  the calibrated steady state (the weights of lbar_g); no cap on inputs without a calibration or
  a steady state. On the CI pack it caps goods 0 to 6 and 8 (0.087 to 0.176) and leaves 7 and 9 at
  0.3.
- B. Lower P178 for all goods below the lowest edge (0.087 on this pack): slows the good-level
  term in the goods with room, and is a pack-specific number.
- C. Keep 0.3 uncapped: radius above 1 on the CI pack, the x1 drift.

Recommendation: A, because the single-market derivation in the trade SPEC assumed E at most 0.6
where the loop's J is 1.5 to 11.5, the J2 edge it gives matches the measured edge, and the share
P03d is the margin every other gain keeps.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-04.
Row: ADR 0563

### D3. A market with no volume

Options:

- A. A market with D + b + Q = 0 keeps its price and expectation: its own term is 0 by
  definition (ADR 0340), and the good-level and nominal terms carry no information about a market
  nobody supplies or demands (the E3 design report, 2026-11-30).
- B. As built: it moves by kappa_b (lbar_g - lbar) and the nominal term every tick, drifting with
  no trade to correct it.

Recommendation: A, because a price with no buyer or seller should not move on other markets'
news, and a price that drifts there returns as a jump when trade resumes.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-04.
Row: ADR 0564

## Not changed

A market with demand and no supply keeps l = 2 and climbs at the clip: that is the scarcity
signal, and under the off rule and E1 at x1.1 no market is in that state. Under E3 at x1.1 its
producers are at the credit line, which is #985's question with the x10 deadlock (A9: credit
limits and repayment). The reported index and V1 stay fixed-weight (ADR 0343).

## Spec changes

- trade SPEC, Money-anchored rule: a_o and kappa_b capped (ADRs 0562, 0563); a market with no
  volume keeps its price (ADR 0564).
- trade SPEC, Good-level gain kappa_b: P178 is the ceiling; the per-good cap and the pack's
  edge.
- spec 17, P178: the ceiling and the cap.

## Tests

- `ceteris-trade` market tests: a cap below an anchored gain acts as that gain bit for bit, a cap
  above it changes nothing (`anchored_caps_act_as_the_gains_they_bind`); a market with no volume
  keeps its price while the others move (`anchored_idle_market_keeps_its_price`).
- `ceteris-econ` `p5_price_anchor`: no cap without a calibration; on the calibrated fixture a_o's
  cap is the share of the tighter limit and kappa_b's lies between the share of 2 / J at the
  good's stiffest and loosest markets (`anchored_gain_caps_share_the_stability_limits`).
- The fixture anchor tests pass unchanged (E3 x10 ensemble 32 of 32 for C1 and C2).
