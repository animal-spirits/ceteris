# RFC 0731. Small families go on at their own pace too

Status: accepted
Date: 2027-01-02
Design sections: 6.2, 17.1 (P368); pop SPEC (Fertility); extends RFC 0722
Release: 1.0, P4 (#1920)
Research: none of its own; the sources are read below

## Summary

RFC 0722 lets births go on falling at each country's own pace and leaves out the countries that are below 1.77 children already, with a third of the world's people. Nobody had tested that. On the years before 2000 their own fall goes on as well, though less of it is left every year. This RFC builds it behind `section.small_families`, off until the full pack has run with it. The gate's line for births then comes to about 87.6% of people, from 89.2%, where 90% is asked. The same test was done again for lives, and there the own pace stays out.

## Decisions

### D1. Does the fall of a country below 1.77 children go on?

What was known by 2000:

| Source | Finding |
|---|---|
| Bongaarts (2001) | Much of the low is mothers having children later. Births may rise modestly once that ends. The United Nations expected 1.7 to 1.9 by 2050. |
| Lesthaeghe and Moors (2000) | Most of Eastern Europe stays very low, often below 1.5, for at least another decade. Not much of a rise in Italy and Spain. |
| United Nations (2024), fitted here on 1960 to 1990 | The own fall of the last ten years goes on in the 1990s (below). |

- A. As now: a country below 1.77 goes back towards it, 11% of the way in five years (P318).
- B. As A, less the country's own fall: by how much more than the rule its births fell from 1990 to 2000. A part of that is lost every year.
- C. As B without the way back.

Each was fitted on periods that end by 1990 and judged on 1990 to 2000, in the 20 countries of 100,000 people or more that were below 1.77 in 1990. The figure is the root mean square miss in births per woman over the ten years.

| | 1990 to 2000 | 1980 to 1990, 16 countries, fitted to 1980 |
|---|---|---|
| A | 0.265 | 0.184 |
| B | 0.254 | 0.184 |
| C | 0.230 | 0.186 |
| Without the way back, without the own fall | 0.235 | 0.186 |

The own fall brings 17 of the 20 countries nearer to what they did. It was better too when only countries below 2.5 children ten years before were counted, and when the whole fall was taken in place of what is beyond the rule.

By the gate's own measure, the share of these countries' people within 0.3 births, and by the mean miss by people:

| | Share within 0.3, A | B | Mean miss, A | B |
|---|---|---|---|---|
| 1980 to 1990, with P368 | 82.5% | 94.7% | 0.193 | 0.175 |
| 1990 to 2000, fitted to 1990 | 96.9% | 96.9% | 0.181 | 0.165 |
| 1990 to 2000, with P368 | 96.9% | 99.9% | 0.181 | 0.140 |

How sure is it? The gain of B over A in the 1990s is 4%. With any one country left out it is between 3% (Hong Kong) and 15% (Macao). By starting year, each judged with the part fitted on the others: 9% for 1985, 11% for 1990 and 11% for 1995, but 5% worse for 1980 and 51% worse for 1975, when 14 countries were below 1.77 and births in most of them soon levelled off. So the gain is small, holds for every country left out, and rests on the periods from 1985 on.

**The way back has no support from before 2000.** P318 is from countries whose births had turned up by 2010, so it knows the years that the gate compares. By 2000 seven countries had turned up, with two rises in a row: Cuba, Denmark, Finland, Hungary, Luxembourg, Macao and Sweden. Their births then fell by 0.07 on average in the next five years. All countries below 1.77 moved 15% further away from it in five years. What spoke for a way back in 2000 was the reasoning of the forecasters, not the record. After 2000 the record does: from 2000 to 2010 and from 2005 to 2015 the model misses by less with it, 0.200 against 0.224 and 0.180 against 0.219, and over all starts from 1975 to 2005 the two are equal. So it stays in the model, and **with nothing about small families that was learned after 2000, the gate's births are 86.5%**. The same rules with every number from before 2000, the middle country's 0.087 a year included, get 77% as a forecast without a model.

ADR 1263 has P8's gate read a run whose numbers of growth, fuel saving and forecasts are all from years up to 2000. It doesn't name births, and P8's run takes P318 and the two numbers of RFC 0662 (P303, P304) from later studies. Whether the gates of P4 and P8 should read births that way too is the owner's question. This RFC reports both figures.

Recommendation: B. It is what the record before 2000 supports with the way back in place.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2027-01-02.
Row: ADR 1332

### D2. How long does it last?

- A. P368 = 0.59 of it is left after a year, by least squares on the 41 countries below 1.77 from 1960 to 2000, five and ten years ahead. Five years alone give 0.61 and ten 0.53, least absolute misses 0.63 to 0.68.
- B. P365 = 0.82, as for larger families. It misses the 1990s by less (0.21) and the 1980s by far more, 0.30 where A has 0.18, and the years before 2000 taken together give A.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2027-01-02.
Row: ADR 1333

## Limits

The first is RFC 0722's, written before it. The form of the test (all countries below 1.77, the fall beyond the rule) was set before the run. I had seen one other form of it, with the gate's figure of 2010, before that.

1. Fitted to the periods up to 1990, the own fall misses the change from 1990 to 2000 by less than the rule without it does.
2. A pack without `econ_fertility_trend` runs as before, to the bit.
3. The gate's line for births stays as it is: within 0.3 for 90% of people in 2010. It doesn't decide this RFC.

## Results

1. Met: 0.254 against 0.265.
2. Met: the CI pack has no such table, and its stored results don't move.
3. By hand on the run at dea811a6, a way that gave RFC 0722's 89.2% exactly:

| | Births within 0.3 in 2010, % of people |
|---|---|
| Before | 89.2 |
| With `section.small_families` | 87.6 |
| With it and without the way back, so without what was learned after 2000 | 86.5 |

The switch is off by default, so no stored result and no gate line moves until it is turned on.

South Korea comes in (+0.28 from +0.30). Russia goes out (-0.38 from -0.28), with Czechia, Azerbaijan and Estonia. Births in Russia had fallen from 1.91 to 1.19 in the 1990s and grew to 1.59 by 2010. The full pack has not run with it yet.

## Lives, tested again

RFC 0722 left the own pace of lives out because it failed its limit. Pace cut off at 0.006 a year, or weighed by how steady the country's gains had been since 1950, it passes that limit: the root mean square miss over countries is 7% smaller in the 1980s and in the 1990s, and smaller for every start from 1960 to 1995. #2041 left that out because it lowers the gate's line, which is no reason. These are:

| Weighed by steadiness, 0.92 left after a year, fitted to 1950 to 2000 | 1970 to 1980 | 1980 to 1990 | 1990 to 2000 |
|---|---|---|---|
| People within 1.5 years, without and with | 56.2%, 54.7% | 70.8%, 71.7% | 76.6%, 68.0% |
| Mean miss by people, years | 1.76, 1.70 | 1.39, 1.23 | 1.56, 1.60 |
| Root mean square miss over countries, years | 2.89, 2.70 | 3.31, 3.07 | 3.98, 3.73 |
| The same without the 23 African countries where more than 5% of adults had HIV in 1999 | 2.81, 2.65 | 2.93, 2.73 | 2.67, 2.65 |

So the gain of the 1990s is that of the AIDS countries, whose fall goes on. Elsewhere it is 1%, and fewer people are within the limit. A pace that is AIDS in some countries isn't a pace of their own: it needs `section.disease` (#2043). It stays out. The test leaves out incomes, which the model has; with incomes from before 2000 by country it should be done once more (#2041).

Had it gone in, lives would be right for 81% of people by hand on the run at dea811a6, where they are for 85.3%. Of these 4.2 points the 23 AIDS countries are 1.9. If treatment brought all 23 within the limit, which is the most that #2043 can give, lives would come to 89.4% as the model stands and to 87.1% with the own pace.

## What it does not do

- The pace of larger families at the same schooling (P303) and where the fall ends (P304) come from studies of 2012 and 2026, so the model still knows more than a forecaster of 2000 did.
- It knows nothing of why births fell in the 1990s. In Russia it was the end of the Soviet Union.

## Spec changes

- `spec/06` 6.2, `spec/17` P368, `specs/pop/SPEC.md`.

## References

- Bongaarts, J. (2001). The End of the Fertility Transition in the Developed World. Population Council, Policy Research Division Working Paper 152, pp. 20 to 27.
- Lesthaeghe, R. and Moors, G. (2000). Recent Trends in Fertility and Household Formation in the Industrialized World. Review of Population and Social Policy 9, pp. 121 to 170.
- United Nations Economic Commission for Africa (2000). HIV/AIDS and Economic Development in Sub-Saharan Africa. African Development Forum 2000, Theme 1, Table 1.2, after UNAIDS.
- United Nations, Department of Economic and Social Affairs, Population Division (2024). World Population Prospects 2024.
