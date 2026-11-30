# RFC 0393. The tick map's stability radius as a standing flagship diagnostic

Status: accepted
Date: 2026-11-30
Design sections: 15.7
Release: 1.0 (#776)
Research: `reports/e3-stability-design-2026-11-30.md` (#561), Step 1

## Summary

The flagship gates of RFC 0350 (ADRs 0364, 0365) score a run's moments but say nothing about
whether the calibrated state is a stable point of the tick map, so a gate can pass on a state the
next shock would leave. The E3 stability design (#561) measured the leading eigenvalue of the
one-tick map once, by hand. This RFC makes that measure a standing diagnostic: every flagship
report carries the radius, its sign and its decomposition beside the gate results, for the switch
set the run uses (`CETERIS_PRICE_ANCHOR`). It is reported, not scored: no band was fixed before the
first measurement, so none is set here (15.6).

## Decisions

### D1. How is the radius measured?

Options:

- A. Free run: perturb ln p on every active cell by a seeded vector of norm 1e-9, step the reference
  and the perturbed world together through the real tick, and take the geometric mean of the
  per-tick growth of the ln p difference over the second half of the window. Stop at 1e-4 (the
  linear range ends), at 1e-14 (round-off) or after 120 ticks. The sign is whether successive
  differences point opposite ways on most of that half. Term shares are the squared norm of the
  next step's change when one gain is set to zero; ablation radii rerun the measure with each gain
  off.
- B. Power iteration with rescaling after each tick, as in the E3 design. Rescaling a state means
  rescaling i128 ledgers and stocks, which the kernel cannot do without a second copy of its
  accounting.
- C. A finite-difference Jacobian over all cells. Exact, but a few thousand ticks per run and a
  dense matrix the size of the cell count squared.

Recommendation: A. It uses the kernel's own tick and formulas, so no second representation of the
price rule exists, and it costs a few hundred ticks. The reference run's round-off grows at the same
rate but stays near 1e-7 of the perturbation, under the stop.

Decision: A, recommended, under Antonio's standing go-ahead of 2026-11-30 (accepts every recommended
option); Antonio may override.
Row: ADR 0471

### D2. Where is it reported, and does it gate?

Options:

- A. A step of `scripts/flagship.sh` runs it on the run's pack and switch set, and
  `scripts/flagship_score.sh` prints the radius line and the tick-length line under "Reported, not
  scored". The tick-length check halves the adjustment gains, runs twice the ticks and reports the
  largest gap to the full-gain path. No band; a band, if wanted, is a later RFC fixed before the
  run it judges.
- B. Gate on radius below 1 now. A pass criterion chosen after the first measurement (15.6), and on
  the CI pack the default rule sits at 0.992, inside any band one would draw today.

Recommendation: A, because 15.6 forbids a criterion set after seeing results.

Decision: A, recommended, under the same go-ahead; Antonio may override.
Row: ADR 0472

## First results

CI pack, main at the PR's base, 2026-11-30 (`cargo test --release -p ceteris-calibrate --test
stability_radius -- --ignored --nocapture`):

- off (the flagship's rule): 0.9921 per tick, same sign, 120 ticks. The mode is local goods (0.91:
  services, utilities, construction) in SVN, LVA and MLT, carried by the flow term kappa1; with
  kappa1 off the radius is 1.0000. Tick length: 1.465 of the path at most.
- e1 and e3: 4.195 per tick, alternating, out of the linear range after 10 ticks. The mode is crude
  oil, gas and refined fuels in SVN (0.999), carried by the origin term on traded goods; with that
  term off the radius is 1.49, so a second unstable mode remains (#561).

## Spec changes

- 15.7, Free-moment gates: the flagship report carries the stability radius and the tick-length
  check beside the gate results, reported and not scored (ADRs 0471, 0472).
