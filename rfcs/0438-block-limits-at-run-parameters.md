# RFC 0438. Coupled-block limits measured at the run's own parameters

Status: accepted
Date: 2026-12-06
Design sections: 8.2, 17
Release: 1.0, P3 gate item 6 (#1047, #1039, #171)
Research: [Coupled-block limits off the default parameters: the prior members outside the region](../docs/research/block-limits-at-run-parameters-2026-12-06.md)
See also: Mandel and Veetil (2026), [Shock Propagation and Macroeconomic Fluctuations](https://arxiv.org/abs/2603.05367), sellers posting market-clearing prices from local demand, no auctioneer (#1106; trade SPEC, Origin market)

## Summary

ADR 0267 caps each cell's price gain at the share m (P03d) of its coupled block's limit gain, and
the calibration measures that limit at the default kappa1, m, eta and wage parameters, infinite
for a block within its margin there. The P3 prior draws kappa1 up to ten times its default and
eta down to a third of it, so a run off the defaults can leave the region the cap exists for. On
the CI pack two of the eight C4 members do (block radius 1.031 and 1.025 at their draws), and
member 3 runs a 34-month wage cycle whose phase the graded month-144 read samples (#1039). This
RFC measures every block limit at the run's own parameters wherever they differ from the
calibration's, by the rule ADR 0267 already gives, and has the calibration store the block map so
a run can do so. The defaults, their limits and their goldens do not move.

## Decisions

### D1. At which parameters is a run's block limit measured?

Options:

- A. The run's own: the scale b and limit b kappa_cell / m of ADR 0267, the stock limit of ADRs
  0574 and 0575 and the anchored limit of ADR 0591, each measured at the run's kappa1, m, eta,
  kappa_w, delta_w and mode wherever any differs from the calibration's, with the same margin m
  and tolerance (P157); at the calibration's parameters the stored limits are used.
- B. A finite default limit for every block (the scale searched above 1): measured too tight, it
  cuts member 3's gains below the default in 12,356 of 12,358 cells, because at the defaults the
  edge is the per-market one, and it does not see eta.
- C. Truncate the prior to the region, redrawing a member whose blocks leave: needs the same
  measurement as A, changes the registered prior after results and drops members where the
  per-market cap slows them.
- D. Keep the default limits (trade SPEC's "a run elsewhere is capped at the default limit's
  share"): leaves members cycling in the graded ensemble.

Recommendation: A, because it is ADR 0267's rule evaluated where the run is, as the per-market
cap (ADR 0263) and the wage cap (ADR 0511) already are, and the study measures it to remove
member 3's cycle (drift off: the effect -0.53 against +2.20 before, with the reference's sign;
drift on: the wage's spread 1.1 against 7.3) while the defaults stay as they are.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-06.
Row: ADR 0596

### D2. Where does the measurement run?

Options:

- A. In every run: the calibration writes the block map's coefficients that do not depend on
  the run's parameters to the pack (calibration format 13), and the run builds its blocks from
  them at world construction when its parameters differ from the calibration's, once per
  distinct parameter set in a process.
- B. In the ensemble harness only, recalibrating the steady state to build the blocks: 14 min per
  CI pack calibration, and a sweep or edit outside an ensemble stays uncapped.
- C. A table of limits over a grid of the prior box at calibration: four dimensions, and a
  limit read between grid points is not a measured one.

Recommendation: A, because every run off the defaults is the same case, and the cost is a block
build (6 s on the CI pack) and a radius pass (18 s) per parameter set, with bisection only of the
blocks that leave.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-06.
Row: ADR 0597

## Against the registered design

trade SPEC, Block gain, says a run off the defaults "is capped at the default limit's share,
which the calibration at those settings would refine". This RFC makes the refinement the rule.
It changes the dynamics of runs off the defaults, so ensembles that draw P03a, P03d, P39 or P41
move: the P3 gate's items and the E2 search members are re-measured once built, each move a
reviewed event. No pass criterion, band or prior changes.

## Spec changes

- 8.2, trade SPEC Block gain: a run whose parameters differ from the calibration's measures its
  blocks' limits at its own parameters (ADR 0596), from the block map the calibration stores
  (ADR 0597).
- 17, P03d: the block limit is measured at the run's parameters (ADR 0596).

## Implementation

- `ceteris-calibrate` writes the parameter-free block map to the pack (format 13); the map, the
  radius and the bisection move to a crate the run depends on.
- `EconWorld` construction measures the limits when any of P03a, P03d, P39, P40, P41 or the mode
  differs from the calibration's, and caches them by parameter set; `MarketElasticity::limit`
  and the stock and anchored limits take the measured values.
- The scratch probe of the study (`tests/probe_1047.rs`, not merged) becomes a test: member 3's
  blocks stable at its draws, and its drift-off branch without the cycle.

## Tests

- At the defaults the measured limits equal the calibration's, bit for bit (goldens unchanged).
- At member 3's draws on the CI pack every block's radius at the run's gains is at most 1 + P157.
- At member 3's draws the measured limits equal `block::limits` run in the calibration crate at
  the same parameters.
