# RFC 0630. Slow trade is as slow for an exchange rate as for a price

Status: accepted
Date: 2026-12-26
Design sections: 8.3, 9.2, 17.2 (S12); trade SPEC, money SPEC
Release: 1.0, P5b (#1295)
Research: none of its own; it corrects ADR 0633's code for countries with their own currencies

## Summary

With sourcing inertia on (S12), buyers move to a cheaper source a few percent of the way a month. The code smoothed each origin's posted price in the origin's own currency and applied the month's exchange rate afterwards, so a cut of every price of a country moved trade slowly and the same fall of its currency moved it at once. S12 was built before countries had currencies. This RFC smooths the price in the numeraire. S12 stays off by default, so no default run changes.

## Decisions

### D1. In what unit is the origin price smoothed?

On the small test pack a rise of the dollar of 2.4% in one month raises what the United States pays for imports by 13% the next month, and with S12 on at a half-life of 19 months by the same 13%. Boehm, Levchenko and Pandalai-Nayar (2023), the evidence S12 rests on (ADR 0027), read trade's answer to a change of the delivered price, whatever changed it.

Options:

- A. The numeraire, at the month's exchange rate. A buyer compares delivered prices, so a rate and a price that make the same delivered price are the same thing to it.
- B. The origin's currency (status quo). No source has trade answer an exchange rate at once and a price over years.
- C. Each buyer's currency. It needs one smoothed price per pair of countries. It differs from A only by the buyer's own rate, which is common to all its sources from abroad.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26; amends ADR 0633.
Row: ADR 1117

### D2. What does a union entry do to the smoothed price?

ADR 0712 converts every level in the entrant's unit, the smoothed price among them, by a shift of -(theta + 1) ln r. A price in the numeraire is the same before and after the entry.

Options:

- A. It stays as it is; what the shares read of it follows the posted price.
- B. The shift stays. It would move the entrant's trade although nothing real changed.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-26; amends ADR 0712 for that one level.
Row: ADR 1117

## Results

CI pack, one member, 2026-12-26, with banks, housing, a slow central bank and slow investment (their own RFCs), S12 at a half-life of 19 months. After a surprise rise of a point in the United States' rate the dollar gains 2.4% in the month. What the United States pays for imports in the next month moves by +13% before this RFC, S12 on or off, and by -1.9% with it: imports are cheaper and hardly more. What it earns from exports moves by -11% and by -0.4%.

## Known limits

- S12's own default change still waits on ADRs 0590 and 0668 (#1295).
- With `section.export_prices` S12 is refused, as before.

## Spec changes

- 8.3: the smoothed origin price is in the numeraire (ADR 1117).
- Trade SPEC, Sourcing inertia; money SPEC, the union entry and its test.

## Pass criteria

- A fall of a currency and the same cut of all its country's prices leave the same smoothed prices and the same delivered weights, a part rho of the way in the first month.
- A union entry leaves the smoothed prices bit for bit and scales what the shares read by r.
- No golden moves: S12 is off in all of them.
