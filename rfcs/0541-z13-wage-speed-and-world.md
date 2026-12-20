# RFC 0541. Z13 (T1): the wage rule and the criterion stand; the test moves to a Marshall-Lerner world at the fitted wage speeds

Status: accepted
Date: 2026-12-20
Design sections: none (the toy zoo is outside the spec: `reports/toy-models-and-literature-baseline-2026-11-11.md`)
Release: 1.0, P5a follow-up (#1201)
Research: [Z13 (T1) under the E3 package: the trough against the wage rule's speed](../docs/research/z13-wage-speed-2026-12-20.md)

## Summary

T1 (zoo Z13) is not met under the E3 package (RFC 0455): country 1's output falls to 0.936 of
the twin at tick 11 on the two-island toy. #1201 asked whether T1's pass criterion or the wage
rule is wrong. The study measured the trough over kappa_w (P39), delta_w (P40) and eta (P41).
The trough follows the effective downward speed (1 - delta_w) kappa_w: T1's output floor of 0.95
is met from 0.1 a month, inside the priors (kappa_w 0.1 at delta_w 0, 0.15 at 0.25), and missed
at the starting values (0.05). The tick-99 event is the wage floor of ADRs 0566 to 0568 starting
to bind, as specified. T1's premise (country 0 runs the deficit) and its sign rule (one
overshoot) fail at every speed: the barrier gives country 0 a surplus at impact and the gap
changes sign 4 to 6 times, because the two islands violate the Marshall-Lerner condition, which
the B1 study had already shown for this world.

## Decisions

### D1. Is T1's criterion or the wage rule wrong?

Options:

- A. Neither. The wage rule's dip is its specified rigidity and its floor event its specified
  floor; T1's numbers stay as fixed before the first run. The two-island world is recorded as
  unable to test T1, since its premise fails there for a structural reason (inelastic import
  demand), and Z13 is graded on a world where Marshall-Lerner holds, at the fitted P39 and P40.
  Until both exist, Z13 reports and is not gated.
- B. The wage rule: raise the starting kappa_w or lower delta_w so the toy passes. Tunes two
  pre-registered free parameters (V14 targets P39; P40 is fitted to Grigsby, Hurst and Yildirmaz
  2021) to one toy, against the calibration's role, and the premise and sign rule would still
  fail.
- C. The criterion: lower T1's output floor or allow more sign changes. Changes a pass criterion
  after seeing the result, with no evidence that 0.95 or one overshoot is wrong for a world where
  the test applies.

Recommendation: A, because the evidence points at the world, not at either rule: the premise
fixed before the first run fails at every point of the grid, for the elasticity reason the B1
study derived, so no wage speed can make the two islands a price-specie test, and the output
trough is a function of parameters the pre-registered calibration sets.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-20.
Row: none (no spec text; the zoo is outside the spec).

## What grading Z13 needs

- A two-country toy where each traded good has several origins at a trade elasticity near the
  fixture's theta, so the import demand elasticities sum above 1, with T1's premise, half-life,
  sign and output rules unchanged.
- The fitted P39 and P40 (the E2 search and the P9 calibration), read from the calibration, not
  set in the test.

## Follow-ups

- Build the Marshall-Lerner two-country world and grade Z13 on it at the fitted P39 and P40
  (#1643).

## Spec changes

None.
