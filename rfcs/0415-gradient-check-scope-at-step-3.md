# RFC 0415. The scope of the P2 gradient check at RFC 0392 step 3

Status: accepted
Date: 2026-12-03
Design sections: 15.2, 15.7; inference SPEC Branch A, Invariants
Release: 1.0, P2 (Branch A)
Research: the measurement below, run on main with the step 3 code; issue #227

## Summary

ADR 0096 requires Dual gradients to match central finite differences under common random numbers
to 1e-6 relative on the P2 golden scenario, with `h = 1e-6 max(1, |theta|)`. It names neither the
outputs nor the horizon. RFC 0392 step 3 seeds the first parameters (the wage rule's speeds
`econ.kappa_w` and `econ.delta_w`, and the employment speed `econ.eta`) and runs the full release
tick generically; its primal is bit-identical to the release build over 12 ticks. Measured against
central differences from tick 24 of the P2 golden scenario, the worst relative gap per output block:

| Ticks, seed, h | price | wage | employment | employed | output | sales | income |
|---|---|---|---|---|---|---|---|
| 1, kappa_w, 1e-6 | 3.7e-8 | 1.4e-8 | 0 | 0 | 0 | 0 | 5.2e-3 |
| 1, delta_w, 1e-6 | 4.4e-8 | 6.5e-9 | 0 | 0 | 0 | 0 | 3.1e-1 |
| 1, eta, 1e-6 | 4.6e-8 | 0 | 4.7e-7 | 1.2e-6 | 6.8e-6 | 7.8e-6 | 2.3e-2 |
| 1, eta, 1e-4 | 5.4e-10 | 0 | 9.9e-9 | 1.8e-8 | 5.4e-8 | 7.1e-8 | 2.8e-4 |
| 3, delta_w, 1e-6 | 9.1e-8 | 7.4e-7 | 7.1e-3 | 4.9e-3 | 7.1e-3 | 1.0e-1 | 4.6e-2 |
| 12, kappa_w, 1e-6 | 5.9e-7 | 6.5e-6 | 1.6e-4 | 2.8e-5 | 1.6e-4 | 7.4e-4 | 5.9e-3 |
| 12, eta, 1e-6 | 5.4e-7 | 2.1e-5 | 1.6e-3 | 2.9e-4 | 1.6e-3 | 7.3e-4 | 2.4e-2 |
| 12, delta_w, 1e-4 | 2.0e-9 | 7.4e-8 | 8.9e-4 | 2.2e-6 | 4.0e-3 | 7.8e-6 | 3.3e-4 |

Posted prices and wages after one tick pass by a factor of 20 or more. Every other gap shrinks
about tenfold for each tenfold step in `h`: money rounds to 1e-4 units (`MINOR_PER_UNIT`) and the
ledger shadows hold that rounding at derivative 1 (ADRs 0473, 0479), so a difference at
`h = 1e-6` resolves rounding steps the tangent rightly ignores; the failure is in the reference,
not the tangent. Over 12 ticks some gaps also stop shrinking as `h` grows, which points to the hard
clips and capacity kinks that step 4 smooths (ADR 0096's `c tanh(x / c)` and softmax rationing).
Holding the criterion over all outputs and 12 ticks now would keep step 3 red for a reason step 4
exists to remove; widening the tolerance after seeing these numbers is what the laws forbid.

## Decisions

### D1. What the step 3 gradient check reads

Options:

- A. The step 3 check reads posted prices and wages after one generic tick from tick 24 of the
  P2 golden scenario, seeding `econ.kappa_w`, `econ.delta_w` and `econ.eta`, at ADR 0096's
  1e-6 relative to `max(1, |fd|)` and its `h`, unchanged; each seed must move some output.
  Rounded outputs (employment, output, sales, income) and the 12-tick horizon are recorded as a
  measured negative result, above. Their check moves to step 4, against the smoothed build and
  `ceteris-reference`, with its outputs, horizon and tolerance fixed on #227 before that run.
- B. Widen the tolerance by a rounding term chosen from these results.
- C. Keep the check over every output and 12 ticks and leave step 3 red until step 4.

Recommendation: A, because it tests what step 3 builds (the seeds and the generic tick) at the
criterion as written, keeps the failure on record with its cause, and leaves the wider check to
the step that removes the kinks; B changes a pass criterion after seeing results, and C blocks
the seeds behind work they do not need.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-03.
Row: ADR 0529

## Spec changes

- inference SPEC, Invariants: the Gradients row names step 3's outputs and horizon (ADR 0529).
- inference SPEC, Branch A tests: the check's scope and the measured negative result; the full
  check at step 4 (ADR 0529).
