# RFC 0607. A peg is defended with reserves, not with a premium on its rate

Status: accepted
Date: 2026-12-25
Design sections: 9.2; money SPEC (Policy rule); ADRs 0176, 0354
Release: 1.0, P5a (#1321, #543)

## Summary

A hard peg's policy rate is its anchor's plus `defence_premium * pressure`. The pressure is always 0 and so is the premium, in every world the model can load: the term was put there for an exchange-rate system that now exists and does not use it. System 231 holds a peg at parity from reserves until they no longer cover what is offered (RFC 0454). #1321 asks to give the term values or to drop it.

## Decisions

### D1. Does a peg under pressure raise its rate?

Options:

- A. No. The peg takes its anchor's rate, reserves defend it, and the unused term and its two arguments go.
- B. A premium that rises with the financier's position. Since RFC 0589 a rate has effects: it moves loan rates, and with them investment and entry, so a premium would cost output. What it buys is not in the evidence. Kraay (2003, p. 297) finds "a striking lack of any systematic association whatsoever between interest rates and the outcome of speculative attacks". Drazen and Hubrich (2006) find on European pegs of 1989 to 1994 that raising the overnight rate strengthens the currency at first and brings expected depreciation at a year and longer. Neither gives the size of a typical rise.
- C. Keep the term at 0 for later. ADR 0354 asks for a default, a dated issue or deletion, and the issue has no source to wait for.

Recommendation: A. A scenario that wants a rate defence can shock the policy rate (ADR 0619) of the bank that sets it.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1060

## Results

No run changes: the term was 0 everywhere. The monetary snapshot section loses two fields and takes a new tag.

This settles #1321 and the last open item of #543. Its other two are done: the output gap reads potential output (RFC 0475), and policy rates reach credit and demand through loan rates (RFC 0589) and the cost of capital (RFCs 0477, 0605).

## Tests

- `chains_of_pegs_and_followers_reach_their_floating_root`: a peg, its followers and theirs have the anchor's rate.
- `peg_defends_while_reserves_cover_the_pressure`: unchanged.

## Spec changes

- 9.2 (regime table); money SPEC, Policy rule.

## References

- Drazen, A. and S. Hubrich (2006). A simple test of the effect of interest rate defense. NBER WP 12616.
- Kraay, A. (2003). Do high interest rates defend currencies during speculative attacks? Journal of International Economics 59(2), 297-321. Quoted as in Drazen and Hubrich (2006, p. 2).
