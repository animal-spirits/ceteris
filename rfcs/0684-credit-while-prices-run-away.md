# RFC 0684. Credit while prices run away

Status: accepted
Date: 2026-12-29
Design sections: 7.4, 9.5, 9.10; econ and money SPECs; amends ADRs 1113, 1115, 1116, 1126 and 1155
Release: 1.0, P9 (#1904)
Research: none of its own; the sources are read below

## Summary

Border costs that double for good end some countries' currencies in a hyperinflation, and the run stops as a sum of money outgrows the ledger. The sum is no payment. It is what firms would like to borrow. Two rules of credit feed the inflation:

1. A lower real rate makes firms and households want more debt: a log of 2.8 and of 18 per unit (ADRs 1113 and 1126). Both were measured on changes of a few points. When prices rise by 300% a year faster than the central bank's rate, households want e^54 times their mortgages, and borrow all that savers have.
2. A firm whose building goods can't be had still counts the month's work as paid for, at the price asked for goods that nobody can get. That sum is taken as national income, on which the transfers to other countries depend, and the owners pay it into the firm (ADRs 1115 and 1155).

## Decisions

### D1. What does a far lower real rate do to credit?

- A. Inflation lowers the real rate that borrowers see up to 15% a year (P327), or up to the trend of a country whose central bank aims for more. Above it a higher rate makes loans dearer as before, and higher inflation makes them no cheaper.
- B. The real rate counts down to some lowest value. The estimates give none.
- C. As now.

Across 100 countries over 36 years, banks lend much less to firms and households where inflation passes 15%, and faster inflation makes no more difference (Boyd, Levine and Smith 2001). In 84 countries from 1980 to 2010 private credit falls with inflation too (Tinoco Zermeño, Venegas Martínez and Torres Preciado 2018). In no hyperinflation did real credit grow without bound.

Recommendation: A.

### D2. What has a firm spent on investment in a month?

- A. The cost of the work it does: what is due, times the part that its stocks reach for, which is the part of the work that system 234 then puts in place.
- B. The cost of the work that is due, as now.

Recommendation: A. The money for the rest never leaves the firm.

Decision: A of D1 and A of D2, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-29.
Rows: ADR 1235 (D1), ADR 1236 (D2)

With them come two repairs. The debt a firm aims for is held to a quarter of the ledger's largest payment, since what is lent is at most what savers hold. And where a country repays all its mortgages, rounding no longer leaves a bank with less than none.

## Tests

Fixed before the runs of the final code; runs of drafts had shown that each cause was there.

1. Fixtures: `inflation_past_the_line_makes_no_loan_cheaper`, `work_without_materials_is_no_spending`, `all_mortgages_can_be_repaid`.
2. CI pack, the rate-rise test at both gates, 32 members: every criterion met before is met after.
3. CI pack, 32 calm runs of 20 years: none stops, and no country's highest inflation of a year rises by more than a point.
4. CI pack, borders 2, 3, 5 and 10 times dearer, 40 years, with dropped zeros (RFC 0686): none stops. World output is no lower than before in the last year that both reach.

## Results

CI pack, 2026-12-29.

**1.** Met.

**2.** Met. Every criterion of both gates is met, with the same printed figures as before.

**3.** Met. None stops. Of 32 runs one prints another figure for its highest inflation, 5.41 points for 5.40, and no currency drops zeros.

**4.** Met but for ten times. There the run goes on to month 406, where the dollar's own prices are 8,200 times the opening's. It is the numeraire, which drops no zeros (RFC 0686, D3).

| Borders, times | Stopped before RFC 0683 | with RFC 0683 | with this RFC and RFC 0686 | World output in the last year that all reach, with RFC 0683 | now |
|---|---|---|---|---|---|
| 2 | month 450 | 271 | none in 480 months | 0.82 | 0.88 |
| 3 | 372 | 119 | none | 0.77 | 0.76 |
| 5 | 320 | 90 | none | 0.78 | 0.78 |
| 10 | 68 | 37 | 407 | 0.92 | 0.93 |

At three times output is a point lower in that year, so that half of the test is missed there.

The hyperinflations are not gone. At twice the border costs China's prices still run away in the third decade, and from three times on several countries never get out of one. What starts them is what #1904 lists: inputs used in fixed proportions, and tiny producers that meet huge orders. At 1.5 times nobody's prices double in 40 years.

## Spec changes

- econ SPEC, investment (what the month's work costs); money SPEC, loans to firms, mortgages and house prices.
- Parameter P327.

## Sources

- Boyd, J. H., Levine, R., and Smith, B. D. (2001). The impact of inflation on financial sector performance. Journal of Monetary Economics 47, 221-248.
- Tinoco Zermeño, M. Á., Venegas Martínez, F., and Torres Preciado, V. H. (2018). Effects of inflation on financial sector performance: new evidence from panel quantile regressions. Investigación Económica 77(303), 94-129.
