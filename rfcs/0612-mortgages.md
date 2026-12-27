# RFC 0612. Mortgages

Status: accepted
Date: 2026-12-25
Design sections: 9.10, 9.11, 17.1 (P244 to P246); money SPEC (Banks, Housing); extends ADRs 1021, 1023 and 1041
Release: 1.0, P5b (#217, Branch F2)
Research: none of its own; the sources are read below

## Summary

RFC 0611 gives every province a house price, and nobody owes anything on a home. Mortgages are how a fall in home prices reaches spending and banks: 2008 started there. With `section.banks` and `section.housing` on, households owe the mortgages of 2000, borrow more as their homes
gain value, pay interest, and default when homes are worth less than they were when the loans were made.

## Decisions

### D1. What do households owe at the start, and to whom?

Options:

- A. Each country's mortgages of 2000 over its GDP, a new column `mortgages` of `econ_banks`, split over its provinces by base value added and over its banks by their loans. The United States has 67.4%, its mean of 2001 to 2005 (Warnock and Warnock 2007, Table 2, 61 countries from 2.6% in Brazil to 130% in Switzerland).
  Banks fund them with deposits and hold capital at the weight of 50% that the Basel Accord of 1988 gives them. No money moves.
- B. Mortgages that build up from nothing. A country would take decades to reach the debt that it has in 2000.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25; extends ADR 1023.
Row: ADR 1073

### D2. When do households borrow more?

Options:

- A. The homes of a province carry the debt they carried at the base times what they are worth now, and its households close P244 = 6.6% of the gap a year. A dollar of home value adds 3.3 cents a year to spending in the United States from 1990 to 2017, as much in falls as in rises (Guren, McKay, Nakamura and Steinsson 2021), and a home is
  mortgaged for half its value. After three years the debt has followed a fifth of a change in value; in the United Kingdom households borrow 0.2% to 0.3% more for 1% more home value when they refinance, every two to five years (Cloyne, Huber, Ilzetzki and Kleven 2019).
- B. A limit on loan to value that binds the households who want to borrow more. It needs the distribution of debt over households, which there is no data on for most countries in 2000. A limit as a policy lever can be set on top of A.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-25.
Row: ADR 1074

### D3. Whose money is it, and what happens to it?

Options:

- A. As for loans to enterprises (ADR 1041), the country's households pay in what the loans grow by, by the money they hold, and get back what they shrink by. The borrowers, by income, spend a loan as they spend income. Interest runs at the banks' loan rates and comes out of the month's income of the province's
  households, by income. New loans stop at the banks' minimum capital.
- B. New money. ADR 1041 rejects it, since the price level doubles in ten years.

Under A one household's loan is another's saving. Where every household spends its whole balance (the default until `section.consumption`), a country's total spending does not move, only where it is spent. With `section.consumption` on, borrowers spend the loan and savers cut their spending by less, as their wealth falls, so total
spending rises.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-25; extends ADR 1041.
Row: ADR 1075

### D4. What do banks lose?

Options:

- A. In a year, P245 = 17.8% of the mortgages per unit that homes are worth less than when the loans were made, where P246 = 35% of the loans are made anew in a year at the price of the month. The two numbers fit the charge-off rate on home mortgages of United States commercial banks to the Case-Shiller index best from 2000 to 2013
  (R2 0.87): 0.1% a year before 2007 and 2.8% at the peak in 2009. The losses join the bad loans of the month, at the weight of D1, so banks without the capital roll them over like any other.
- B. Losses from households who cannot pay, by unemployment. Negative equity is needed for a default to cost the bank anything, and pops have no distribution of equity.

Recommendation: A. As a test on another country, home prices that fall by 17.2% while unemployment rises by 5.6 points cost Spain's banks 4.6% of their mortgages in three years, against 0.9% without either (IMF 2026). A gives about 4%.

Decision: A, recommended, taken under the same rule, 2026-12-25; extends ADR 1021.
Row: ADR 1076

## Results

Measured 2026-12-25 on the CI pack over ten years, with monetary policy, currencies, exchange rates, capital, the order rule and entry and exit on. Every country has the bank ratios and mortgages of the United States, since the pack has no `econ_banks`.

- In a calm run mortgages stay between 0.96 (Luxembourg) and 1.07 (China) of their start. Banks lose under 1% of them in ten years in most countries, 3% in Luxembourg and 7% in Slovenia, where house prices fall.
- **A fall of home prices by a third in the United States in month 25:** its banks lose 10% of their mortgages in two years. Their capital goes from 12.5% to 11.0% of their weighted assets and loans cost 0.23 points more after a year. Mortgages are 10% lower after three years.
- **Spending in that fall:** with `section.consumption` on, mortgages take 0.25% off real spending in the United States after a year and 0.6% after two to three, and 0.55% off its price level. Without it they move neither by more than 0.2%.
- A rise of the policy rate of the United States by a point moves output as it does without mortgages, 0.02% after two years.
- With `section.consumption` on, opening the mortgages raises the price level by 1.5% to 2.7%, since the opening balances leave out the interest that households pay each other through the banks.

## Known limits

- The spending effect is about half of what the estimate of D2 implies, since the savers who fund the loans spend less. The estimate compares cities, where the savers live elsewhere.
- Every borrower of a province has the same loan. Defaults start where the province's mean home is worth less than its loan was made for, not at the first household under water, and the fit of D4 stands in for the spread.
- The losses are those of the United States. In the United Kingdom of the 1990s banks lost less on falls as large.
- The funding of mortgages is taken as long-term, so a run (RFC 0608) takes P234 of the deposits that fund loans to enterprises only.
- Limits on loan to value and on debt to income are not there as levers yet (#217, F2).

## Tests

1. Mortgages open at 67.4% of GDP, in whichever order the two sections open, and the balance sheets close each month with households owing them.
2. Homes a tenth dearer bring 6.6% of a tenth more debt in a year, and none in another country.
3. Homes a third cheaper cost banks 5% of their mortgages in the first year and less each year after.
4. The state survives a snapshot, a scale of money and a redenomination.

## Spec changes

- 9.10, 9.11, 17.1 (P244 to P246); money SPEC, Banks and Housing. The banks section of the snapshot has the tag 0x3A6E_6F21. `econ_banks` has a column `mortgages`; no pack has the table yet.

## References

- Basel Committee on Banking Supervision (1988). International convergence of capital measurement and capital standards.
- Board of Governors of the Federal Reserve System. Charge-off rate on single family residential mortgages, booked in domestic offices, all commercial banks (CORSFRMACBS).
- Cloyne, J., Huber, K., Ilzetzki, E. and Kleven, H. (2019). The effect of house prices on household borrowing: a new approach. American Economic Review 109(6).
- Guren, A., McKay, A., Nakamura, E. and Steinsson, J. (2021). Housing wealth effects: the long view. Review of Economic Studies 88(2).
- International Monetary Fund (2026). The case for borrower-based macroprudential measures in Spain. Selected Issues Paper 2026/055.
- S&P CoreLogic Case-Shiller U.S. National Home Price Index.
- Warnock, V. and Warnock, F. (2007). Markets and housing finance. NBER working paper 13081.
