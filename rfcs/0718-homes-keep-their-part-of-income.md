# RFC 0718. Homes keep their part of income

Status: accepted
Date: 2026-12-31
Design sections: 9.10
Release: 1.0, P8 (#2034)
Amends: RFC 0611 (house prices), RFC 0612 (mortgages)

## Summary

RFC 0611 has house prices follow income with an elasticity of 1.6 and the homes there are with one of -1.1. Geng (2018) measured both over 1990 to 2016 in 20 rich countries. With building that answers prices at 0.9, homes come to be worth 1.5% more for each percent that income grows. Over a decade that hardly matters. In a run to 2150, where income grows by 2% a year, the value of homes and the mortgages on them outrun income by 1% a year without end. In world 3 China's mortgages go from 0.8 years of income in 2005 to 2.8 in 2100 and 4.7 in 2130. From 2110 on its output swings ever wider, and by 2148 half of its workers have no job (#2034).

## Decisions

### D1. How do homes follow income that grows for good?

- A. As they follow a boom, now.
- B. By an elasticity that keeps their value the same part of income. Households in the United States spent the same part of their income on housing in 1980, 1990 and 2000, in cities rich and poor (Davis and Ortalo-Magne 2011). At a given interest rate the value of homes is then the same part of income too. With RFC 0611's answers to homes and of builders that takes (1 + 1.1 x 0.9) / (1 + 0.9) = 1.05, and house prices rise by about half of what income does. No number is added. What income does around the country's own growth keeps the 1.6 that was measured on it.
- C. The rise of the record. Homes in four rich countries were worth 1.26 times GDP in 1950 and 2.80 times in 2010, and mortgages went from 0.13 to 0.64 of GDP (Jorda, Schularick and Taylor 2016, Table 3). That is about what A gives. But interest rates fell and lending on homes was freed in those years, both of which the model has apart, and before 1950 there was no such rise.

Recommendation: B. C is what speaks against it, and a run that starts in 2000 has no second fall of rates or freeing of credit ahead of it.

Decision: B, under the owner's standing rule (law 9, ADR 0528).
Row: ADR 1302

The country's own growth is what the growth sections have added to income a head in what it buys (ADR 1301). Without them nothing changes.

## Limits

Written before any run with this rule had been read past 2017.

1. Without a growth section no stored result moves.
2. Where income grows by 2% a year the part of it that homes are worth stays, once homes have caught up with prices.
3. In the runs to 2150 what households owe on their homes over a year's income is, over the last 50 years, between a half and one and a half of what it was in the first, in each of the six large economies.
4. The runs meet their limits as they stand.

## Results

1. Met: the housing tests hold as they were, and without a growth section `grown` is 0. One stored golden has housing and growth on together, the `banks` lines of `tests/golden/p2-sections.txt`: its 20 hashes from month 12 on move, as they should. No phase gate runs the two together before P8.

2. Met (`homes_keep_their_part_of_a_growing_income`).

3. Met in worlds 0, 1 and 3. In world 2 the rest of the world misses by 0.03, on the low side. What households owe over a year's income, the mean of 2100 to 2150 over the first year's:

| World | United States | Germany | United Kingdom | Japan | China | Rest of the world |
|---|---|---|---|---|---|---|
| 0 | 0.62 | 0.58 | 0.63 | 0.60 | 0.85 | 0.50 |
| 1 | 0.72 | 0.70 | 0.73 | 0.60 | 0.99 | 0.60 |
| 2 | 0.62 | 0.54 | 0.60 | 0.60 | 0.85 | 0.47, missed |
| 3 | 0.73 | 0.70 | 0.73 | 0.61 | 1.02 | 0.60 |

   Most of the fall comes in the first 25 years, while the debt of 2000 is paid down to what the lending rule holds. Before this rule China's was four to five times its income by 2130 in world 3.

4. Met in all eight worlds, 4 to 7 of which nobody had run: 1.83 or 1.84% a year per worker, 94.2 to 99.7% at work, prices within 0.2 points a year of their targets. Without RFC 0716 worlds 0 to 3 meet them too (95.1 to 99.2% at work).

## Spec changes

- `spec/09` 9.10 and `specs/money/SPEC.md`, Housing.

## References

- Davis, M. A. and Ortalo-Magne, F. (2011). Household Expenditures, Wages, Rents. Review of Economic Dynamics 14(2); its abstract.
- Geng, N. (2018), as read for RFC 0611.
- Jorda, O., Schularick, M. and Taylor, A. M. (2016). Macrofinancial History and the New Business Cycle Facts. Federal Reserve Bank of San Francisco Working Paper 2016-23.
