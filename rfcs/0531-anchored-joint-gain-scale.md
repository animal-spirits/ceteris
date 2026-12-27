# RFC 0531. The anchored block scale moves the rule's three gains together

Status: accepted
Date: 2026-12-18
Design sections: 8.2
Release: 1.0 (P9, the calibration; #1401)
Research: [anchored-joint-gain-scale-2026-12-18.md](../docs/research/anchored-joint-gain-scale-2026-12-18.md)

## Summary

ADR 0593 scales a_o alone when it reads the anchored block limit of the origin gain: kappa_b,g
stays at its per-good cap (ADR 0563) and kappa_m as run. On the p2 fixture the anchored map then
leaves its region below a quarter of a_o's run gain, in both modes and at every psi measured
(1.0173 at 0.1, 1.0263 at 2^-12), so a block that needs a small a_o gets no stable scale and the
calibration stops. Scaling a_o, kappa_b and kappa_m together keeps the map inside at every scale
(1.0000 at 2^-12), which is what the scan of ADRs 0267 and 0598 assumes. This RFC makes the scale
joint and carries it into a run at the run's own granularity: a_o per cell, kappa_b per good and
kappa_m once, each at the smallest scale among the blocks it reaches. No block of the fixture or
the CI pack has an anchored scale below 1 at the approved psi, so no calibrated number moves.

## Decisions

### D1. What does the anchored block map's gain scale move?

Options:

- A. a_o alone (ADR 0593): below about a quarter of a_o's run gain the map is outside its region
  at every scale down to 2^-12, so the scan finds no stable scale for a block that needs one
  there and the calibration stops with an error.
- B. a_o, kappa_b,g and kappa_m by the same factor b: the step goes to the identity on prices as
  b goes to 0, and the map stays inside at every scale measured (largest radius 0.9999 to 1.0000
  below 0.1 at psi 10.42 to 70; 1.0002 to 1.0015 at psi 120, inside the tolerance 2e-3).

Recommendation: B, because only the joint scale has the stable small-gain end the scan relies on
to cap a block from above, on both modes and every psi measured, and it reads the same as A at
every block whose scale is 1, which is every block at the approved psi.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-18. Amends
ADR 0593.
Row: ADR 0840

### D2. How does a run carry a joint scale below 1?

Options:

- A. Per-cell kappa_b and kappa_m: each cell's good-level and nominal terms scaled by its own
  block's b. The good-level term would differ across one good's markets and the anchor across
  one currency's cells, against ADR 0563's per-good cap and ADR 0613's single kappa_m.
- B. At the run's granularity: a_o of each cell at b a_i as now (L^a_cell = b a_i / m); kappa_b,g
  capped at m min K^b_cell over the cells of good g, K^b_cell = b kappa_b,g / m where b < 1 and
  infinite otherwise; and the kappa_m scan (ADRs 0613, 0614) measured on each block with a_o and
  kappa_b,g at those caps, starting from b P177, so K^m_cell carries b and a run's kappa_m stays
  m min_cell K^m_cell. Every block is then checked at the run's gains, and an unstable block is
  an error naming it and its radius (ADR 0591, #1052).

Recommendation: B, because it keeps the per-good kappa_b and the one kappa_m that ADRs 0563 and
0613 chose, reaches a run the way K^m_cell already does, and adds one per-cell limit beside the
existing ones. Lowering kappa_b and kappa_m in other blocks is the direction away from the failure
D1 removes but was not measured, so the final check turns any such failure into an error.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-18.
Row: ADR 0841

## Not decided here

- The calibration file layout of K^b_cell (two columns beside `anchored_block_limit_*`, a format
  bump) is settled by the implementation issue, #1561. Where every block's scale is 1 the calibrated
  values are unchanged.
- Whether #1373's frictionless stop on the full pack at psi 18 to 20 is the mode D1 removes.

## Spec changes

- trade SPEC, Anchored block limit of a_o: the scale moves a_o, kappa_b,g and kappa_m together;
  K^b_cell and the run's kappa_b,g cap; the kappa_m scan at the jointly capped gains (D1, D2).
- trade SPEC, the money-anchored rule's caps: kappa_b,g at min(P178, 2 m / J_g, m min K^b_cell)
  (D2).
- Order of the scans, as D2's B implies (#1564, 2026-12-18): the joint scan with kappa_b,g at
  min(P178, 2 m / J_g) and kappa_m from P177 gives b, L^a_cell and K^b_cell; the kappa_m scan at
  those caps from b P177 gives K^m_cell = c b P177 / m, finite where c b < 1; then the anchored
  stock limits at the run's kappa_m and the check of every block at the run's gains. a_o's anchored
  limits are no longer measured at the run's kappa_m (the SPEC's ADR 0613 wording).

## Implementation

`block::anchored_limits` scales `Anchored::good_gain` and `Anchored::nominal` with the own gain;
it returns K^b_cell beside L^a_cell. `block::nominal_limits` measures at the capped gains.
`world::good_gain_caps` takes the minimum K^b_cell of each good. A test pins the joint scale on a
block whose a_o-alone scan has no stable scale.
