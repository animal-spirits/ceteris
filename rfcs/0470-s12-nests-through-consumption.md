# RFC 0470. S12 nests V1 through the consumption rule

Status: accepted
Date: 2026-12-12
Design sections: 8.6, 17.2 (S12); applies ADRs 0021 and 0590
Release: 1.0, P5 (with money and banks, where 8.6's rule is calibrated); #1213
Research: [S12 and V1 nesting: the loop runs through household spending](../docs/research/s12-nesting-consumption-2026-12-12.md)

## Summary

With S12 on, V1's frictionless fixture cycles above a sourcing half-life of 2 to 4 months
(#1213), so ADR 0590's default change cannot pass. The cycle is an income loop: under 8.6's P2
stand-in (m = 1, lambda = 0) households spend their whole balance, and a price move feeds back
into next tick's spending one for one. A probe of 8.6's own buffer-stock rule nests S12 at 30.6
and 48 months whenever the impact propensity m is 0.5 to 0.7 with lambda 0.02, inside P37's
prior, and fails at m = 1 however slowly income is smoothed. The price rule and P53 need no
change. This RFC places S12's nesting on 8.6's calibrated rule and fixes the pass criterion now,
before that calibration runs.

## Decisions

### D1. Where is S12's V1 nesting failure fixed?

Options:

- A. The price rule: a bound on kappa1 times the half-life, or a rule that reads the short-run
  elasticity. A global kappa1 bound fails V1's 1% at instant sourcing, and target-weight
  pricing and gain caps by good type did not nest (#1213).
- B. P53: cap the half-life near 2 months. Contradicts P53's prior of 12 to 48 months and the
  CI pack's fit of 30.6.
- C. 8.6's consumption rule: S12's default change waits until 8.6's buffer-stock rule runs at
  P37's calibrated values (P5, with money and banks), and its V1 nesting is tested under that
  rule. S12 stays off until then (ADR 0590 unchanged).
- D. As C, but calibrate P37 now, ahead of money and banks. The intertemporal MPCs that
  discipline P37 are measured against the monetary and fiscal responses P5 builds.

Recommendation: C, because the probe places the loop in household spending, a rule with an
impact propensity below one nests S12 inside P37's prior with P03 and P53 unchanged, and the
spec already schedules that rule's calibration with the evidence that disciplines it.

Decision: C, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-12.
Row: ADR 0667

### D2. What pass criterion does S12's nesting test use?

Options:

- A. None fixed now: set it when P37 is calibrated. Leaves the criterion to be chosen after the
  results are seen.
- B. Fixed now. Under 8.6's rule at P37's calibrated values, with S12 on at the full pack's
  fitted rate and again at 48 months (the top of P53's prior), V1's frictionless fixture holds
  prices within V1's 1% of the reference over ticks 1100 to 1200, and the default fixture's
  sticky and instant runs differ by at most 1% in every price at tick 1200. Balances start at
  the rule's steady state. This joins ADR 0590's conditions for S12's default change.

Recommendation: B, because a pass criterion is fixed before the run (development laws), and the
1% is V1's own tolerance.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-12.
Row: ADR 0668

## Not decided here

P37's values. The probe shows m = 1, the top of P37's prior, does not nest S12; P37 is still
calibrated to intertemporal MPCs, and a calibration that fails D2's test goes to an RFC. The
P4 gate's short-run free moment, failing with S12 off (RFC 0460), stays with the lead.

## Spec changes

- 8.6, consumption and saving: the P2 stand-in does not nest S12; S12's nesting is tested under
  the calibrated rule (ADR 0667).
- 17.2, S12: the default change also needs D2's nesting test under 8.6's calibrated rule
  (ADRs 0667, 0668).

## Pass criteria

`ceteris-rows check` passes, and no golden moves (no code path changes).
