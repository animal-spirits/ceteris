# RFC 0448. The anchor gain kappa_m capped at its block limit, and anchored blocks that fail loud

Status: accepted
Date: 2026-12-11
Design sections: 8.2, 17
Release: 1.0, P5 money-anchored rule (#1052, #1050)
Research: [The anchor gain kappa_m and the anchored rule's block map](../docs/research/anchored-nominal-gain-block-cap-2026-12-11.md)

## Summary

ADR 0591 caps the money-anchored rule's origin gain a_o at the share m (P03d) of its block limit,
and ADR 0563 caps kappa_b per good; kappa_m (P177) has no cap. In the factor-shares test world
three anchored blocks are unstable at P177 whatever a_o is below 1.35 times its own value, so the
calibration stores an infinite a_o limit and a run under the anchor sits at radius 1.016,
unreported. kappa_m is the gain that drives them out: their stable set in kappa_m is about 0.03 to
0.15. This RFC caps kappa_m at the share m of its block limit, read as ADR 0598 reads a_o's scale,
one value for every currency, and makes a block that is unstable at the scale it is given an error
in the anchored limits, as a block with no stable scale already is. The anchor is off by default:
no default run moves.

## Decisions

### D1. How is kappa_m kept inside the anchored blocks' stable region?

Options:

- A. A block limit of kappa_m: each block's map under the anchored rule (ADR 0575's step at kappa2
  0, a_o at the share m of its J2 limit, kappa_b at its per-good cap) with kappa_m scaled, its
  scale c read as ADR 0598 reads a_o's (the bisection's edge c P177 / m, checked stable on 16 equal
  steps from c P177 up to it, searched again below an unstable step); the limit is c P177 / m where
  c is below 1, else infinite. A run's kappa_m is P177 capped at m times the smallest limit of its
  mode, one value for every currency as P177 is, and the anchored a_o and stock limits are measured
  at it. The calibration stores the limit per cell, default mode and frictionless (calibration
  format 14); a run off the calibration's parameters measures it as ADR 0596 has it.
- B. As A, capped per currency over its own blocks: the calibration does not know a run's
  currencies (ADR 0404's switch), so it would have to store a_o limits per currency's kappa_m.
- C. P177 lowered to 0.1, inside its spike range: the factor-shares blocks reach 0.985 and the CI
  pack does not move, but nothing holds another world in.
- D. A floor on a_o or kappa_b: a_o would have to pass 1.35 times its J2-capped value, beyond the
  per-market cap; kappa_b at 0 leaves the block at 1.0099 at P177.

Recommendation: A, because it gives kappa_m the margin m of its block limit that every other gain
of the rule keeps (ADRs 0563, 0591), holds the factor-shares blocks at radius 0.991 (kappa_m
0.076) with infinite a_o limits, and keeps P177 one value; the fixture's blocks, stable at P177
but with their edge at 0.231, run at 0.116, inside P177's spike range.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-11.
Row: ADR 0613

### D2. What do the anchored limits do with a block that is unstable at the scale they give it?

Options:

- A. An error naming the block and its radius, wherever the scan did not hold the scale and the
  map is unstable there, the scale 1 included (a_o's limit and kappa_m's, at the calibration and in
  a run), as a block with no stable scale already is (ADR 0591).
- B. Store the limits and report the block beside the calibration.
- C. As now: scale 1 skips the check and the limit is infinite.

Recommendation: A, because a limit that leaves the run outside the region is wrong, and the
calibration already stops on the other case where no stable scale exists; with D1 no world
measured here stops. The stock-flow rule's `limits` has the same skip at scale 1 and no block on
these worlds reaches it; it is the default rule, so its change is its own item (#1181).

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-11.
Row: ADR 0614

## Against the registered design

P177 keeps its start 0.2; the run caps it as P03d caps the other gains. ADR 0591's a_o limit is
measured at kappa_m as run rather than at P177. No band, prior or pass criterion changes.

## Spec changes

- 8.2, trade SPEC Block gain: the anchored block limit of kappa_m, the run's kappa_m, the a_o and
  stock limits at it, and the error at an unstable scale.
- 17, P177 and P03d: kappa_m is capped at the share m of its block limit.

## Implementation

- `ceteris_econ::block::nominal_limits`, `nominal_gain`, `Limit::Nominal`; the shared segment
  scan `segment_scale`; `MarketElasticity::nominal_limit` and `nominal_gain`; `Layout::nominal_gain`
  in the price step; `CalibratedLimits::nominal`; the `nominal_block_limit_*` columns of
  `econ_calib_cells.arrow`.
- The inputs digest encodes the anchored and kappa_m block limits beside the stock limits: they
  set a run's gains, so a snapshot of a world differing only in them is refused (`anchored_limit`
  was missing since ADR 0591).

## Tests

- `factor_shares.rs`: kappa_m as run is below half of P177 in both modes, the anchored limits
  hold at it and fail loud at P177.
- `run_limits.rs`: at the calibration's parameters the run reproduces the stored kappa_m limits
  and the a_o and stock limits at kappa_m as run, on the fixture and the CI pack.
- `block.rs`: the segment scan on a stable set away from 0.
