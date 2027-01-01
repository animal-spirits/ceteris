# RFC 0723. Budgets that a run can start from

Status: accepted
Date: 2027-01-01
Design sections: 9.6; money SPEC (Pack tables, Fiscal start)
Release: 1.0, P5a (#2193)
Amends: RFC 0545 D2, RFC 0576 D1, RFC 0721 D2 and D3

## Summary

The first build of the budget tables on the real files (2027-01-01) showed two rules that don't hold.

1. `section.fiscal` refused them. The United States has no VAT, so its income tax took the collection efficiency of its corporate tax, 0.17, and needed a rate of 121 percent.
2. Where a country has no tax data, a donor's taxes could come to more than the country's revenue, and its spending rose with them. Sudan took Angola's taxes, 27 percent of GDP, and spent 28 where its own consumption gives 12.5 (ADR 1313).

## Decisions

### D1. What does a country without a VAT efficiency of its own take?

A tax without a published rate, such as the income tax, takes its rate from what it collected in 2000 and from how well the country collects: the revenue of its VAT over what the rate would bring on the run's own base.

- A. The VAT efficiency of its donor: the closest country by income in its region, else anywhere (ADR 0974). The corporate tax keeps its own ratio, for itself alone.
- B. Its own corporate ratio first, as now (ADR 0884).
- C. As B, with the rate held to 1. The income tax then misses its revenue of 2000, and the rate says nothing.

The two ratios measure different things. Of the small map's 28 countries with both, 27 have a VAT ratio of 1, held there, and the rest of the world has 0.52. Their corporate ratio runs from 0.09 (Lithuania) to 0.53 (Finland) with 0.30 in the middle. The corporate base of the run is all profits and the income of the self-employed, before wear and interest, and most of it is not taxed as a company's profit. So the ratio is that of the two bases, which says nothing about an income tax.

Recommendation: A. The United States' income tax then has a rate of 21 percent on wages and collects its 11.9 percent of GDP.

Decision: A, under Antonio's standing rule (law 9, ADR 0528).
Row: ADR 1318

### D2. What when a donor's taxes are more than the country's revenue?

- A. They are scaled down, each by the same factor, to the revenue that pays for the country's spending and leaves its balance (ADR 1313). Taxes that a country measured itself stay as they are.
- B. The spending rises to them, as now.

Seven countries without tax data have consumption of their own, a tax average in the workbook of the balances (1990 to 2016, which enters no pack, ADR 0812) and a donor that collects too much. Percent of GDP:

| | Average | Donor's | Scaled |
|---|---|---|---|
| Armenia | 17.0 | 22.5 | 15.4 |
| Haiti | 6.0 | 14.8 | 8.1 |
| North Macedonia | 17.2 | 33.5 | 27.3 |
| Pakistan | 9.0 | 18.6 | 15.0 |
| Sudan | 6.5 | 27.0 | 12.3 |
| Chad | 7.4 | 10.9 | 6.7 |
| Vietnam | 13.8 | 13.6 | 7.9 |

Six of seven come closer. Over all 47 countries that can be compared, the root mean square of the log gap goes from 0.86 to 0.83.

Recommendation: A. It keeps the level where ADR 1313 puts it, and its error there is the smaller one (0.145 against 0.358, RFC 0721 D2).

Decision: A, under Antonio's standing rule (law 9, ADR 0528).
Row: ADR 1319

## Results

PENDING

## What it does not do

- With no central bank on, a budget moves the price level without end: prices fall where governments run surpluses, and rise where they don't. That holds for any budget, and the long runs switch the central banks on.

## Spec changes

- 9.6: the taxes of a country without data (ADR 1319).
- `specs/money/SPEC.md`: Pack tables, Fiscal start.
