# RFC 0367. Anchor the ADR 0228 rate expectation to relative purchasing power

Status: accepted; built as a spike and not adopted: the gate run and the steady state both fail (see the study); patch kept in the project files
Date: 2026-11-28
Design sections: 12.2, 9.2, 17 (P185); money SPEC (P5a rule)
Release: 1.0, P5a
Research: [ADR 0228 gate run](../docs/research/p5-bop-gate-2026-11-28.md); [RFC 0366](0366-adr-0228-build-design.md)

## Summary

The gate of RFC 0366 D5 ran once with the rule as built and is a recorded no-go: the world price
index passes (1.0522 against 1.07) and output misses (0.8867 against 0.9). The study traces the
miss to the anchoring expectation of ADR 0405, an exponential mean of the rate's own past. With
a persistent deficit e_c(t) = m_c(t-1) / (1 + Gamma_c Q_c) and m_c follows e_c, so the rate falls
geometrically with no level to return to (the island's reaches 0.051); Gamma and h only change
the speed. This RFC replaces the anchor target: m_c reverts to the relative-purchasing-power rate
with the same half-life h, the anchor-on-fundamentals heuristic of 12.2 in its simplest form. The
rate rule, Gamma, h and the gate stay as fixed; one new gate run follows the build.

## Decisions

### D1. How should the rate rule's expectation change after the gate no-go?

Options:

- A. Anchor to relative purchasing power: m_c reverts to e*_c(t) with half-life h; one new gate
  run, same numbers.
- B. Build the 12.2 heuristic switching (adaptive, trend, anchor) now.
- C. Accept the miss with a written reason, pinning test and owner; closure stays off.
- D. Stop the ADR 0228 build; layer and rule stay off and parked.

Recommendation: A, because the miss is a unit root in a self-referential anchor, which only a
fixed fundamental level removes, and A adds no second kernel or cycle source to the gate.

Decision: A, Antonio, 2026-11-28 (card answer, 18:55Z).
Row: ADR 0413

## Design (applies A)

```
e*_c(t) = [P_n(t) / P_n(0)] / [P_c(t) / P_c(0)]               PPP rate, numeraire per unit of c
m_c(t)  = m_c(t-1) + (1 - 2^(-1/h)) (e*_c(t) - m_c(t-1))        h = P185
```

- P_c(t) is currency c's local price index (the world price index's base-weight mean over the
  cells of c's provinces, local buyer prices, as the money anchor uses); P_n the numeraire's.
  P(0) is read at the first run of system 231. e*_c(0) = m_c(0) = e_c(0) = 1.
- The rate rule `e_c(t) = m_c(t-1)(1 + i*) / (1 + i_c + Gamma_c Q_c)` is unchanged; ADR 0405's
  expectation target (the rate's own past) is replaced, its half-life and register entry kept.
- Pegged currencies hold parity while reserves last as before; the anchor keeps updating.
- Fixed point: with Q_c = 0 and rates equal, e_c settles at e*_c; a persistent deficit settles
  at e*_c / (1 + Gamma_c Q_c), bounded.
- Tests: Gamma = 0 and equal rates give e_c = m_c(t-1) exactly (UIP, unchanged); a currency
  whose local index rises faster than the numeraire's has e* below 1 and e follows with half-life
  h; a held deficit keeps e at e*/(1 + Gamma_c Q_c) instead of decaying; the gate of RFC 0366 D5,
  re-run once after the build, with the same numbers.

## Spec changes

- money SPEC P5a rule: the m_c update (ADR 0413, replaces the target of ADR 0405).
- spec/17 P185: description names the PPP anchor.
