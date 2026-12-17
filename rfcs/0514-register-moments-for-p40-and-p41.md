# RFC 0514. Register moments for P40 and P41

Status: accepted
Date: 2026-12-17
Design sections: 17.1; specs/inference/PREREGISTRATION.md section 3
Release: 1.0, P9 (#745)
Research: none new; the evidence is the pre-registration's section 3 and the sources it cites

## Summary

The register (17.1) names, as the identifying moment of P40 delta_w, the "mass of nominal wage
changes at zero", and of P41 eta, "job creation and destruction rates". The model computes
neither. The wage rule moves a cell's wage down at the gain (1 - delta_w) kappa_w
(`crates/ceteris-econ/src/block.rs`), so a notional cut becomes a smaller cut, not a mass of
zeros (only delta_w = 1 gives zeros, and then every cut is one); and the employer unit is the
enterprise cell, so cell job flows understate establishment flows by the netting inside each
cell. The P9 pre-registration (registered 2026-11-30, section 3, #242) already fixed computable
moments for both, and `crates/ceteris-calibrate/src/speeds.rs` computes them: for P40 the share
of notional cuts still realised as cuts, against Grigsby, Hurst and Yildirmaz (2021); for P41
the Okun coefficient, against Ball, Leigh and Loungani (2017), with BLS Business Employment
Dynamics flows reported but not passed on. This RFC makes the register name the pre-registered
moments. No parameter range, pass band, code or golden changes.

## Decisions

### D1. Which moment identifies P40 delta_w?

Options:

- A. The pre-registered moment: among (cell, year) observations whose annual nominal wage change
  is negative in the paired delta_w = 0 branch, the share still negative at the calibrated
  delta_w, against cuts over (cuts + zero changes) in Grigsby, Hurst and Yildirmaz (2021); the
  model's lack of individual stayers is a marked shortcut.
- B. Keep the mass at zero and change the wage rule to produce exact zeros (a menu cost or a
  floor at zero per worker): a model change with no other use, made to fit a moment.
- C. Keep the register text and let the pre-registration override it: two normative texts that
  disagree.

Recommendation: A, because it is the moment the pre-registration fixed before any run, the model
computes it, and B changes the model to match a description rather than evidence.

Decision: A, recorded under Antonio's standing rule (law 9, ADR 0528), 2026-12-17.
Row: ADR 0800

### D2. Which moment identifies P41 eta?

Options:

- A. The pre-registered moment: the Okun coefficient (unemployment gap on output gap, annual, both
  HP-filtered with lambda = 100), US and the 20 advanced economies of Ball, Leigh and Loungani
  (2017); BLS BED job creation and destruction rates are reported, not passed on, since cell
  flows net out establishment churn.
- B. Keep job creation and destruction rates as the pass moment and scale cell flows up to
  establishment flows by a fitted factor: the factor would be a second free parameter fitted to
  the same moment.
- C. Keep the register text and let the pre-registration override it.

Recommendation: A, because Okun's coefficient is computable from cell employment and output,
rests on a long published panel, and keeps one free parameter for one moment.

Decision: A, recorded under Antonio's standing rule (law 9, ADR 0528), 2026-12-17.
Row: ADR 0801

## Spec changes

- 17.1, P40: identification is the share of notional cuts still realised as cuts (ADR 0800).
- 17.1, P41: identification is the Okun coefficient; BED flows reported only (ADR 0801).
