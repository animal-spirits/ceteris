# RFC 0409. A class short at scale 0 is judged at the settled state of the class fit

Status: accepted
Date: 2026-12-02
Design sections: 17.1 (P180); ADRs 0376, 0387, 0415
Release: 1.0, P4 (#930, from the solver stress sweep after #928)
Research: none in the repository; the sweep is in #930

## Summary

ADR 0387 makes a point of the epsilon fit that is short of its target share at zero friction a
typed error. In code the scale-0 verdict was taken inside each trial, at the trial's own settled
pass, and inside each class-fit pass. A trial holds the classes without pinned groups at scale 1;
their s_c is set only later, by the class fit at the pooled root (ADR 0415). So the trial judges a
state that is not the fitted one. On the P2 fixture, with targets made at epsilon 0.4 and two
classes at s_c 0 with their groups at nu 0, the trial fails at 8 of 13 epsilons, every one at or
above 0.39 and the true 0.4 among them, with relative misses of 1e-4 to 1e-3; the class fit then
recovers the true scales. Any trial that errors stops the search, so a premature verdict at a point
far from the root, such as the bracket end at 2, stops a fit whose root is fine. This RFC moves the
verdict to the one state the fit reports.

## Decisions

### D1. Where is a class short at scale 0 judged?

Options:

- A. Once, at the settled state of the class fit: until then a class short at scale 0 holds s_c 0;
  at convergence every class at s_c 0 whose groups nu cannot bring to target (clamped at nu 0, or
  at most `PIN_NU`) must meet its pooled target within `MET_REL`, else the typed error names the
  class and epsilon. A trial that solved before is bit-identical, so trial caches stay valid. A
  structurally infeasible input fails after the search rather than at the first trial: later, still
  typed.
- B. As today, in every trial and every class-fit pass: the search stops on states that are not
  the fitted one.
- C. In each trial, but with a looser tolerance: no tolerance separates a miss the class fit will
  close from a real one, and ADR 0387 forbids loosening to reach a result.

Recommendation: A, because the verdict is about the model at the fitted state, and only that state
is reported; A keeps ADR 0387's typed error and `MET_REL` unchanged.

Decision: A, recommended, under Antonio's standing instruction of 2026-11-30 (decide by
evidence, accepted now); Antonio may override.
Row: ADR 0514

## As built

`ceteris_calibrate::epsilon`: `solve_scale` returns 0 for a class short at scale 0 and takes no
`settled` flag; `check_short_at_zero` runs at the class fit's convergence (`fit_class_scales`) and
`floor_met` gives the verdict. Test `a_class_short_at_scale_zero_mid_fit_is_judged_at_the_settled_state`
(fails on main with the trial's infeasible error); `a_target_above_the_zero_friction_share_is_infeasible_not_too_little_cost`
still returns the typed error.

## Spec changes

- Spec 17, P180: the zero-friction error is taken at the class fit's settled state (D1).
