# RFC 0452. The exchange-rate rule in the layer's convention: a policy-rate rise appreciates

Status: accepted
Date: 2026-12-11
Design sections: 9.2, 9.9
Release: 1.0, P5a (#1190)
Research: [The exchange-rate rule's rate convention: which way a policy-rate rise moves e_c](../docs/research/fx-rule-rate-convention-2026-12-11.md)

## Summary

The currency layer stores e_c as numeraire per unit of c (RFC 0366). The rule of system 231 was
written from ADR 0228's equation, which is uncovered interest parity only when e_c is c per
numeraire, so the two policy rates entered swapped: a policy-rate rise depreciated the currency
on impact, against ADR 0228's own test. The money SPEC attributed this to the anchoring
expectation; the study shows it is the convention. This RFC restates the rule in the layer's
convention. The position term, every run with monetary policy off, and ADR 0407's gate result
are unchanged.

## Decisions

### D1. The rule's form

Options:

- A. `e_c(t) = m_c(t-1) (1 + i_c) / (1 + i* + Gamma_c Q_c(t))`: the financier's excess return on
  holding c, (1 + i_c) E[e_c(t+1)] / e_c(t) - (1 + i*), equals Gamma_c Q_c, with e_c numeraire per
  unit of c. Parity, ADR 0228's tests and Gabaix and Maggiori (2015) hold; a deficit still
  depreciates.
- B. Store e_c as c per numeraire, so ADR 0228's equation holds as written: changes the ledger's
  conversions, the base-parity convention, every snapshot of a run with the layer on and the
  sign of every reported exchange rate, for the same model.
- C. Keep the rule and the SPEC's explanation: a higher own rate keeps depreciating the currency,
  which no parity condition gives and which ADR 0228's test rejects.

Recommendation: A, because it is the parity condition in the convention the layer already uses,
it meets ADR 0228's tests, and it changes nothing that does not depend on the policy rates.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0622

## Pass criteria

- With Gamma_c = 0, e_c equals m_c (1 + i_c) / (1 + i*) exactly
  (`uip_holds_exactly_without_risk_bearing_cost`).
- A one-month policy-rate rise appreciates the currency on impact, more for a larger rise, then
  the rate depreciates to its expectation; at equal rates nothing moves
  (`a_policy_rate_rise_moves_the_rate_along_the_differential`).
- The deficit, surplus, peg and snapshot tests of `p5_fx.rs` and the ADR 0407 gate of
  `p5_bop.rs` pass unchanged.

## Spec changes

- specs/money/SPEC.md, P5a exchange rates: the rule in the layer's convention, and the
  explanation of the policy-rate response.
