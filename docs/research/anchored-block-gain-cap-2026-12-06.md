# The origin gain's block cap under the money-anchored rule

Date: 2026-12-06. Issue: #1017 (filed from RFC 0432 D3). Pack: CI pack calibrated at main
a1bd6c5 (format 11), run with scratch code on main a1bd6c5 (not merged).

## Question

ADR 0562 caps the money-anchored rule's origin gain a_o per market at min(a_o, 2 m / J_cell,
m L_cell), m = P03d. L_cell is the coupled block's limit gain of ADR 0267, measured on the block
map of the stock-flow rule, whose step is kappa_i e_i. The anchored rule's step is not that map:
it adds a good-level term kappa_b,g (l_g - lbar) and a nominal term kappa_m nu, and ADR 0575
already builds that rule's own block map for the stock limit. #1017 asks whether a_o's block
cap should come from the anchored map too, and with which gains held.

## The map

The anchored block step of ADR 0575 at kappa2 0, for cell i of good g in the block:

```
x_i,t+1 = x_i,t + a_i (e_i - l_g) + kappa_b,g (l_g - lbar) - kappa_m nu
```

l_g the mean of e over the good's origins in the block at their world weights p (Q + D) / 2
(foreign origins held at 0), lbar the same over all the block's markets, nu the block's share of
the change in its currency's index at the index weights (money held). The gain scale b of
ADR 0267 is found on this map with a_i replaced by b a_i / m, a_i = min(a_o, 2 m / J_cell) (the
per-market cap, ADR 0562, without its block term), kappa_b,g at its per-good cap (ADR 0563) and
kappa_m as run (P177). The block limit of a_o is then b a_i / m where b < 1, infinite otherwise.

Which gains the scale moves:

- a_o alone (the scale used here). kappa_b,g has its own cap, derived from the good's mean J
  (ADR 0563), which bounds the good-level mode; the per-origin mode the block cap exists for is
  the one a_o drives. Scaling kappa_b with it would lower a gain whose own limit already holds.
- a_o and kappa_b,g jointly. Not measured here. Where the good-level mode binds it lowers
  kappa_b twice (per-good cap and block scale), and where only the origin mode binds it lowers a
  gain that is not the cause.
- The nominal gain kappa_m is one number per run (P177) set by the anchor's own calibration
  (RFC 0342); it is held as run.

## Measurements

CI pack, 13,400 cells, 32 blocks (one per country), 12,358 active cells.

| | default mode | frictionless |
| --- | --- | --- |
| Blocks with the stock-flow scale below 1 (ADR 0562 cap binds) | cells: 153 | cells: 1,456 |
| Blocks with the anchored scale below 1 | 0 of 32 | 0 of 32 |
| Cells where the anchored limit is tighter | 0 | 0 |
| Cells where it is looser (finite to infinite) | 153 | 1,456 |

So on the CI pack the anchored map binds nowhere: the stock-flow map's block cap, which ADR 0562
applies to a_o, binds in 153 cells (default) and 1,456 (frictionless) where the anchored rule's
own block is within its margin.

Stability radius under E3 (ADR 0572: 600 ticks, resolution the standard error of the 40-tick
window means):

| caps on a_o | radius | resolution |
| --- | --- | --- |
| ADR 0562 (stock-flow block map) | 1.0004 | x/ 1.0009 |
| Anchored block map | 0.9996 | x/ 1.0008 |

Both are 1 within their resolution. The mode is the slow local mode of Latvia, Slovenia and
Malta (local goods 0.83 of it in both runs) that RFC 0432 found with the stock term off; with the
local origin term off the radius is 1.0000 in both runs. Lifting the 153 caps does not move it.

## Conclusion

The block cap of a_o should come from the map of the rule the run uses, as ADR 0575 already
decided for the stock limit: the stock-flow map is a different system (no good-level or nominal
term, the full own gain on e) and its limit binds in cells whose anchored block is stable. On the
CI pack the change lifts the cap in 153 and 1,456 cells and leaves the E3 radius at 1 within
resolution. The scale moves a_o alone; kappa_b keeps its per-good cap. The anchored stock limit
(ADR 0575) then reads a_o at the new cap. The stock-flow rule is unchanged.

Negative result: the anchored map does not bind on the CI pack, so the change does not tighten
any cell there; its effect is to remove caps the anchored rule's own dynamics do not need. The
full pack needs its own calibration at the new format to know whether it binds there.
