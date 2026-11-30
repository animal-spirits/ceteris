# RFC 0395. Goods holdings in the tangent shadow

Status: accepted
Date: 2026-11-30
Design sections: 15.2; ADR 0096; ADR 0473; `specs/inference/SPEC.md` (State components)
Release: 1.0 (P9 Branch A1, #227)
Research: none (within ADR 0096 and RFC 0392; the evidence is the read sites cited below)

## Summary

RFC 0392 gave money balances a tangent shadow (ADR 0473) because behaviour reads them. Building
its step 2 showed that behaviour also reads goods holdings from the ledger: an enterprise's input
order is `target a plan - held - on_order` with `held = ledger.goods(enterprise, k)` (econ
`systems.rs`, the demand system), output is capped by the inputs held (`input_output`,
`cap_output`), and clearing and dispatch read the market and transit accounts' stocks.
The ledger keeps goods as `f64` values with no tangent, so a holding read there drops the
inventory channel, a first-order term of every input order, and the 1e-6 test of ADR 0096 could
not pass for any parameter that moves output or demand. One question is open: how holdings carry
tangents.

## Decisions

### D1. How do goods holdings carry tangents?

Options:

- A. A second shadow beside the money shadow of ADR 0473, per account and good: each shipment,
  creation and destruction posts the tangent of its quantity, every entry of value exactly 0, and
  a read returns the ledger's value with the shadow's tangents (`real::GoodsTangents`). The
  ledger, its invariants, the snapshot and the release path are unchanged.
- B. The ledger's goods columns become generic over `Real`: the ledger, its province views, the
  snapshot and every invariant check change, for a type that money cannot share (it stays i64).
- C. Restrict the gradient test to parameters that move no goods: a pass criterion changed after
  the fact, which the laws forbid.

Recommendation: A, because it is ADR 0473's mechanism applied to the other asset the ledger
holds, so the ledger stays the one record of goods and release is untouched.

Decision: A, taken under Antonio's standing no-wait rule (2026-11-28) and his go-ahead of
2026-11-30 (decide on evidence and proceed); Antonio may override.
Row: ADR 0479

## Spec changes

- `specs/inference/SPEC.md`, State components: goods holdings join the shadow (D1).
