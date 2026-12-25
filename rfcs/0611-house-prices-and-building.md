# RFC 0611. House prices and home building

Status: accepted
Date: 2026-12-25
Design sections: 9.10, 17.1 (P171, P172, P237 to P243); money SPEC (Housing); amends ADR 0040
Release: 1.0, P5b (#217, Branch F2)
Research: none of its own; the sources are read below

## Summary

DESIGN 9.10 prices housing by province, with credit limits and a supply elasticity, and ADR 0040 leaves both prices and building open. Nothing is built. This RFC gives every province a house price that follows its people's income, the homes there are and
mortgage rates, overshoots as prices do in the data, and drives the building of homes. Mortgages come in an RFC of their own.

## Decisions

### D1. What would people pay?

Options:

- A. The long-run relation that Geng (2018) estimates for 20 OECD countries from 1990 to 2016: the log price over consumer prices rises by P237 = 1.6 with log real income a head (1.53 to 1.65 across specifications), falls by P238 = 1.1 with log homes a head
  (0.94 to 1.32) and by P239 = 2.3% for a point more on the real mortgage rate (1.8 to 2.8). Everything is relative to the base.
- B. Rent over the user cost. The model sells homes inside the good Services and has no rent, and at low rates the formula makes prices many times more sensitive to them than they are in the data.
- C. Clearing owners' and landlords' demand by wealth bracket. There are no data on either in 2000 for most countries.

Income is the province's real value added. Geng takes households' disposable income, which moves one for one with it in the long run; in the model a household's income also falls by what enterprises keep to invest, by half in some provinces in the first month of
`section.capital`, and that is no change in what people earn.

The mortgage rate is the policy rate with the banks' premium, less expected inflation, as firms' loans are priced.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1069

### D2. How do prices get there?

Prices in the data keep moving the way they went, and turn back later: across 115 metropolitan areas of the United States from 1980 to 2005, the correlation of a change with the one before it is 0.71 over one year, 0.27 over three and -0.32 over five (Glaeser and Gyourko 2006, Table 2).

Options:

- A. Each month's change is P241 = 0.985 of the last one plus P242 = 0.0016 of the gap to what people would pay. With a random walk of what people would pay, and 7.5% of the variance of a year's change being noise in the index, the correlations are 0.71, 0.27 and -0.30. The two numbers and the noise
  are fitted to the three; the match is a fit, not a test. A lasting rise is 40% in the price after two years, overshoots by half after six and a half, and settles as homes are built.
- B. ADR 0040's investors, a share P172 of purchases that expects past gains to go on. It gives the same shape, with a free parameter where the data fix two numbers.
- C. The price of D1 at once. Changes would not correlate at all.

Recommendation: A. P172 is retired.

Decision: A, recommended, taken under the same rule, 2026-12-25; amends ADR 0040.
Row: ADR 1070

### D3. How many homes are built?

Options:

- A. Building relative to the base is the price to the power P171, one value for every province: 0.9, the middle of 0.2 in Switzerland and 1.6 in the United States (Geng 2018, method of Caldera Sanchez and Johansson). The homes there are follow at P240 = 1.43% a year, what the United States completed in 2000 (1.61 of 112.3 million).
- B. ADR 0040's map from slopes, water and rules to the elasticity of each province. The land shares are not in the pack. When they are, they replace the one value.

Recommendation: A, until the map is there.

Decision: A, recommended, taken under the same rule, 2026-12-25; amends ADR 0040.
Row: ADR 1071

### D4. How does building reach the economy?

The enterprises of the good Services own the homes, as the real-estate industry does in national accounts, and already order structures under the rule of 7.4.

Options:

- A. The part of those orders that is homes follows D3 in place of the order rule. In each country it is what makes home building P243 = 4.8% of GDP, the mean of 12 countries in 2000 (OECD national accounts, in the UK Housing Review 2005/2006, Table 8; 1.9% in Sweden to 8.3% in Ireland), and at most all of
  them. No order is added at the base, and the money, goods and time to build are those of any structure.
- B. Homes as an asset class that households order. Pops would need accounts for it, and the model's final demand holds no home building of theirs.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-25.
Row: ADR 1072

## Results

Measured 2026-12-25 on the CI pack over ten years with monetary policy, currencies, exchange rates, capital, the order rule and entry and exit on.

- In a calm run half the provinces stay within 3% of their opening price. A tenth fall by 13% or more, those whose output falls. The mean over the provinces of the United States rises by 6% in four and a half years and is 10% below its start after nine and a half.
- The share of the service enterprises' structures that is homes runs from 0.40 in Luxembourg to 1 in Bulgaria, Croatia and Sweden, 0.78 in the United States.
- A rise of the policy rate of the United States by a point, halving every three months, lowers house prices there by 0.13% after a year and 0.28% after three. World investment orders are 0.36% lower after half a year and 0.02% to 0.04% higher from the third year on.

## Known limits

- House prices do not change what people spend, and no one borrows against a home yet. That is the next RFC.
- One supply elasticity stands for all provinces. Prices rise by 1.5% to 6% after a cut of the policy rate by a point, by how elastic supply is (Bank for International Settlements 2024).
- Home building is 5% to 9% of GDP in developing countries (Dasgupta, Lall and Lozano-Gracia 2014), above P243.
- The relation of D1 comes from rich countries, and no other set of estimates covers the rest.

## Tests

1. The correlations of D2 within 0.03 of the data.
2. A lasting rise overshoots by half, and settles where D1 and D3 meet.
3. People who arrive, dearer mortgages and a province that empties.
4. In a run, enterprises order more homes where people would pay more, and prices elsewhere stay put. The state survives a snapshot.
5. The section is refused by name without the order rule or the good Services.

## Spec changes

- 9.10, 17.1 (P171, P172, P237 to P243); money SPEC, Housing; `section.housing` in the switch register. The housing section of the snapshot has the tag 0x3A6E_6F20.

## References

- Bank for International Settlements (2024). Monetary policy and housing markets: insights using a novel measure of housing supply elasticity. Quarterly Review, December.
- Caldera Sanchez, A. and Johansson, A. (2011). The price responsiveness of housing supply in OECD countries. OECD Economics Department working paper 837.
- Dasgupta, B., Lall, S. and Lozano-Gracia, N. (2014). Urbanization and housing investment. World Bank.
- Department of Housing and Urban Development. U.S. Housing Market Conditions, winter 2000 (completions) and summer 2001 (2000 Census).
- Geng, N. (2018). Fundamental drivers of house prices in advanced economies. IMF working paper 18/164.
- Glaeser, E. and Gyourko, J. (2006). Housing dynamics. NBER working paper 12787.
- UK Housing Review 2005/2006, Table 8: gross fixed investment in residential buildings as a percentage of GDP.
