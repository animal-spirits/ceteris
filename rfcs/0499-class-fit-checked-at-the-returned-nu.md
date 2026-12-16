# RFC 0499. A settled class fit meets its data at the nu it returns

Status: accepted
Date: 2026-12-14
Design sections: 17.1 (P179); ADRs 0415, 0635, 0646
Release: 1.0, P3 (#1256, from the review of #1212)
Research: none (a check on an existing target; the evidence is the fixture run recorded below)

## Summary

The epsilon class fit (ADR 0415) settles each class's s_c at the root of its model distance
coefficient against the data's, jointly with the nu of its groups, then returns the class
coefficients read at the nu of the pass's border fit. Since ADR 0635 the border fit meets a group
on its share's floor at the shifted target, share = target + MET_REL target, where nu is weakly
identified; the class's own root solves the unshifted target and can sit at another nu. Both meet
their share within MET_REL, so nothing stops the fit, and the returned coefficient can be far from
the data's: on the P2 fixture (targets at epsilon 0.4, group 3 at nu 9.9) the border fit holds
group 3 at nu 3.158, the class root at 9.9, and class 3 is returned at -41.18 against the data's
-67.08. The held-out check in `fit_epsilon_at` reads only a 2-SE band, so the trial passes. This
RFC makes the settled fit check what it returns.

## Decisions

### D1. What does the settled class fit do when a fitted class's returned coefficient misses its data?

Options:

- A. Check each class fitted to its coefficient at an interior root, at the returned state, and
  end in a named error that gives the class, its s_c, the model and data coefficients, the border
  fit's and the root's nu of its groups, and the probes of the band of D2. Classes that miss their
  data by design are not checked: capped by the share below the coefficient root, at P179's floor
  s_c = 0 or the bracket's top, fitted through theta_2 (RFC 0355 D3), or without a target
  (ADR 0645).
- B. Return each class's coefficient at the nu its root used. The trial's border fit and pooled
  coefficient are at the border fit's nu, so the class coefficients would describe a state the
  trial does not hold, and the gap would be hidden rather than named.
- C. No check, as now.

Recommendation: A, because the trial then holds one state and a class the returned state does not
fit fails loudly with the figures needed to trace it.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR 0763

### D2. Within what does a checked class meet its data?

Options:

- A. Within MET_REL of the data coefficient, or else when the coefficient at the returned nu,
  which falls as s_c rises, crosses the data's within s_c plus or minus 100 SCALE_TOL (1e-4) of the
  returned s_c, an end within MET_REL of the data's counting as at it. The band is what the solvers
  leave in s_c between the point a root was solved at and the point the trial is returned at: the
  root's resolution of 1 SCALE_TOL and the settle of 10 SCALE_TOL for each of the five class
  scales, 51 SCALE_TOL when a unit of another class's s_c and the nu that follow it move the
  coefficient no more than a unit of the class's own, doubled and rounded.
- B. MET_REL on the coefficient alone. Ordinary fits stop: the full search at epsilon 0.4000029
  returns classes 0 and 1 at 1.10e-6 and 1.12e-6 of the data's, just past it, because the trial is
  read at the scales its last pass began with.
- C. A band on the coefficient. It needs the coefficient's slope in s_c, which nothing bounds.

Recommendation: A, because it is stated in the unit the solvers bound and follows from their
tolerances, with no new constant fitted to the cases we run. The factor two over 51 is a margin,
not a measurement: the unit bound on the other classes' effect is an assumption the fixture
figures support, and a fit that breaks it fails loudly rather than passing.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR 0764

## As built

`ceteris_calibrate::epsilon::check_class_fit` runs at the settled return of `fit_class_scales`
on the classes `rooted` that pass: those whose joint root returned an interior s_c, and those on
the pinned path whose s_c is the coefficient root itself. `class_fit_met` is D2's criterion,
`CLASS_FIT_BAND` its half-width, documented with the derivation. The error is
`CalibrationError::ClassMismatch`. Tests: `a_class_fitted_at_another_nu_than_the_border_fits_is_a_mismatch`
(`tests/epsilon.rs`, the P2 fixture above, reaching the return through the floor branch) and
`a_settled_class_meets_its_data_within_the_solvers_band_of_s_c` (unit, the fixture's ordinary
and floor figures and the band's ends).

Every fit in `tests/epsilon.rs` was run with the check forced on: most classes land within 1e-7
of their data and pass on MET_REL; the worst ordinary gap is 2.8e-6 against band ends of plus or
minus 3.8e-5, about 7% of the band. Not run: the CI pack, which runs no epsilon fit, and the full
pack, whose next fit runs the check. A class on the pinned path after a joint root that went
below 0 uses nu 0 for those groups at its root while the border fit may hold them above `PIN_NU`;
no fixture reaches it, and a material gap there now stops the fit.

## Spec changes

- Spec 17, P179: a class fitted at an interior root meets its data coefficient at the returned
  nu, within MET_REL or by a root within 100 SCALE_TOL of its s_c, or the fit is an error (D1, D2,
  ADRs 0763, 0764).
