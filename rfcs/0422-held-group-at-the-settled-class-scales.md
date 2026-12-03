# RFC 0422. A group held at its nu bracket is judged at the settled class scales

Status: accepted
Date: 2026-12-03
Design sections: 17.1 (P180); ADRs 0376, 0387, 0514
Release: 1.0, P4 (#972, from the solver stress sweep over epsilon on the CI pack)
Research: none in the repository; the sweep is in #972

## Summary

The border fit gives a typed error for a group whose target share lies outside its shares over
the nu bracket: too little cost when the share at the top of the bracket is still above the
target, infeasible when the share at nu 0 is already below it (ADR 0387). Inside an epsilon trial
that error was returned from the trial's first border fit, which runs with every class at scale 1,
before the class-scale step gives a class with pinned groups its s_c (ADR 0376). A clamped class's
s_c moves every group's share through the data state, so the verdict was taken at a state that is
not the fitted one. On the CI-pack world, with targets made at epsilon 0.4, class 0 at true s_c 0
and nu [0.15, 0.6, 0.35, 0.2, 0.5], `fit_epsilon_at` fails at epsilon 0.8 and 1.5 with too little
cost on group 4 (target 0.156135; 0.156255 at nu 10 for epsilon 0.8), though the true scales
[0, 0.5, 0.5, 0.5, 0.5] at epsilon 0.8 meet every target. In the full search the same error
counts as too little cost and moves the search toward a larger epsilon, the wrong way. This is
the defect of RFC 0409 (ADR 0514) for the group-level verdict; this RFC moves it to the same
place.

## Decisions

### D1. Where is a group held at its nu bracket judged in the epsilon fit?

Options:

- A. Once, at the settled class scales: the border fit returns the fit with each held group at
  its bracket end, the trial and the class fit carry on with the theta_2 refit and the class-scale
  step, and the first held group's typed error (too little cost or infeasible, unchanged) is
  returned only when no scale moved in that pass. A trial with no held group is bit-identical, so
  trial caches stay valid. A group that is still outside its shares at the settled scales fails as
  before, typed, a few passes later.
- B. Too little cost at the settled scales, infeasible at once: the infeasible verdict is taken at
  a state that is not the fitted one too, since a smaller s_c raises a group's share at nu 0; B
  keeps half of the defect.
- C. As today, at the first border fit of each trial and class-fit pass: the trial and the full
  search judge the unit-scale state, which fails the case above and steers the search wrong.

Recommendation: A, because a verdict about the model is taken at the state the fit reports, as
ADR 0514 does for the class at scale 0; A keeps ADR 0387's two typed errors and their tolerances.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-03.
Row: ADR 0552

## As built

`ceteris_calibrate::border::fit_border_nu_holding` returns the fit and the held groups' errors;
`fit_border_nu_seeded` keeps its contract by returning the first of them. `epsilon::trial` and
`epsilon::fit_class_scales` call the holding form and return the first held error only once their
scales have settled. Test `a_group_at_its_nu_cap_is_judged_at_the_settled_class_scales` (test
fixture: class 0 at s_c 0, group 1 at nu 9.9, targets made at epsilon 0.4, fitted at 0.8) fails on
main with the trial's too-little-cost error and recovers scales [0, 0.5, 0.5, 0.5, 0.5] to 1e-6
with the change.

On the CI-pack case of the summary, with the change the fit at epsilon 0.8 no longer stops at the
unit-scale verdict and carries on with class 0's scale step; its end state is recorded on #972. At
epsilon 0.2 the same case recovers [3.7e-7, 2, 2, 2, 2] on main, the truth times 0.4 / 0.2, with
no group held, so the change leaves it bit-identical.

Negative result: on the fixture, with group 4 instead at nu 9.9, the fit now carries on past the
unit-scale verdict and ends in the unbalanced Sinkhorn's non-convergence at class 0's scale 2.6e-6,
a typed error at the fitted state where main gave too little cost at the wrong one. Whether the
trial should stop that class at a floor is a separate question, #973.

## Spec changes

- Spec 17, P180: a group's typed error is taken at the settled class scales too (D1, ADR 0552).
