# RFC 0439. A block's gain scale checked stable from the run's gains to its edge

Status: accepted
Date: 2026-12-06
Design sections: 8.2
Release: 1.0, P3 gate item 6 (#1050, #1047, #171)
Research: [A block's gain scale where its stable range is not one interval](../docs/research/block-scale-stable-segment-2026-12-06.md)

## Summary

ADR 0267 finds a coupled block's gain scale b by bisecting [0, 1] for stability at gains
b kappa_cell / m, and the run runs at gains b kappa_cell. That holds the run in the region only
where the stable set of gains is one interval from 0. At member 3's draws on the CI pack one
block leaves the region between 0.45 and 1.15 of its gains and comes back above, the bisection
finds the upper boundary, and the run sits in the band at radius 1.0041 (RFC 0438's acceptance
test, #1050). This RFC keeps the bisection's edge and requires the map stable from the run's
gains up to it; where it is not, the edge is searched again below the unstable step. At the
defaults no limit moves.

## Decisions

### D1. Which scale does a block get when its stable range is not one interval?

Options:

- A. The bisection's edge, checked stable on 16 equal steps from the run's gains b up to b / m;
  where a step x is unstable, the edge is searched again in [0, x m], until the segment holds;
  where no lower edge holds its segment (the block is unstable at small gains, which no cap from
  above mends), the first bisection's edge, as now (ADR 0267 and ADR 0591's limits, at the
  calibration and in a run).
- B. The first exit from 0 on a grid (the stock limit's reading, ADR 0574): fails at the defaults,
  where a money-anchored block's stable set does not reach 0 (no stable scale from 1/16 down).
- C. Check only the run's own gains b: keeps member 3 out of the band only when b lands outside
  it, and drops the margin m between the run and the edge.
- D. Keep the bisection: member 3 runs outside the region, and RFC 0438's test fails.

Recommendation: A, because it is the one reading under which the run and every gain up to the
edge it keeps a margin from are stable, it reproduces every stored limit at the defaults on the
CI pack bit for bit, and it brings member 3's 32 blocks to radius 1.0018 at most.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-06.
Row: ADR 0598

## Against the registered design

ADR 0267 defines b by the bisection. This RFC adds the segment check to it; where the bisection's
edge holds its segment, b is the bisection's, bit for bit. No band, prior or pass criterion
changes. A block that is unstable at small gains keeps the bisection's edge: in the
factor-shares test world a money-anchored block is stable only above 1.35 times its own gains,
which a cap from above cannot reach (#1052, open).

## Spec changes

- 8.2, trade SPEC Block gain: the scale is the bisection's edge checked stable from the run's
  gains to it, searched again below an unstable step (ADR 0598).

## Implementation

- `ceteris_econ::block::Block::scale`, used by the price and anchored limits at the calibration
  and in a run.

## Tests

- At the defaults the stored limits are unchanged on the fixture (goldens) and, measured by the
  run, on the CI pack.
- At member 3's draws on the CI pack every block's radius at the run's gains is at most 1 + P157
  (`run_limits.rs`, in `scripts/pack-ci.sh`).
