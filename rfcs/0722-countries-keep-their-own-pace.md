# RFC 0722. Countries keep a pace of their own

Status: accepted
Date: 2027-01-01
Design sections: 6.2, 17.1 (@P1, @P2); pop SPEC (Fertility, Health); extends RFCs 0657 and 0662
Release: 1.0, P4 (#1920, #2041)
Research: none of its own; the sources are read below

## Summary

At the same schooling births fall by 0.049 a year in every country, and every country closes the same part of its distance to the longest lives. In 2010 births are then within 0.3 of the United Nations' for 79.9% of the world's people and lives within 1.5 years for 85.3%, where the P4 gate asks for 90%. The countries that miss were already going faster or slower before 2000. This RFC reads each country's pace of the ten years before the origin and lets a part of it go on, less every year.

## Decisions

### D1. Does a country's own pace go on?

| Source | Data | Finding |
|---|---|---|
| National Research Council (2000), *Beyond Six Billion*, ch. 3 | births in developing countries by five years, 1950-55 to 1990-95 | "The pace of change in the previous 5-year period is strongly related to pace in the following period" |
| Raftery, Chunn, Gerland and Sevcikova (2013) | lives of men since 1950 | each country gains along a curve of its own; over ten years that were held out lives are missed by 1.07 years on average, AIDS countries left out |
| United Nations (2024), fitted here | births and lives of @N countries, 1950 to 2000 | @FIT |

- A. As now: one pace for all.
- B. What a country's pace of the last ten years was over that of the others goes on, and the same part of it is lost every year.
- C. A curve of its own for each country (Alkema et al. 2011; Raftery et al. 2013). Its parameters are fitted to each country's past and aren't printed, and after 2000 nothing in the run could change it.
- D. The causes one by one: family planning, conflict, AIDS. Each needs a series by country that the pack lacks (#731, #1894).

Recommendation: B. It is what the record of 1950 to 2000 shows, it takes one number each for births and lives, and it fades, so that in the long run schooling, income and the record decide as before.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2027-01-01.
Row: @R1

### D2. What is a country's own pace, and how long does it last?

Births: the yearly fall from 1990 to 2000 over the part of the last child that is left (RFC 0662 D2), less that of the middle country. A country whose families were small already has none.

Lives: the log of its life expectancy over the longest-lived country's, in 2000 less what was left in 2000 of that in 1990 (half closes in 32.8 years, RFC 0657), a year, less that of the middle country.

- A. The part that is kept fitted to the United Nations' figures from 1950 to 2000 in the countries with 100,000 people or more: @P1 for births and @P2 for lives. Nothing after 2000 is used.
- B. Fitted to 2000 to 2010 too. The gate compares those years, so that would be the answer written into the question.

Recommendation: A. What the pace brought to lives closes again as the rest of the distance does.

Decision: A, recommended, taken under the same rule, 2027-01-01.
Row: @R2

## Limits

Written before a run with the own pace was compared with the years after 2000.

1. On the United Nations' figures: fitted to the periods up to 1990, the own pace misses the change from 1990 to 2000 by less than one pace for all does, for births and for lives.
2. A pack without the table runs as before, to the bit.
3. Full pack, 2000 to 2010: the two lines of the P4 gate as they stand, births within 0.3 and lives within 1.5 years for 90% of people. If they are missed, they stay missed, and the countries are listed.

## Results

@RESULTS

## What it does not do

- AIDS has no effect of its own. Its countries lost years before 2000, and that loss goes on and fades. What treatment did after 2004 isn't there (#731).
- The own pace of a country says nothing of its cause, so a player's policy can't change it.

## Spec changes

- `spec/06` 6.2, `spec/17` @P1 and @P2, `specs/pop/SPEC.md`, the pack's table `econ_paces`.

## References

- National Research Council (2000). Beyond Six Billion: Forecasting the World's Population. National Academies Press, chapter 3.
- Raftery, A., Chunn, J., Gerland, P. and Sevcikova, H. (2013). Bayesian Probabilistic Projections of Life Expectancy for All Countries. Demography 50(3).
- United Nations, Department of Economic and Social Affairs, Population Division (2024). World Population Prospects 2024.
