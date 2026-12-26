# RFC 0634. Households that save open with the deposits they had

Status: accepted
Date: 2026-12-26
Design sections: 8.6, 17.1 (P37), 17.2 (S12)
Release: 1.0, P5a (#1295, #1346)
Research: none of its own; it completes RFC 0480 D5

## Summary

With `section.consumption` on, a household spends its income and corrects its balance toward w* months of income. RFC 0480 D5 left w* at 0 until the pack has the series that sets it and the opening balances together (#1346), so that the world of 2000 is at rest. Two things go wrong at 0.

- A run does not open at rest. With enterprises investing, a household opens with the share of investment in its balance, which it leaves unspent, and a target of 0 has it spend that at once. On the small test pack United States households spend 6% more in the first month, prices rise by 7% in two years and the policy rate goes from 5.8% to 12.2%. Every run with saving households, the calm ones too, is such a boom.
- Money does not hold prices. With slow trade (S12) at the half-life of 30.6 months that the small pack's fit gives, the fixture's prices never settle: after 1,200 months they are up to 3.5 times off the reference. A country whose prices rise sells almost as much for some years, so its income rises, its households spend it all, and its prices rise further. Households that want to hold months of income save part of such a rise, and that ends it.

This RFC gives households the deposits they had in 2000.

## Decisions

### D1. What is w* until the pack has each country's?

Deposits of households over a year's disposable income in 2000, from Bartiloro, Coletta and De Bonis, Table 2:

| Italy | Germany | France | United Kingdom | United States | Japan |
|---|---|---|---|---|---|
| 0.83 | 0.87 | 0.89 | 0.99 | 0.47 | 2.40 |

Options:

- A. The middle of the six, 0.88 of a year or 10.5 months, for every country, and every household opens with it: its opening balance grows by w* months of its income, created by its central bank as the rest of its money is, and it aims to go on holding that and the part it leaves unspent. It spends in the first month what it spends without the rule.
- B. 0 (status quo).
- C. What a household leaves unspent, and no more. The run opens at rest, and slow trade still does not settle.
- D. 10.5 months on today's opening balances. Households stop spending to build it up. RFC 0480 D5 refused this.

Recommendation: A. When the pack has the series, each country's own w* takes the place of the one number.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26; amends ADR 0709.
Row: ADR 1122

## Results

The test that ADR 0668 fixed for S12 under this rule, on the fixture over 1,200 months, the largest gap of any price:

| w*, months | Sourcing half-life | Against the reference, months 1,100 to 1,200 | Against instant sourcing, month 1,200 |
|---|---|---|---|
| 0 | none | 0.01% | |
| 0 | 30.6 | 349% | 89% |
| 0 | 48 | 556% | 96% |
| 5.6 | 30.6 | 0.02% | 0.04% |
| 5.6 | 48 | 1.8% | 2.3% |
| 7 | 48 | 0.8% | 1.0% |
| 10.5 | 30.6 | 0.001% | 0.001% |
| 10.5 | 48 | 0.10% | 0.13% |

It asks for 1%. At 10.5 it is met at both half-lives. At the 5.6 months of the United States it is met at the fitted one and missed at the longest of P53's prior. The impact propensity a1 changes nothing here: at 0.1 and 0.2 prices cycle as at 0.40 when w* is 0.

## Known limits

- One number for every country. The United States had half of it and Japan more than twice.
- With banks on, the deposits that fund the loans of 2000 are in the banks' books and no household's balance, so households' money and those deposits are counted apart (#1838).
- S12 stays off by default. ADR 0590's other condition, trade's answer after a year within 0.5 to 1.5, is still missed.

## Tests

1. A pop opens with w* months of its receipts on top of what it leaves unspent, spends its income, and holds both for 240 months; a pop in debt opens with nothing.
2. With capital and the investment rule on, every pop spends in the first month what it spends without the rule.
3. `s12_nesting`: the test of ADR 0668, at 30.6 and 48 months.

## Spec changes

- 8.6; 17.1, P37; 17.2, S12. `section.consumption` is off by default, so no golden moves.

## References

- Bartiloro, L., M. Coletta and R. De Bonis (2008). Italian household wealth in a cross-country perspective. In: Household wealth in Italy, Bank of Italy.
