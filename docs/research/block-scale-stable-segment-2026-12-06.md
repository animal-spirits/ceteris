# A block's gain scale where its stable range is not one interval

Date: 2026-12-06. Issues: #1050 (from #1047; P3 gate item 6, #171). Pack: the CI pack calibrated
at format 13 with the #1047 branch on main 2b546b1. Stage: Right.

## Question

ADR 0267's scale b of a coupled block is found by bisecting [0, 1] for stability at gains
b kappa_cell / m, so the run, capped at the share m of that edge, runs at gains b kappa_cell. The
bisection finds a boundary of the stable set, and the run is stable only if that set holds
[b, b / m]. RFC 0438's acceptance test (member 3's blocks stable at its draws on the CI pack)
fails: the block of cell 20 runs at radius 1.0041. Why, and what should the scale be?

## Measurements

**Radius of the block of cell 20 at member 3's draws** (kappa1 0.398, m 0.310, eta 0.110,
kappa_w 0.081; 258 cells of good 0; the larger over the rise and cut wage gains; gains x
kappa_cell; P157 counts a block stable to 1.002):

| x | 0 | 0.1 | 0.2 | 0.3 | 0.4 | 0.5 | 0.6 | 0.7 | 0.8 | 0.9 | 1.0 | 1.1 | 1.2 | 1.3 | 1.4 | 1.5 | 1.6 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| radius | 1.0000 | 0.9889 | 0.9939 | 0.9981 | 1.0007 | 1.0027 | 1.0037 | 1.0042 | 1.0043 | 1.0038 | 1.0030 | 1.0021 | 1.0011 | 0.9998 | 0.9985 | 0.9966 | 0.9950 |

The block leaves the region near x 0.45 and comes back near x 1.15. At m 0.31 the bisection's
first probe, b 0.5, tests x 1.61: stable, so it climbs to the upper boundary, b 0.719, and the
run's gains (x 0.719) sit in the band. RFC 0438's study bisected at the run's gains directly
(no 1 / m) and landed on the lower boundary (0.452) by the order of its probes, so it did not
see the band.

**First exit from 0** (the stock limit's reading, ADR 0574: scan b on a grid of 1/16, bisect
before the first unstable step). It fixes member 3 but fails at the defaults: the money-anchored
block of cell 759 is unstable at every grid scale from 1/16 down (the anchored rule's stable set
does not reach 0; it needs some anchoring gain), where the bisection found a scale. Rejected.

**The stable segment** (keep the bisection's edge b / m; check stability on 16 equal steps from
the run's gains b up to it; where a step x is unstable, search the edge again below x m):

- At the defaults, both modes, the run's measurement reproduces the stored price and anchored
  limits bit for bit (the bisection's edge already holds its segment in every block), so the
  calibration's tables and the goldens do not move.
- At member 3's draws all 32 blocks are stable at the run's gains: largest radius 1.0018 (the
  block of cell 119), the block of cell 20 at scale 0.141 (radius 0.9909), cell 204 (942 cells)
  at 0.067, cell 1004 at 0.046, cell 98 at 0.120.
- Cost on this host (4 cores): measuring the price limits of the 32 blocks takes 335 s at the
  defaults and 161 s frictionless, the anchored limits 336 s and 158 s, member 3's price limits
  627 s. The bisection alone was not timed on the same host; the segment adds 16 radius passes
  per block to its 1 to 13.

**A block unstable at small gains.** In the factor-shares test world the money-anchored block of
cell 0 has radius 1.055 at gains 0, 1.016 at its own gains a_o and 0.997 at 1.4 a_o: stable only
above about 1.35 a_o. No scale at or below 1 holds its segment, so the strict reading stops the
calibration. A cap bounds the gains from above and cannot mend such a block, so the scale keeps
the first bisection's edge there, as before (#1052 tracks the block itself).

## Found along the way

The money-anchored stock limit measured by the run at the calibration point differs from the
stored one on the CI pack in 898 of 13,400 cells (one bisection step), because the calibration
measures at the default good-2 theta and the fitted pack runs at the fitted one: #1051.

## Conclusion

The stable range of a block's gain need not be one interval, for the price rule as for the stock
term. The scale is the bisection's edge where the map is stable from the run's gains up to it,
otherwise the edge below the first unstable step, and the bisection's edge where no lower one
holds. Recommended to RFC 0439.
