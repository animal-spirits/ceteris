# RFC 0417. A soft clamp for the smoothed step clip

Status: accepted
Date: 2026-12-03
Design sections: 15.2, 15.7; inference SPEC Methods (calibration-build smoothing)
Release: 1.0, P2 (Branch A)
Research: the first run of ADR 0530's bias check, issue #227

## Summary

ADR 0530 (RFC 0416 D1) turned every step clip `clamp(x, -c, c)` of the smoothed calibration
build into `c tanh(x / c)`, ADR 0096's form, and fixed before any run a bias budget: the
temperature `tau` of the soft rationing is the largest of 1e-2, 1e-3 and 1e-4 at which posted
prices and wages after 12 ticks of the P2 golden scenario from tick 24 stay within 1e-3 relative
of the release build. The first run failed it at every temperature: the largest relative gap was
1.633e-3 at `tau` = 1e-2, 1.620e-3 at 1e-3 and 1.620e-3 at 1e-4 (main b59872b plus the RFC 0416
branch, 2026-12-03). The gap does not shrink with `tau` because the tanh clip's bias does not
depend on it: `c tanh(x / c) = x - x^3 / (3 c^2) + ...` moves every step, binding or not, by an
amount no setting controls. This is a negative result for ADR 0096's form; the budget stands.

## Decisions

### D1. The smoothed form of the step clip

Options:

- A. A soft clamp at the same temperature: `clip_tau(x, c) = smax(-c, smin(c, x))` with
  `smin(a, b) = -tau ln(e^(-a / tau) + e^(-b / tau))` and `smax(a, b) = -smin(-a, -b)`, `tau` in
  the step's own units (log price or log wage per tick), the same `tau` as the rationing. Inside
  the band it differs from `x` by at most `tau e^(-(c - |x|) / tau)`, at a bound by at most
  `tau ln 2`, so one temperature controls the whole smoothing bias and ADR 0530's budget and
  ladder apply unchanged. The rest of ADR 0530 stands.
- B. Keep `c tanh(x / c)` and widen the budget to the measured gap.
- C. Keep `c tanh(x / c)` and drop the budget.

Recommendation: A, because it keeps the criterion fixed before the run and replaces the one part
of the method the run showed to be uncontrolled, with a form whose bias the existing temperature
bounds; it is also the form ADR 0530 already uses for rationing. B changes a pass criterion after
seeing the result, which law 3 forbids without a reason other than the result, and C leaves the
bias of every calibration gradient unbounded.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-03.
Row: ADR 0533

## Spec changes

- inference SPEC, Methods (calibration-build smoothing): the step clip is the soft clamp at `tau`
  (amends ADR 0096's form and ADR 0530's clip; the budget is unchanged).
