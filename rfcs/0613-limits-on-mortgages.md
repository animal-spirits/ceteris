# RFC 0613. Limits on what may be lent on a home

Status: accepted
Date: 2026-12-25
Design sections: 9.10, 14.2, 17.1 (P247, P248); money SPEC (Mortgages)
Release: 1.0, P5b (#217, Branch F2)
Research: none of its own; the sources are read below

## Summary

Many countries limit how much of a home's price a bank may lend, to hold back booms like the one before 2008. Mortgages are in the model since RFC 0612, and no scenario can set such a limit. This RFC adds the edit `mortgage_limit.<country>`.

## Decisions

### D1. What does the scenario set?

Options:

- A. The points of a home's value taken off what banks may lend on it, from 0 to 25, until set again. Most countries had no limit in 2000, and there are no data for most on how much was lent on each home, so the change is what is known, and it is what studies measure.
- B. The limit itself, such as 80%. Its effect depends on how many borrowers want more, which needs those data.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1077

### D2. What does it do to mortgages?

Alam and others (2019) study limits in 58 countries from 2000 to 2016. A point off lowers household credit by 0.65% in a year for the 46 tightenings of less than 10 points, 3.8 points on average, and by 0.36% for the 22 of 10 to 25 points, 14.2 on average. That is 0.46% for the mean point.

Options:

- A. A new mortgage is P247 = 1.33% smaller per point, and P246 = 35% of the loans are made anew in a year, so a point takes 0.46% off in the first year and 1.33% in the end. Loans made under a limit also leave a wider margin: a price has to fall by as much more before the bank loses anything.
- B. A cap on the growth of mortgages. It binds only in booms, and studies find effects in all times.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-25.
Row: ADR 1078

### D3. What does it do to house prices?

Options:

- A. What people would pay falls by P248 = 0.9% per point, the 9% that Lyons (2018) finds for 10 points in Ireland's boom and bust, holding rents constant. Other estimates for Ireland give 0.15% to 0.5% of price for 1% of credit, or 0.2% to 0.7% a point, and 1.2% to 1.6% a point in a structural model (Arigoni, McCann and Yao 2022).
- B. Nothing. Credit would then have no part in booms, against Favara and Imbs (2015), who trace a third to a half of the rise of house prices in the United States before 2007 to it.

Prices get there at the pace of ADR 1070. A point lowers them by 0.1% in a year, less than the 0.3% that the average tightening in Alam and others brings (2.0% for 7.2 points).

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-25.
Row: ADR 1079

## Results

Measured 2026-12-25 on the CI pack, set up as in RFC 0612, with `section.consumption` on. The United States takes 10 points off what may be lent on a home in month 25.

- **Mortgages** are 4.5% lower after a year and 16% after eight. House prices are 1% lower after a year, 7% after three and 12% after six.
- **Real spending** changes by less than 0.5% in either direction, 0.4% lower after four years. The price level is 1.2% lower after eight.
- **Boom:** with home prices pushed up by 20% as the limit starts, prices are 4% lower than without the limit two years later and 7% lower after three.
- **Bust:** with home prices pushed down by a third, banks lose a sixth less on mortgages, their capital falls to 12.0% of their weighted assets in place of 11.5%, and loans cost 0.09 points less after a year. Spending falls by 1% to 1.6% more in the second year, since households pay down debt faster. A limit set as homes fall
  protects banks and costs spending, so one set in the boom does more.

## Known limits

- A limit on debt over income works through the same channel in the studies and has no edit of its own.
- Households shut out of buying do not rent instead, since the model has no rents.
- P248 comes from one country with a large boom.

## Tests

1. A limit 10 points tighter takes 4.6% off mortgages in a year and at least twice as much in five, in its country alone. Lifted, they come back.
2. In a boom that ends, a limit lowers the peak of prices and of credit, and what banks lose after it.
3. The edit is refused by name without `section.housing` or `section.banks`, and out of range below 0 and above 25 points.

## Spec changes

- 9.10, 14.2, 17.1 (P247, P248); money SPEC, Mortgages. The banks section of the snapshot has the tag 0x3A6E_6F22.

## References

- Alam, Z., Alter, A., Eiseman, J., Gelos, G., Kang, H., Narita, M., Nier, E. and Wang, N. (2019). Digging deeper: evidence on the effects of macroprudential policies from a new database. IMF working paper 19/66.
- Arigoni, F., McCann, F. and Yao, F. (2022). Mortgage credit and house prices: evidence to inform macro-prudential policy. Central Bank of Ireland, Financial Stability Note 11.
- Favara, G. and Imbs, J. (2015). Credit supply and the price of housing. American Economic Review 105(3).
- Lyons, R. (2018). Credit conditions and the housing price ratio: evidence from Ireland's boom and bust. Journal of Housing Economics 42.
