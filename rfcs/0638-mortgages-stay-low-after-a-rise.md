# RFC 0638. Mortgages stay low for years after a rise of the rate

Status: accepted
Date: 2026-12-26
Design sections: 9.10, 17.1 (P268, P273); money SPEC (Mortgages)
Release: 1.0, P5b (#1871)
Research: none of its own; the source is the one of RFC 0631

## Summary

RFC 0631 has fewer mortgages made when they are dearer, and the loans in place follow as they are made anew, 35% a year. So when the rate comes down again, mortgages come back at 35% a year too. In the source that RFC 0631 fits its number to, they are still falling in the fourth year. This RFC gives the answer to the rate its own speed, fitted to the same four years.

It was found because the rate-shock score with `section.output_target` on, which is not in the gate's configuration, misses its credit criterion (#1871). The criterion and its window stay as they are.

## Decisions

### D1. How fast do mortgages follow the mortgage rate?

Jordà, Schularick and Taylor (2015, Tables 5 and 6): after an instrumented rise of a point in the short rate, which stands at 1.00, 1.31, 1.02, 0.80 and 0.39 points in the year of the rise and the four after it, mortgages over GDP are lower by:

| Points of GDP, years after | 1 | 2 | 3 | 4 | Root mean square miss |
|---|---|---|---|---|---|
| 14 countries, 1870 to 2010 | 1.19 | 1.87 | 2.35 | 2.82 | |
| 35% a year, P268 = 7 (RFC 0631) | 1.1 | 1.9 | 2.1 | 2.0 | 0.45 |
| 35% a year, best P268 (8.2) | 1.3 | 2.2 | 2.5 | 2.3 | 0.32 |
| 12% a year, P268 = 18 | 1.0 | 1.9 | 2.4 | 2.7 | 0.13 |
| 5% a year, 40 | 0.9 | 1.8 | 2.5 | 2.8 | 0.15 |
| 20% a year, 12 | 1.1 | 2.0 | 2.5 | 2.6 | 0.16 |

The rate runs straight between the years, and mortgages are 40% of GDP as in RFC 0631.

- A. What households owe goes P273 = 12% of the way in a year to a level P268 = 18, a log, lower per unit of the real mortgage rate over that of the first month: the pair with the smallest miss. In the first year a point for good takes off 2.2%, as before (2.4%). Net new mortgages would answer a point of the mortgage rate by 3.9% of mortgages a year, where Drechsler, Savov, Schnabl and Supera (2024) measure 4.3%.
- B. Leave it at 35% and 7. Mortgages then turn back in the fourth year of a rise that they are still falling in.
- C. P246 itself at 12%. It is read from what banks lose when home prices fall (ADR 1076), where a loan refinanced at a new price counts as new. A household that refinances does not come to owe less.

Loans that end for other reasons than a lower rate are few: 0.5% a month of United States mortgages whose rate is below the market's are prepaid (Berger, Milbradt, Tourre and Vavra 2018), some 6% a year before what is repaid on schedule. Where mortgages are long, debt stays low for a decade or more after a rise in a model fitted to the United States (Gelain, Lansing and Natvik 2017).

The level moves in logs, so a real rate far from the first month's takes off or adds the same share each month. Under RFC 0631 a rate far below it added more and more.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26; amends ADR 1119.
Row: ADR 1126

## Results

The rate-shock score at the P5b gate, CI pack, 32 members, a surprise rise of 1 point in the United States, 2026-12-26. "Before" is main af29bab6 with #1868.

| | Gate, before | Gate, after | With `section.output_target`, before | after |
|---|---|---|---|---|
| Output at its lowest | -0.16%, month 6 | -0.14%, month 7 | -0.29%, month 7 | -0.25%, month 8 |
| Output, months 6 to 24 | -0.09% | -0.10% | -0.17% | -0.19% |
| Prices, months 24 to 48 | -0.10% | -0.11% | -0.12% | -0.13% |
| Currency on impact | +1.95% | +1.95% | +1.95% | +1.95% |
| Real credit, months 12 to 36 | -0.10% | -0.18% | +0.05%, not met | -0.05% |
| Mortgages, month 6, of all credit | -0.62% | -0.54% | -0.62% | -0.54% |
| Mortgages, month 24 | -0.16% | -0.27% | -0.04% | -0.18% |

Every criterion is met in both. With the section on, real credit is still above the baseline from month 24 to month 39 (+0.08% at most), since prices are lower while mortgages are nearly back. The P5a gate has no banks and is unchanged.

A hundred years of members 0 to 3 without a shock, with everything of the gate's configuration on, last as before: the yearly inflation of the United States moves by 0.03 to 0.12 points in every decade, and the worst country by 2.5 (2.4 before).

## Known limits

- Four yearly figures fix two numbers. Speeds from 5% to 20% a year fit nearly as well, each with its own P268, and part ways only after the fourth year.
- Mortgages follow the policy rate at once and in full (RFC 0631).

## Tests

1. A real mortgage rate a point higher for good takes P273 times P268, 2.2%, off mortgages in a year; the neighbour's stay.
2. The rate-shock score at the P5b gate, with and without `section.output_target`.

## Spec changes

- 9.10, 17.1; money SPEC (Mortgages, parameters). The banks section of the snapshot has the tag 0x3A6E_6F30. Banks and housing are off by default, so no golden moves.

## References

- Berger, D., K. Milbradt, F. Tourre and J. Vavra (2018). Mortgage prepayment and path-dependent effects of monetary policy. Working paper, October 2018.
- Drechsler, I., A. Savov, P. Schnabl and D. Supera (2024). Monetary policy and the mortgage market. Federal Reserve Bank of Kansas City, Jackson Hole symposium.
- Gelain, P., K. Lansing and G. Natvik (2017). Leaning against the credit cycle. Federal Reserve Bank of San Francisco Working Paper 2017-18.
- Jordà, Ò., M. Schularick and A. M. Taylor (2015). Betting the house. Journal of International Economics 96(S1).
