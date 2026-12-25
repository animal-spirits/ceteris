# RFC 0603. Banks lose part of their loans in ordinary years

Status: accepted
Date: 2026-12-25
Design sections: 7.4, 9.11, 17.1 (P230); money SPEC (Banks); econ SPEC (Firm entry and exit)
Release: 1.0, P5b (#575, #535)
Research: none of its own; the source is read below

## Summary

A bank in the model loses money only when an enterprise's overdraft passes its loss cap, which in a calm year never happens (RFC 0600, known limit). In the data some firms fail every year and banks write their loans off. This RFC gives banks that loss, and has it rise and fall with the firms that close.

## Decisions

### D1. How much do banks lose in ordinary times?

Options:

- A. P230 = 0.75% of their term loans a year. The net charge-off rate on business loans of all United States commercial banks was 0.76% on average from 1985 to 2025 and 0.74% in 2000, the year the model starts (Federal Reserve, series CORBLACBS). Its lowest year is 0.16% (2022) and its highest 2.30% (2009).
- B. Nothing, as now. Banks would earn in dividends what the data show them losing.
- C. A rate per country. The World Bank publishes bad loans by country as a stock, not what is written off in a year, and the pack holds neither (#949).

Recommendation: A, in every country until the pack has better.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1051

### D2. What moves the loss?

Options:

- A. The firms that close. With `section.entry_exit` on, an enterprise's loss in a month is `P230 / 12` times the size share of its firms that closed in the last quarter, over the share that closes at the base (P219), leaving out firms closed by a write-off, whose loss RFC 0600 counts. Without the section it is `P230 / 12`.
- B. A constant. Losses in the data are fourteen times as high in the worst year as in the best.
- C. A rate that follows output. It needs an estimate of its own and says nothing about which firms.

Recommendation: A. It adds no parameter.

Decision: A, recommended, taken under the same rule, 2026-12-25.
Row: ADR 1052

The loss joins the bad debt that a bank writes off as far as its capital stays at the minimum (ADR 1021). It lowers the loan and the bank's capital and moves no money, as in RFC 0600. The enterprise then borrows back toward its target debt (ADR 1040), which is how new firms finance themselves.

### D3. What does a bank do with the dividends it keeps back to make up a loss?

RFC 0597 moves deposits only with loans. With yearly losses that drains money from households: the bank holds the dividend it kept back, idle, while households deposit once more to fund the loan that replaces the lost one. In a calm run of ten years on the CI pack prices then fall 14%.

Options:

- A. The bank pays back deposits with the money it holds beyond its loans, so its deposits are what its loans need beyond its capital.
- B. The bank lends that money first and holds what is left. Enterprises borrow back a lost loan slowly (ADR 1040), so idle money still grew to 3.9% of the loans in ten years and prices fell 6%.
- C. Leave it.

Recommendation: A. A bank's assets are funded by capital and deposits and nothing else in this model, so money it cannot lend has no use there, and with A losses move money from bank owners to borrowers and take none out of use.

Decision: A, recommended, taken under the same rule, 2026-12-25; amends ADR 1041.
Row: ADR 1053

## Results

Measured 2026-12-25 on the CI pack over ten years (month 120), with capital, the order rule, entry and exit, fiscal and banks on, US bank terms in every country. Figures are ratios to the start.

| | Loans lost | Price index | Wages | Output, 1e12 | Idle money of banks, share of loans |
|---|---|---|---|---|---|
| Calm, no ordinary losses (main) | 0 | 0.993 | 1.016 | 6.607 | 0.0% |
| Calm, losses, option C of D3 | 0.073 | 0.858 | 0.878 | 6.616 | not measured |
| Calm, losses, option B of D3 | 0.074 | 0.934 | 0.955 | 6.614 | 3.9% |
| Calm, losses, option A of D3 (this RFC) | 0.074 | 0.994 | 1.017 | 6.607 | 0.0% |
| Border costs x2, no ordinary losses (main) | 0 | 1.225 | 1.082 | 6.647 | not measured |
| Border costs x2, this RFC | 0.081 | 1.258 | 1.104 | 6.645 | 0.0% |

Losses run at 0.75% a year in calm and 0.81% with doubled border costs, where more firms close. No bank needs a rescue in calm. With doubled border costs prices end 2.7% higher than before this RFC: losses and D3 were not run apart there, and D3 also hands back money that growing banks used to hold.

## Tests

1. In a month in which nobody fails, a country's loans fall by a twelfth of P230, out of the banks' capital, no money moves and the matrices close.
2. With twice the closures the loss doubles.
3. A bank at its minimum with no income writes nothing off and rolls the loss over.
4. At the base a cell's closures are 1; a quarter in which firms close for want of profit raises them by their share of the size.
5. After five years of losses banks hold no idle money: their accounts are under 0.1% of their loans.

## Spec changes

- 7.4, 9.11, 17.1 (P230); money SPEC, Banks; econ SPEC, Firm entry and exit.

## References

- Board of Governors of the Federal Reserve System. Charge-off rate on business loans, all commercial banks (CORBLACBS), quarterly, net of recoveries, annual rate, seasonally adjusted; read on FRED, 1985 to the third quarter of 2026.
