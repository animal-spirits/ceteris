# RFC 0722. Births go on falling at each country's own pace

Status: accepted
Date: 2027-01-01
Design sections: 6.2, 17.1 (P365); pop SPEC (Fertility); extends RFC 0662
Release: 1.0, P4 (#1920; the part of #2041 that it does not mend is below)
Research: none of its own; the sources are read below

## Summary

At the same schooling births fall by 0.049 a year in every country. In 2010 they are then within 0.3 of the United Nations' for 79.9% of the world's people, where the P4 gate asks for 90%. Some of the countries that miss were already going faster or slower before 2000. This RFC reads each country's pace of the ten years before the origin and lets a part of it go on, less every year. The same was tried for lives and failed the limit set for it, so lives stay as they are.

## Decisions

### D1. Does a country's own pace go on?

| Source | Data | Finding |
|---|---|---|
| National Research Council (2000), *Beyond Six Billion*, ch. 3 | births in developing countries by five years, 1950-55 to 1990-95 | "The pace of change in the previous 5-year period is strongly related to pace in the following period" |
| Raftery, Chunn, Gerland and Sevcikova (2013) | lives of men since 1950 | each country gains along a curve of its own; over ten years that were held out lives are missed by 1.07 years on average, AIDS countries left out |
| United Nations (2024), fitted here | births and lives of 197 countries of 100,000 people or more, 1950 to 2000 | births: yes, 0.82 of the own pace is left after a year. Lives: no, see the results |

- A. As now: one pace for all.
- B. What a country's pace of the last ten years was over that of the middle country goes on, and the same part of it is lost every year. For births and for lives.
- C. As B, for births alone.
- D. A curve of its own for each country (Alkema et al. 2011; Raftery et al. 2013). Its parameters are fitted to each country's past and aren't printed, and after 2000 nothing in the run could change it.
- E. The causes one by one: family planning, conflict, AIDS. Each needs a series by country that the pack lacks (#731, #1894).

B was the recommendation when the limits below were written. Lives failed the first of them, so it is C. It takes one number, and the own pace fades, so that in the long run schooling decides as before.

Decision: C, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2027-01-01.
Row: 1316

### D2. What is a country's own pace, and how long does it last?

The yearly fall from 1990 to 2000 over the part of the last child that is left (RFC 0662 D2), less that of the middle country. A country whose families were small already has none.

- A. The part that is kept fitted to the United Nations' figures from 1950 to 2000: P365 = 0.82 a year, by least squares over the next five and the next ten years. Nothing after 2000 is used.
- B. Fitted to 2000 to 2010 too. The gate compares those years, so that would be the answer written into the question.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2027-01-01.
Row: 1317

## Limits

Written before the own pace was compared with any year after 1990.

1. On the United Nations' figures: fitted to the periods up to 1990, the own pace misses the change from 1990 to 2000 by less than one pace for all does, for births and for lives.
2. A pack without the table runs as before, to the bit.
3. Full pack, 2000 to 2010: the two lines of the P4 gate as they stand, births within 0.3 and lives within 1.5 years for 90% of people. If they are missed, they stay missed, and the countries are listed.

## Results

1. What is left after a year, and the miss of the yearly change from 1990 to 2000 over that of the middle country:

| | Left, fitted to 2000 | Fitted to 1990 | Root mean square miss, one pace for all | With the own pace | |
|---|---|---|---|---|---|
| Births per woman a year | 0.82 (five years ahead 0.79, ten 0.84) | 0.80 | 0.0718 | 0.0630 | met |
| Log of lives over the longest a year | 0.00 | 0.00 | 0.00636 | 0.00636 | missed |

   Wars, AIDS and the end of the Soviet Union break the pace of lives: of what Cambodia lost to 1980 the opposite came back. Fitted by least absolute misses, which such countries weigh on less, 0.86 of the pace of births is left and 0.76 of that of lives. The mean miss of lives then falls by 9%, and the root mean square miss still grows. A rule that only one of two measures supports isn't taken.

2. The CI pack has no such table. Its stored results don't move.
3. Not run yet: the table comes with the next build of the full pack's tables (`scripts/p4-gate.sh`). Taken by hand from the run of 28 December, whose births were right for 83.4% of people, the own pace makes it 88%. Nigeria and the Congo come within the limit, Ethiopia and Pakistan do not. The same by hand for lives would have taken them from 80.6% to 79%.

No simple rule that knows only the years before 2000 gets lives right for 90% of people in 2010. Lives closing on the longest at one speed get 77%, the gain that countries of the same level had before gets 64%, and the country's own last ten years again 77%. The model, which also counts incomes, gets 85.3%.

## What it does not do

- Lives keep one pace for all. What is left of their miss (#2041) is AIDS and its treatment after 2000 (#731), and Bangladesh, Mexico and the Philippines.
- The own pace of a country says nothing of its cause, so a player's policy can't change it.

## Spec changes

- `spec/06` 6.2, `spec/17` P365, `specs/pop/SPEC.md`, the pack's table `econ_fertility_trend`.

## References

- Alkema, L. et al. (2011). Probabilistic Projections of the Total Fertility Rate for All Countries. Demography 48.
- National Research Council (2000). Beyond Six Billion: Forecasting the World's Population. National Academies Press, chapter 3.
- Raftery, A., Chunn, J., Gerland, P. and Sevcikova, H. (2013). Bayesian Probabilistic Projections of Life Expectancy for All Countries. Demography 50(3).
- United Nations, Department of Economic and Social Affairs, Population Division (2024). World Population Prospects 2024.
