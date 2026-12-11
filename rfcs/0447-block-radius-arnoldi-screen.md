# RFC 0447. An Arnoldi screen before the block radius measurement

Status: accepted
Date: 2026-12-11
Design sections: 8.2
Release: 1.0, P3 (#1090)
Research: [A cheaper block stability check: an Arnoldi screen before the power measurement](../docs/research/block-radius-krylov-screen-2026-12-11.md)

## Summary

Every coupled block's limits are decided by whether its map's spectral radius, measured as the
growth rate of its iterates over the second half of 4,000 ticks, is at most 1 + P157 (ADR 0267;
the scale of ADR 0598, the stock and anchored limits of ADRs 0574 and 0591). A run whose
parameters differ from the calibration's measures its limits again (ADR 0596), so each ensemble
member makes thousands of these measurements, and they dominate the P3 gate's CI time (#1121).
This RFC screens each decision with 60 Arnoldi steps from the same start vector: a map whose
largest Ritz value is at most 1 + P157 - 0.015 is stable, and every other map is measured as
before. The criterion, the reference measurement and P157 are unchanged, and on the CI pack the
stored limits are reproduced bit for bit, in 4.35 s against 90.2 s in the default mode.

## Decisions

### D1. How is a block's stability decided at less cost?

Options:

- A. Keep the 4,000-tick power measurement for every decision.
- B. Shorten the power measurement: 21 to 33 decisions per member differ from 4,000 ticks at 500
  to 2,000 ticks on the CI pack, so limits change.
- C. Decide from the Ritz values of a fixed number of Arnoldi steps alone: 2 to 18 decisions per
  member differ at 60 steps, so limits change.
- D. A two-sided screen: Arnoldi decides well below and well above the threshold, the power
  measurement in between. Ritz values of a non-normal map can lie outside its spectrum: one
  stable pass of 13,490 showed a Ritz radius 5.2e-2 above its radius, so one member's limits
  would change.
- E. A one-sided screen: Arnoldi may only call a map stable, well below the threshold; every other
  map is measured by the power measurement as before.

Recommendation: E, because it is the only option that kept every decision on all 13,490 traced
passes and reproduced the stored limits exactly, and it still runs the power measurement on
fewer than half the passes of the ensemble members and on far fewer at the defaults.

Decision: E, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0612

### D2. How many Arnoldi steps, and how wide a band?

Options:

- A. 40 steps: the Ritz radius understated the measured radius by up to 1.5e-2.
- B. 60 steps and a band of 0.015, twice the largest understatement seen at 60 steps (7.5e-3):
  44% of member passes go to the power measurement.
- C. 60 steps and a band of 0.010 (1.3 times the largest understatement): 28% go to the power
  measurement.
- D. 80 steps: the largest understatement falls only to 6.0e-3, at a third more Arnoldi work.

Recommendation: B, because a twofold margin over the worst case seen keeps the decisions safe on
packs and parameters not yet traced, at a modest cost over C. The step count and band are
numerical constants of the measurement, as ITERATIONS and BISECTIONS are; they decide no limit
the power measurement would not, so they are not registered in Section 17.

Decision: B, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0612

## Spec changes

- specs/trade/SPEC.md, block stability: the measurement is screened by 60 Arnoldi steps with a
  band of 0.015 below 1 + P157, and the screen calls no map unstable (ADR 0612).
