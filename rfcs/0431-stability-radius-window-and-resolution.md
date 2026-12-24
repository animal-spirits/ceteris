# RFC 0431. The stability radius over 600 ticks, with its resolution

Status: accepted
Date: 2026-12-05
Design sections: 15.7
Release: 1.0 (#776, #1013)
Research: [The stability radius over 120 ticks: what it can resolve](../docs/research/stability-radius-window-2026-12-05.md)
See also: Mandel and Veetil (2026), [Shock Propagation and Macroeconomic Fluctuations](https://arxiv.org/abs/2603.05367), sellers posting market-clearing prices from local demand, no auctioneer (#1106; trade SPEC, Origin market)

## Summary

ADR 0471 measures the tick map's stability radius as the mean growth over the second half of a
120-tick window. On the CI pack the 40-tick window means of the same perturbation spread by a
standard deviation of 3.1e-3 under E3 and 6.2e-3 under the off rule, so a 60-tick half has a
standard error of 2.5e-3 to 5.1e-3: more than the 2e-3 tolerance (P157) that the block tool of
ADR 0267 judges stability by. RFC 0426 recorded 0.998 and #1012 read 1.0022 for the same mode; over
600 ticks it grows 1.0004 a tick and ends at 0.84 of its start. This RFC lengthens the window of
the radius and reports the radius's resolution beside it. It amends ADR 0471; ADR 0472 (reported,
not scored) is unchanged.

## Decisions

### D1. Over what window is the radius measured, and is its resolution reported?

Options:

- A. The radius over at most 600 ticks (the second half, 300 ticks), with its resolution: the
  standard error of the mean log growth of the 40-tick windows of that half, reported as a factor
  beside the radius. The ablation radii and the tick-length check stay at 120 ticks: they explain
  the mode and are not read against 1. On the CI pack under E3 the standard error falls to 8e-4 as
  reported (1.1e-3 by the whole run's spread); the diagnostic takes 262 s against 222 s.
- B. Everything over 600 ticks. The ablations and the tick-length check would cost five times
  their ticks for numbers no one reads against 1.
- C. Keep 120 ticks and report the resolution. Honest, but a reading of 0.998 or 1.002 then says
  only that the radius is near 1.
- D. Run until the standard error falls under P157, with a cap. Exact in intent, but the cost of a
  flagship step then depends on the mode, and the window estimate is itself a lower bound where
  the windows are correlated.

Recommendation: A, because it brings the E3 reading under P157 at a fifth more time, keeps the
explanatory parts at their present cost, and states the resolution so a reading near 1 is not
taken as a verdict (the off rule's oscillating mode is still at about 2e-3 by the whole run's
spread).

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-05.
Row: ADR 0572

## Results

CI pack calibrated at main 0e20a48, run at main 9c60b1b with this change
(`cargo test --release -p ceteris-calibrate --test stability_radius -- --ignored --nocapture
stability_radius_of_the_switch_set`):

- e3: 1.0004 per tick, same sign, 600 ticks, resolution x/ 1.0008. Mode local 0.84, LVA 0.72,
  SVN 0.23 (services, construction, electricity).
- off: 0.9996 per tick, same sign, 600 ticks, resolution x/ 1.0009 (RFC 0393's 0.9921 at 120).

## Spec changes

- 15.7, Free-moment gates: the radius is measured over 600 ticks and reported with its
  resolution (ADR 0572, amends ADR 0471).
- Trade SPEC, Money-anchored rule: the CI-pack E3 radius after RFC 0426's caps restated at the
  new window (ADR 0572).
