# The anchor gain kappa_m and the anchored rule's block map

Date: 2026-12-11. Issue: #1052 (from #1050). Worlds: the CI pack calibrated at format 13 (main
9743beb), the p2 fixture and the factor-shares test world (`factor_shares.rs`), on main 0144e38.
Stage: Right.

## Question

ADR 0591 caps the money-anchored rule's origin gain a_o at the share m (P03d) of its block limit
from that rule's own block map (ADR 0575). In the factor-shares test world three of the four
anchored blocks are unstable at the rule's default gains (radius 1.016 at a_o, stable only above
about 1.35 a_o), so a cap from above cannot mend them: the calibration stores an infinite limit
and a run under the anchor (off by default) sits outside the region, unreported. Which of the
rule's gains drives the blocks out, what bound keeps them in, and what should the calibration do
with a block it cannot bring in?

## Measurements

Radius of each block's anchored map (ADR 0575's step at kappa2 0, a_o at the share m of its J2
limit as `anchored_limits` builds it, kappa_b at its per-good cap, P157 counting a block stable to
1.002).

**Where it happens** (the rule's default gains, P177 kappa_m 0.2, P178 kappa_b 0.3):

| World | Mode | Blocks | Above 1.002 | Largest |
| --- | --- | --- | --- | --- |
| CI pack | default | 32 | 0 | 0.9880 |
| CI pack | frictionless | 32 | 0 | 0.9858 |
| p2 fixture | default | 4 | 0 | 0.9937 |
| p2 fixture | frictionless | 4 | 0 | 0.9943 |
| factor shares | default | 4 | 3 | 1.0174 |
| factor shares | frictionless | 4 | 3 | 1.0158 |

**Which gain drives it.** The block of cell 0 (57 cells), default mode, at a_o x 0 / x 1 / x 2:

| kappa_b | kappa_m | a_o x 0 | a_o x 1 | a_o x 2 |
| --- | --- | --- | --- | --- |
| x 1 | 0.2 | 1.0547 | 1.0162 | 0.9800 |
| x 0 | 0.2 | 1.0000 | 1.0099 | 0.9911 |
| x 2 | 0.2 | 1.0659 | 1.0201 | 0.9788 |
| x 1 | 0 | 1.0410 | 1.0070 | 0.9950 |
| x 1 | 0.1 | 1.0510 | 0.9853 | 0.9782 |
| x 1 | 0.4 | 1.0582 | 1.0387 | 1.0184 |
| x 0 | 0 | 1.0000 | 0.9882 | 0.9814 |

From x 1 to x 2, more a_o lowers the radius in every row; from x 0 to x 1 it lowers it except at
kappa_b x 0 with kappa_m 0.2 (1.0000 to 1.0099). More kappa_b raises the radius at a_o x 0 and
x 1, and at a_o x 2 lowers it (0.9911 at x 0 to 0.9788 at x 2). kappa_m is not monotone.

**kappa_m's stable set** (a_o x 1, kappa_b at its cap, default mode):

| kappa_m | 0 | 0.025 | 0.05 | 0.075 | 0.1 | 0.125 | 0.15 | 0.175 | 0.2 | 0.3 | 0.4 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| cell 0 | 1.0070 | 1.0012 | 0.9968 | 0.9910 | 0.9853 | 0.9873 | 0.9998 | 1.0097 | 1.0162 | 1.0308 | 1.0387 |
| cell 8 | 1.0074 | 1.0026 | 0.9974 | 0.9917 | 0.9859 | 0.9879 | 1.0011 | 1.0110 | 1.0174 | 1.0321 | 1.0401 |
| cell 16 | 1.0058 | 1.0004 | 0.9953 | 0.9904 | 0.9848 | 0.9885 | 0.9997 | 1.0091 | 1.0155 | 1.0300 | 1.0380 |

The fourth block (cell 24) stays near 0.947 throughout; frictionless has the same shape (cell 0:
1.0043 at 0, 0.9983 at 0.025, 0.9779 at 0.1, 1.0001 at 0.15, 1.0147 at 0.2). The stable set in
kappa_m is one interval, about 0.03 to 0.15, which does not reach 0: these blocks need some
anchoring and too much of it. On the CI pack every block is stable at every kappa_m from 0 to 0.4
(largest radius 0.9922 at 0, 0.9880 from 0.05 to 0.3, 0.9912 at 0.4).

**A cap on kappa_m read as ADR 0598 reads a_o's scale.** Each block's scale c of kappa_m: the
bisection's edge c P177 / m, checked stable on 16 equal steps from c P177 up to it, searched again
below an unstable step; the run's kappa_m is P177 capped at m times the smallest block limit. As
built on this branch:

| World | Mode | Blocks capped | Block limits of kappa_m | kappa_m as run |
| --- | --- | --- | --- | --- |
| factor shares | default | 3 of 4 | 0.1517, 0.1544, 0.1551 | 0.0758 |
| factor shares | frictionless | 3 of 4 | 0.1521, 0.1546, 0.1554 | 0.0760 |
| p2 fixture | default | 3 of 4 | 0.2311, 0.2744, 0.3289 | 0.1155 |
| p2 fixture | frictionless | 3 of 4 | 0.2337, 0.2777, 0.3334 | 0.1168 |
| CI pack | both | none | infinite in all 13,400 cells | 0.2 (P177) |

In the factor-shares world kappa_m 0.076 puts the three blocks at radius 0.991, the a_o limits
there are infinite (each block holds its segment of a_o from a_o to a_o / m), and P177 itself
fails ADR 0591's check. The fixture's blocks are stable at P177 (0.9937) but their edge is 0.231,
inside the margin m every other gain keeps (P03d), so the cap binds there too: kappa_m 0.116, in
P177's spike range (0.1 to 0.2).

The CI pack recalibrated at format 14 (branch off main 891c80f, 2026-12-11, 515 s on 4 threads)
stores no finite kappa_m limit in either mode, so its runs keep kappa_m 0.2 and its anchored
limits are as before; `run_limits.rs` reproduces every stored limit at the calibration point on
the fixture and the CI pack, and C4 member 3's blocks stay stable at its draws.

**Where no scale holds.** At P177, `anchored_limits` finds no lower edge of a_o for these blocks
and keeps the first bisection's edge (scale 1, ADR 0598). Before RFC 0448 it then stored an
infinite limit with the map unstable there, because the scale was unchecked and scale 1 skipped
the check; it now returns an error naming the block (`factor_shares.rs`). The stock-flow rule's
`limits` keeps the skip (#1181); on the fixture and the factor-shares world no block reaches it.

## Options considered

- A cap on kappa_m per block, read as a_o's scale, one value for every currency (P177 is one
  value). Keeps a_o and kappa_m at the margin m of their block limits, beside kappa_b at its
  per-good cap 2 m / J_g.
- The same per currency: the calibration does not know a run's currencies (a run switch, ADR
  0404), so the a_o limits would have to be measured per currency's kappa_m.
- P177 lowered to 0.1: the factor-shares blocks reach 0.985 and the CI pack does not move, but
  nothing holds another world in.
- A floor on a_o or kappa_b: a_o would have to rise past 1.35 times its J2-capped value, beyond the
  per-market cap 2 m / J; kappa_b at 0 leaves the block at 1.0099 at P177.

## Sources

The block map and its measurement: ADRs 0267, 0575, 0591, 0598 and RFC 0447's screen. No outside
source sets kappa_m; P177's register entry is a spike range.
