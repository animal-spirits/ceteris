# RFC 0418. The price and wage criterion of the 12-tick check

Status: accepted
Date: 2026-12-03
Design sections: 15.2, 15.7; inference SPEC Branch A, Invariants
Release: 1.0, P2 (Branch A)
Research: RFC 0415's measurement; the first run of ADR 0532's check, issue #227

## Summary

ADR 0532 (RFC 0416 D3) judges posted prices and wages after 12 ticks of the smoothed build by
ADR 0096's single step, `|dual - D(h)| <= 1e-6 max(1, |D(h)|)` at `h = 1e-6 max(1, |theta|)`,
and the rounded outputs by the h ladder `h = 10^-k max(1, |theta|)`, k = 6 to 3, with the bound
`e(h) = |D(h) - D(10 h)|`. The first run on the smoothed build (ADR 0533, `tau` = 1e-2; main
b59872b plus this branch, 2026-12-03) fails the single step for 55 of the 1,100 price and wage
components over the four seeds (all of them wages, relative gaps 1.0e-6 to 2.2e-5), and every
one of them passes the ladder: at the best of `h = 1e-5`, `1e-4` and `1e-3` (times
`max(1, |theta|)`) the gap is at most 4.5e-7. A gap that falls as `h` grows is the reference
difference resolving the ledger's rounding, not a tangent error. RFC 0415 had already measured it before RFC 0416 was
written: 12-tick wage gaps of 6.5e-6 (kappa_w) and 2.1e-5 (eta) at `h = 1e-6` on the release
build, from rounded money feeding back into the wage rule after the first tick. D3's premise
that prices and wages are free of rounding held for one tick only.

## Decisions

### D1. How the 12-tick check judges prices and wages

Options:

- A. Prices and wages by the same ladder and bound as the rounded outputs, and none of them
  unresolved (the requirement D3 already set for them). The one-tick check of ADR 0529 keeps
  ADR 0096's single step, where RFC 0415 measured no rounding.
- B. Keep the single step at 12 ticks and leave the check red.
- C. A fixed slack on the single step.

Recommendation: A, because the criterion's reason, that a test against a noisy reference must
carry the reference's own error, applies to any output rounding reaches, and RFC 0415's numbers,
recorded before D3, show it reaches wages within 12 ticks; the zero-unresolved requirement stays
as strict as D3 made it. B fails the check on the reference's noise rather than the tangent, and
C is the fixed slack RFC 0415 D1 rejected.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-03.
Row: ADR 0534

Old value: every price and wage within 1e-6 of `D(1e-6 max(1, |theta|))`, relative to
`max(1, |D|)`. New value: every price and wage resolved on the ladder of ADR 0532.

## Spec changes

- inference SPEC, Branch A tests: the 12-tick check judges prices and wages by the ladder, none
  unresolved (amends ADR 0532).
