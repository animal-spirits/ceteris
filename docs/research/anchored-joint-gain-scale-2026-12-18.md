# What the anchored block scale moves: a_o alone or the rule's three gains together

Date: 2026-12-18. Issue #1401 (found by #1375). Main ef73bde6. Fed RFC 0531.

## Question

ADR 0593 reads the anchored block limit of a_o from the money-anchored rule's own block map with
the gain scale on the own term alone: kappa_b,g stays at its per-good cap (ADR 0563) and kappa_m
as run. The scan (ADRs 0267, 0598) assumes that a small enough scale brings a block back inside
its region, so a cap from above mends any block. Does that hold when the scale moves a_o alone,
and does it when it moves a_o, kappa_b and kappa_m together?

## The map near zero gain

The anchored step of cell i is

x_i += b a_i (l_i - l_g) + kappa_b,g (l_g - lbar) - kappa_m nu.

As b goes to 0 with kappa_b,g and kappa_m held, the step keeps the good-level and nominal terms
with no own term beside them. The own term is the one that pulls each market to its good's level;
without it the good-level term moves every market of the good by the same amount and the
within-good spread is left to the slower stock-flow states. Scaling all three gains together
takes the step to the identity on prices, whose radius is set by the other states of the block
(the expectation's root 1 - g_s, the stock and wage states), each at or below 1.

## Measurements

The p2 fixture (`tests/golden/p2-fixture`, 4 blocks), storage on, good 0's psi at 10.42, 40 and
70 (the three agree to four digits), default anchor (P177 0.2, P178 0.3, an upper bound on the
run's kappa_m, which the fixture caps at 0.116), largest radius over the blocks. Scale 1 is the
probe's baseline: a_o at the share m = 0.5 of its J2 limit, kappa_b,g at its per-good cap and
kappa_m at P177 0.2 (see Limits); 2 is those gains / m. "Alone" scales a_o;
"joint" scales a_o, kappa_b,g and kappa_m by the same factor. A throwaway probe on the branch,
not committed (`Block::spectral_radius` on `block::anchored_blocks`).

Default mode:

| scale | 2 | 1 | 0.5 | 0.25 | 0.1 | 0.025 | 2^-12 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| alone | 0.9940 | 0.9940 | 0.9945 | 1.0004 | 1.0173 | 1.0243 | 1.0263 |
| joint | 0.9940 | 0.9940 | 0.9968 | 0.9982 | 0.9980 | 0.9999 | 1.0000 |

Frictionless:

| scale | 2 | 1 | 0.5 | 0.25 | 0.1 | 0.025 | 2^-12 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| alone | 0.9940 | 0.9940 | 0.9940 | 1.0002 | 1.0147 | 1.0214 | 1.0234 |
| joint | 0.9940 | 0.9940 | 0.9940 | 0.9954 | 0.9987 | 0.9995 | 1.0000 |

The radius tolerance is 2e-3 (`block::TOLERANCE`). Scaled alone, a_o leaves the region between a
quarter and a tenth of the run's gain in both modes and does not come back down to 2^-12. Scaled
jointly, the map stays inside at every scale. The #1375 study measured the same at psi 120 (main
939ad4d): joint 1.0002 to 1.0015 below scale 0.1, inside the tolerance, where a_o alone reads
1.0229 to 1.0251.

No block of the fixture or the CI pack has an anchored scale below 1 at the approved psi 10.42
(trade SPEC, Anchored block limit of a_o; #1375 study), so the choice moves no calibrated number
today. At psi 20 the CI pack's default mode has 150 a_o-limited cells, smallest limit 0.026
(#1375 study); whether any of them sits in the band where a_o alone fails was not measured.

## What a run can carry

A run caps a_o per cell (ADR 0562), kappa_b per good at 2 m / J_g (ADR 0563) and kappa_m once for
every currency at m min_cell K^m_cell (ADRs 0613, 0614). A joint scale is per block, so a run
cannot apply it to kappa_b and kappa_m of one block alone without per-cell gains for both. Two
ways:

1. Per-cell kappa_b and kappa_m: the good-level term would differ across a good's markets and
   the anchor across a currency's cells, against ADR 0563's per-good cap and ADR 0613's one
   kappa_m.
2. The run's own granularity: a_o per cell at b a_i, kappa_b,g at the smallest joint scale among
   the blocks holding a cell of g, kappa_m at the smallest among all blocks, which is how
   K^m_cell already reaches a run. Other blocks then run with kappa_b and kappa_m lowered and a_o
   as is. Lowering the good-level gain against the own gain is the direction away from the
   failure above, but it was not measured; the check of every block at the run's gains (ADR
   0591, #1052) makes a failure an error.

## Limits

- Four blocks of one fixture, three psi values, two modes; the CI and full packs were not
  measured jointly (about 25 minutes a psi on the CI pack).
- The probe scaled kappa_m from P177 0.2, not from the fixture's run value 0.116.
- Whether #1373's frictionless stop on the full pack at psi 18 to 20 (cell 55's block) is this
  mode is not known; it needs the full pack on the Mac.
