# RFC 0685. Earnings abroad come after the wear of capital

Status: accepted
Date: 2026-12-29
Design sections: 9.1, 16; econ SPEC (Pack additions, Foreign owners); amends ADR 0309
Release: 1.0, P9 (#1860)
Research: none of its own; the source is read below

## Summary

The pack gives the owners of foreign firms their share of the whole operating surplus. Part of that surplus only replaces capital that wears out, and it is no income. The balance of payments leaves it out: earnings of a direct investment enterprise are measured after the consumption of fixed capital (BPM6, 11.45). So income from abroad is too large in the model's first month, and each country's trade balance, which is its current account less that income (ADR 0315), is off by as much. RFC 0629 found it, and #1860 left it for the next build of the pack.

## Decisions

### D1. How much of a surplus is wear?

- A. PWT's: its depreciation rate times its capital over GDP of the origin year, over what labour leaves of GDP. The same series give the initial drift (ADR 0103), so the pack needs no new source.
- B. The World Bank's consumption of fixed capital, in percent of national income. It is an estimate from the same kind of data and one more source.
- C. A rate by industry, from the capital accounts of each. The sources of 2000 have it for some twenty rich countries.

Recommendation: A.

### D2. Who gets it?

- A. The host. The share of the surplus that goes abroad is less by the wear's part, and what is left out is paid at home, where the capital is replaced.
- B. A fund that buys the capital goods. With capital on, `investment` already does this with what enterprises keep.

Recommendation: A. The final demand of the pack holds all investment, replacement included, and households pay for it out of what the country keeps.

Decision: A of D1 and A of D2, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-29; amends ADR 0309.
Row: ADR 1233

## Tests

1. On made-up series the wear of three countries is what the formula gives: one of its own, one of two economies by GDP, one without data at the world's mean.
2. At the next build of the full pack, before its stored results are approved: the United States' wear is within two points of GDP of what its national accounts have for 2000 (consumption of fixed capital, NIPA table 1.7.5), and every country's is 5% to 25% of GDP. The build prints the range over countries of the wear's part of the surplus.

Test 2 needs an owner-side build. Until then no pack changes and no result moves.

## Spec changes

- econ SPEC, Pack additions (`foreign_g`, `foreign_wear`) and Foreign owners.

## Sources

- International Monetary Fund (2009). Balance of payments and international investment position manual, sixth edition (BPM6), paragraph 11.45, as read in RFC 0629.
