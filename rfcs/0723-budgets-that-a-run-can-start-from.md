# RFC 0723. Budgets that a run can start from

Status: accepted
Date: 2027-01-01
Design sections: 9.6; money SPEC (Pack tables, Fiscal start)
Release: 1.0, P5a (#2193)
Amends: RFC 0545 D2, RFC 0546 D3, RFC 0576 D1, RFC 0578 D3, RFC 0721 D2 and D3

## Summary

The first builds of the budget tables on the real files (2027-01-01) showed three rules that don't hold, and a start that stops at the first country it can't serve.

1. `section.fiscal` refused them. The United States has no VAT, so its income tax took the collection efficiency of its corporate tax, 0.17, and needed a rate of 121 percent.
2. Where a country has no tax data, a donor's taxes could come to more than the country's revenue, and its spending rose with them. Sudan took Angola's taxes, 27 percent of GDP, and spent 28 where its own consumption gives 12.5 (ADR 1313).
3. On the full map Angola's income tax needed a rate of 129 percent of its wages. The World Bank has one figure for its taxes on income, 25.7 percent of GDP, most of it from oil companies, and a neighbour's split gave three quarters of that to persons.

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

### D3. What when the whole base of a tax would not pay its revenue?

- A. The tax is held to P366 = 0.78 of its base, and the rest counts as revenue outside the instruments, as grants and dividends do. A tax on no base counts there whole. The start goes on and its log names every such country and tax. Royalties, which are set before the other bases are known, still refuse the start.
- B. The start is refused at the first such tax, as now (ADR 0884). One country of 242 then stops a run of the world.
- C. The rate is held to 1, which leaves the payer nothing.

P366 is Norway's tax on petroleum companies, 28 percent of company tax and 50 of special tax, which stayed at 78 percent from 1992 on (Lund 2018). It is the highest tax on a large base in 2000 that we found a source for. Revenue outside the instruments is not collected in the run (RFC 0576), so the government of such a country spends less than in 2000, by the part held back.

Recommendation: A.

Decision: A, under Antonio's standing rule (law 9, ADR 0528).
Row: ADR 1320

### D4. Who pays the taxes on income of an oil state?

Where the source has only the sum of the taxes on persons and companies, a donor's shares split it (ADR 0982).

- A. In an oil state (oil and gas rents above a tenth of GDP, ADR 1314) persons pay at most what the donor's persons pay over GDP, and companies the rest.
- B. The donor's shares everywhere, as now.
- C. The lesser of the two everywhere.

Tried on the 88 countries that publish both taxes, leaving out the one it predicts. Root mean square of the gap in the tax on persons, percent of GDP:

| | All 88 | Income below 15,000 dollars, 58 | Rents above 5 percent, 8 | Above 10 percent, 5 |
|---|---|---|---|---|
| Donor's share | 1.60 | 1.33 | 2.50 | 2.96 |
| Lesser of share and level | 2.95 | 1.67 | 1.77 | 2.07 |

The lesser of both is better where there is oil and worse elsewhere. Five countries are few, but the error of B grows with the sum that is split, and no oil state among them has a sum near Angola's.

Recommendation: A. Angola's persons pay 0.9 percent of GDP and its companies 24.8, where they paid 19.4 and 6.3. Nigeria and Sudan, which borrow Angola's taxes, and Gabon, Equatorial Guinea and Turkmenistan move with it.

Decision: A, under Antonio's standing rule (law 9, ADR 0528).
Row: ADR 1321

## Results

PENDING

Known gap: Nigeria's government spends 12.5 percent of GDP, where the IMF's notice has about 32 (RFC 0721). The World Bank has neither its consumption nor its taxes, so its spending is a donor's and only its balance is its own. #2204 holds it.

## What it does not do

- With no central bank on, a budget moves the price level without end: prices fall where governments run surpluses, and rise where they don't. That holds for any budget, and the long runs switch the central banks on.

## Spec changes

- 9.6: collection efficiency (ADR 1318).
- 17: P366 (ADR 1320).
- `specs/money/SPEC.md`: Pack tables, Fiscal start.

## References

- Lund, D. (2018). Increasing resource rent taxation when the corporate income tax is reduced? Memorandum 03/2018, Department of Economics, University of Oslo.
