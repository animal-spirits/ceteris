# RFC 0427. Reference counterfactuals solved by continuation from the base economy

Status: accepted
Date: 2026-12-04
Design sections: 19 (GE reference model); econ SPEC GE reference model
Release: 1.0, P5 (#992; reference for #989 and the border x10 criterion, ADR 0090)
Research: [reference-border-continuation-2026-12-04.md](../docs/research/reference-border-continuation-2026-12-04.md)
(#992)

## Summary

On the CI pack the reference GE solver converges from the data state up to border x2.2 and fails
past it, and warm starts from solved neighbours fail too. The cause is the solver: its
unpreconditioned GMRES stalls, and a warm start lands where one Slovenian sector's output is
exactly zero. The border shock changes only the crossings' k and inv_loss, as a power law in the
multiplier, so the counterfactual can be reached by continuation from the solved base economy.
With a tangent predictor and a block-preconditioned corrector, the continuation tracks the branch
past x2.2 to x2.267 (border x3, x5 and x10 all stop there). The branch then ends: value added per
unit in one Slovenian province reaches zero at about x2.28, and with employment held at the
natural rate its wage goes to zero (ln w diverges like ln(2.28 - m)). So at x3, x5 and x10 the
reference model has no equilibrium: this is non-existence under its full-employment closure, not
solver failure. Whether the closure should admit unemployment there is a model question, filed
as #993.

## Decisions

### D1. How the reference solves a counterfactual Newton cannot reach from the data state

Options:

- A. Natural-parameter continuation from the solved base economy: the crossings' k and inv_loss
  move geometrically in t from 0 to 1 (t is the border multiplier m^t, exact for the border
  shock); each point is a tangent predictor (J dx/dt = -dF/dt) and a Newton-Krylov corrector with
  GMRES right-preconditioned by the Jacobian's province blocks; the step in t adapts; when the
  step falls below a floor the solve errs with the last t and the unknown moving fastest along
  the branch, which tells the branch's end from a solver failure. Used only for economies that
  differ in k and inv_loss; anything else errs.
- B. Pseudo-arclength continuation: passes turning points, at the cost of an extra unknown and a
  bordered system. The CI pack's branch ends in a divergence (ln w to minus infinity), not a
  turning point (fit exponent 1.0 against 0.5, SSE 0.003 against 0.23), so B gains nothing here.
- C. Keep Newton-Krylov from the data state with the tatonnement fallback: no answer past x2.2
  and no way to tell non-existence from failure.
- D. Precondition the direct solve only: fixes the GMRES stall but not the warm start's zero
  output, and still cannot locate where the equilibrium ends.

Recommendation: A, because it is the standard tool for following a root through a parameter
(Allgower and Georg, Introduction to Numerical Continuation Methods, 2003, ch. 2), it is exact
for this shock, it reaches the direct root where both converge (fixture x2, within 1e-8), and its
failure is informative: it stops at the branch's end and names the diverging unknown. B can
replace it if a later pack shows a turning point.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-04.
Row: ADR 0565

## Findings

- CI pack, border x3, x5 and x10: no reference equilibrium on the branch from the base. The
  branch ends near x2.28 (wage fit) to x2.29 (value added per unit extrapolated), at Slovenia's
  province 1189; the solves stop at x2.262 to x2.267.
- The agent model's x10 failure in #989 is the same squeeze seen dynamically.
- The closure question goes to #993: research and an RFC before any model change.

## Spec changes

- spec 19, GE reference model: counterfactuals Newton cannot reach from the data state are solved
  by continuation from the solved base (ADR 0565).
- econ SPEC, GE reference model: the continuation, its predictor, corrector, preconditioner, step
  control and stop; where the CI pack's branch ends and why (ADR 0565).

## Tests

- `ceteris-reference` `tests/continuation.rs`: the blend is the two economies at its ends and the
  border multiplier m^t between (`blend_moves_the_border_geometrically`); border x2 on the
  fixture reaches the direct root within 1e-8 (`continuation_reaches_the_direct_root`); economies
  with different crossings are refused (`continuation_needs_the_same_crossings`).
