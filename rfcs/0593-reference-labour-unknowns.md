# RFC 0593. The reference carries labour as an unknown where margins are thin

Status: accepted
Date: 2026-12-24
Design sections: 19
Release: 1.0, P3 gate item 6 (#1702, #171)
Research: [Iraq without capital: why the reference stops at month 204, and labour as an unknown](../docs/research/reference-thin-margins-2026-12-24.md)

## Summary

The tariff comparison's reference stops on the full pack on the way to month 204. The pack's drift
takes 99.98% of Iraq's capital by then, wages there fall by orders of magnitude, and some prices are
input cost to six digits. ADR 0924 reads output off those prices, and its acceptance test then asks
for more digits than an f64 holds. This RFC makes the labour of such enterprises an unknown, with zero
profit at the margin as its equation, the form of mixed complementarity models. The economy and the
1e-10 tolerance on its equations are unchanged.

## Decisions

### D1. How does the continuation solve cells whose price is almost all input cost?

Options:

- A. Keep ADR 0924 and accept ln(D / Q) up to rounding error times the output's elasticity. The fixture
  gets from t 0.37 to 0.44 and stalls again, because finite differences see the same noise.
- B. Labour of enterprises with thin margins as an unknown, ln(MC(L) / p) = 0 as its equation (Mathiesen
  1985; Rutherford 1995). Replaces ADR 0924's reading and its second acceptance test.
- C. The enterprise's output as the unknown. It solves the thin cases in twice the points, does not
  cover cells near capacity, where cost has no bound in output, and stops on the country that dies
  out.
- D. Extended precision throughout. Slower by an order of magnitude, and it moves the edge further out
  without removing it.

Recommendation: B, because output, labour and cost lose no digits at given labour from the shutdown
edge to capacity, and it solves every case A and C do and the ones they do not.

Decision: B, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1032

### D2. When is a Newton step accepted?

Options:

- A. When the residual's 2-norm falls (now). As a country dies out, its scale is a nearly singular
  direction, and steps of 4e-3 along it are cut to nothing.
- B. As A, or when the next correction at the same Jacobian is at most half the step, the natural
  monotonicity test (Deuflhard 2004).

Recommendation: B, because it measures the distance to the root and not the residual's scale, and costs
one linear solve only where A would cut the step.

Decision: B, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1033

## Spec changes

- 19 (performance rules): labour as an unknown where margins are thin (ADR 1032, replaces ADR 0924).
- econ SPEC, GE reference model: which enterprises, the unknown, its equation, step acceptance (ADRs
  1032, 1033).

## Tests

- `ceteris-reference` `tests/continuation.rs`: a country with Iraq's labour share and drift is solved
  (`continuation_follows_a_country_that_loses_its_capital`); before, the step fell below its minimum at
  t 0.389.
- `ceteris-reference` `tests/continuation.rs`: ADR 0924's case, a country whose outputs fall to 1e-33 of
  base, is still solved (`continuation_follows_a_country_that_shrinks_to_nothing`), unchanged.
- `ceteris-reference` `model.rs`: marginal cost at given labour is the wage over labour's marginal
  product and inverts labour demand (`marginal_cost_inverts_supply_down_to_the_shutdown_price`).

## Follow-up

The drift itself (#1715). A capital stock at 2e-4 of its 2000 level is not a forecast of Iraq, and the
backtest fixed for it, run on 2026-12-24, finds no rule for the capital drift that beats having none.
