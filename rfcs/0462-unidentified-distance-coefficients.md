# RFC 0462. A class distance coefficient the flows do not identify is named, not matched

Status: accepted
Date: 2026-12-11
Design sections: 17.1 (P179); ADRs 0272, 0412, 0415, 0636
Release: 1.0, P4 (#1211, from #973)
Research: [coefficient-identification-2026-12-11.md](../docs/research/coefficient-identification-2026-12-11.md)

## Summary

The epsilon class fit (ADR 0415) matches each theta class's model distance coefficient to the
data's, both PPML on pair flows with exporter and importer effects, ln distw and contiguity. Our
IRLS steps solve with a pseudo-inverse, so a design in which the country effects absorb ln distw
returns the minimum-norm coefficient without an error. On the #973 case class 4's coefficient
rests on flows of 1e-11 to 1e-30 against 2e7 at home, below what a double resolves; the fit then
reports that the class is "still above the data's", which reads as a model that cannot reach the
data. On the `tests/epsilon.rs` fixture class 4 trades among three countries, where a symmetric
distance is always absorbed by the effects, so the tests matched a number the flows do not
determine. This RFC adds an identification test at the scaling's resolution and says what the fit
does with a class that fails it.

## Decisions

### D1. When is a class's distance coefficient identified?

Options:

- A. When ln distw has a residual on the exporter and importer effects and contiguity over the
  rows the fit can see: a flow v with total + v == total in IEEE 754 double arithmetic, total the
  class's international flow, is zero; the rows of an exporter or importer with no positive flow
  are dropped (separation, Correia, Guimaraes and Zylkin 2019, as `ppml::active` does); and the
  residual norm, relative to ln distw's norm about its mean, must exceed the row count times
  machine epsilon (the tolerance of numpy's `matrix_rank`). No constant is tuned.
- B. A fixed floor on the flows or on the flow share. It needs a constant chosen against the
  cases we happen to run.
- C. No test, as now: the pseudo-inverse's minimum-norm value is matched as if it were data.

Recommendation: A, because it is the rank condition of the regression itself at the resolution
of the arithmetic every sum in the fit uses, so it names exactly the coefficients no flow the fit
matches can move, and needs no threshold that would want an RFC to change.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-11.
Row: ADR 0644

### D2. What does the class fit do with a data coefficient that is not identified?

Options:

- A. The class gets no target: it keeps the trial's s_c, like a class without goods, and the
  progress names it with the rows its coefficient rests on.
- B. Stop the fit with an error. A class of three countries then stops every fit it is in, though
  the other classes are identified.
- C. Match the minimum-norm value, as now.

Recommendation: A, because a coefficient the data do not determine carries no information on the
class's scale, and the other classes' fits do not depend on it.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-11.
Row: ADR 0645

### D3. What does it do with a model coefficient that is not identified?

Options:

- A. Test it where the fit accepts a value: at a class's root, of the scalar and the joint
  search, and at the bracket's top when the target is missed there. An unidentified coefficient at
  a root is a named error; at the top on a miss it replaces the "still above the data's" error
  with one that names the class as not identified and the rows it rests on. A miss on an
  identified coefficient keeps its message.
- B. Test it at every probe of the Brent and Newton searches. That stops searches whose bracket
  ends sit on a share's floor (the held groups of #973) before they reach a value.
- C. No test, as now.

Recommendation: A, because it judges the values the fit reports and leaves the searches'
paths unchanged.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-11.
Row: ADR 0646

## As built

`ceteris_reference::ppml::identification` returns the rows, exporters, importers, flow share and
residual a coefficient rests on and whether it is identified (D1).
`ceteris_calibrate::epsilon::Gravity::identification` applies it to the class coefficient. The
class fit tests a class's identification before it estimates the data coefficient, so a class
with no international flow is held like any other, and holds a class whose data coefficient is
not identified at the trial's s_c and prints it (D2); with no target it gets no held-out check
in `fit_epsilon_at` (#1224); `coefficient_root` and `joint_root` test the coefficient at the value they accept and name
an unidentified one (D3). Progress lines for a fitted class add the rows its coefficient rests on.
Unit tests: `distance_is_identified_on_resolved_gravity`,
`flows_below_the_sums_resolution_identify_nothing`,
`a_regressor_collinear_with_the_others_is_not_identified`.

Oracle change. Two tests of `tests/epsilon.rs` set class 4's truth at another epsilon than the
data's: `a_group_at_its_nu_cap_is_judged_at_the_settled_class_scales` (1.0 to 2.0) and
`a_below_zero_step_off_the_root_is_no_verdict` (1.0 to 3.75). The old oracle asserted that the fit
recovers class 4's s_c, but class 4 trades among three countries, where the effects absorb a
symmetric distance exactly (residual 0): the value both model and data computed was the
pseudo-inverse's, and the tests passed because both sides took it the same way. Under D2 the class
keeps the trial's s_c, so the truths are now the trial's, and the tests still check the
identified classes 0 to 3 as before. The #973 test,
`a_class_unidentified_on_its_share_floor_gets_the_class_fits_verdict`, asserted the old error; it
becomes `a_class_unidentified_on_its_share_floor_keeps_its_scale`, which asserts that class 4 is
named as not identified on 2 pairs of 1 exporter and 2 importers, keeps s_c 1, and that classes 0
to 3 fit their truth times 0.4 / 0.8 within 1e-5 (they land within 1.7e-6).

No identified class changes: its values and messages are as before. The CI pack runs with no
epsilon fit; the next full-pack fit prints each class's identification.

## Spec changes

- Spec 17, P179: a class whose data distance coefficient is not identified at the scaling's
  resolution keeps the trial's s_c and is reported (D1, D2, ADRs 0644, 0645); an unidentified
  model coefficient at a root or at the bracket's top is an error (D3, ADR 0646).
