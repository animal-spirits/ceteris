# RFC 0559. The reference reads a cell near its shutdown edge from its marginal cost

Status: accepted
Date: 2026-12-23
Design sections: 19
Release: 1.0, P3 gate item 6 (#1702, #171)
Research: [A country shrinking to nothing: the reference near its shutdown edge, and the floor that takes it there](../docs/research/reference-shutdown-edge-2026-12-23.md)

## Summary

The tariff comparison's reference (RFC 0557) stops on the full pack on the way to month 204. On the
fixture and the CI pack the same stall appears where one country's output shrinks toward zero: with
sigma_FL below 1 supply stops at a positive price, ln Q falls without bound just above it, and the
continuation's step shrinks with the distance to that edge. This RFC reads the equation of a cell
near the edge as price against marginal cost, which is smooth down to no output and has the same
root. The model, the tolerance and every pass criterion are unchanged.

## Decisions

### D1. How does the continuation pass cells whose output dies out?

Options:

- A. Keep ln(D / Q) and lower the least step. The step falls with the gap to the edge, so the number
  of points grows without bound as output falls.
- B. Raise the floor under D and Q (1e-12 of base size), so a dying cell's equation flattens sooner.
  It changes the equations near the edge and leaves the cell's price undetermined past it.
- C. For cells below a hundredth of their base employment at the point, ln(MC(D) / p), MC(D) the
  enterprise's marginal cost at the output demanded. The same root (p = MC(D) where Q = D), finite
  and sloped on both sides of the edge. A point is accepted only when ln(D / Q) also meets the
  tolerance in every market.
- D. A mixed complementarity with idle cells at p <= MC(0). A cell is never idle at a root here
  (CES demand is positive at any price), so its extra branch is never used.

Recommendation: C, because it removes the singularity instead of approaching it, changes no root,
and solves the stalled cases in fewer points.

Decision: C, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0924

## Spec changes

- 19 (performance rules): the reference's continuation reads cells near their shutdown edge from
  their marginal cost (ADR 0924).
- econ SPEC, GE reference model: the equation near the edge and when it applies (ADR 0924).

## Tests

- `ceteris-reference` `model.rs`: the marginal cost inverts supply, and at no output is the price
  where supply stops (`marginal_cost_inverts_supply_down_to_the_shutdown_price`).
- `ceteris-reference` `tests/continuation.rs`: a country that shrinks to outputs of 1e-33 of base is
  solved (`continuation_follows_a_country_that_shrinks_to_nothing`); before, the step fell below its
  minimum at t 0.973.

## Follow-up

The wage floor grows with the drift's whole A multiplier, capital deepening included, faster than
labour's marginal product can; past a point the reference has no equilibrium (study). That changes the
agent model too and is its own RFC.
