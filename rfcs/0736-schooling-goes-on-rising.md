# RFC 0736. Schooling goes on rising

Status: accepted
Date: 2027-01-02
Design sections: 6.3, 17.1; specs/pop/SPEC.md; ADRs 0730, 0731, 1337, 1338
Release: 1.0, P9 (#2224)

## Summary

In the model, pupils of every later year go on to the next school as often as those from 1995 to 2000 did, but for what income and school budgets change (RFC 0734). In the record they go on more often from one year to the next. With `section.school_trend`, off by default, each country's pupils do so at the pace that its people of 2000 tell by their ages.

## The record

Clemens (2004, Center for Global Development working paper 37) finds that enrolment since 1960 rose along a logistic curve in time, much alike in all countries, and that spending adds little to it.

The pack holds each country's people of 2000 by age and schooling. Who is 60 then went to school in the 1950s, and who is 30 in the 1980s. So the ages are a record of schooling before 2000, and a rule can be tested on it: take the people aged 45 to 64, and guess how many of those aged 30 to 39 went on to the next school. Points off, in the 32 countries of the small map, by people and by country:

| School | As many as at 45 to 49 | The country's own pace from ages 45 to 64 | The middle country's pace |
|---|---|---|---|
| Primary | 5.5, 1.3 | 0.7, 0.5 | 7.9, 1.3 |
| Secondary | 10.8, 10.1 | 4.6, 3.5 | 11.2, 3.6 |
| Higher | 1.3, 4.2 | 4.1, 4.5 | 4.4, 3.7 |

The same from five and ten years older people gives the same order: for higher education no pace beats a pace there.

The pace is a straight line in logs of the odds. One in logs of the chance per year does as well for secondary school, 4.0 points by country at the middle pace where the odds give 3.6.

## Decisions

### D1. What rises?

- A. Nothing (today).
- B. The odds of going on into primary and into secondary school, each at the country's own pace.
- C. All three steps.
- D. B at one pace for all countries.

Recommendation: B. The own pace leaves half of the error or less at both. For higher education A is better than C in all three tests. More people still get there, since more finish secondary school. D does as well by country and far worse by people, since the rest of the world rises more slowly than the middle country.

Decision: B, under the owner's standing rule (law 9, ADR 0528).
Row: ADR 1340

### D2. How is the pace read, and how does it act?

The pace is the slope of the least squares line through the log odds at ages 30 to 64, where 0.5% to 99.5% went on, with three such ages at least. From the second year on, each January, the odds that a pupil who passes all ages at the country's rates takes the step rise by it. The chance of not taking it is a product over entry and the years after, so each factor goes to the same power. The year 2000 stays as it is.

Decision: as said, under the owner's standing rule (law 9, ADR 0528).
Row: ADR 1341

## What it leaves out

- People with more schooling live longer, so the old who are left had more of it than all of their age did. That makes the pace a little too slow.
- A country whose schools closed in a war has a pace that the next decades may not keep.
- A pace can be negative, and the rule then lowers that country's odds every year for as long as a run lasts. On the small map it is so for secondary school in Germany (-0.0019 a year) and Denmark (-0.0024), which changes next to nothing. Countries whose schools closed in a war or after 1990 may have a clearly negative one. The test prints each such country with its pace and its people. Whether such a pace is held at 0 is decided on the full map's figures, before the switch can become the default.

## Limits

Written before any run with the rule, and before anything was read on the full map.

1. Off, every result stays as it is to the last bit.
2. On the full map, with its 200 countries of which 31 are on the small one, the own pace leaves at most 0.6 of the error for primary and for secondary school, by people and by country, in all three tests. If it doesn't, the switch stays off.
3. It doesn't become the default before the coordinator has births and people of 2010 on the full map with it and without. Whether they come nearer to the United Nations' decides nothing; limit 2 does.

## Results

1. Met: no stored hash changes.
2. Open, it needs the full map. On the small map the pace leaves 0.13 to 0.45 of the error for primary and 0.23 to 0.50 for secondary school, over the three tests and both ways of counting.
3. Open.

2027-01-02, the small map, with people and migration on, against the same run without the switch:

| | To July 2010 | To 2050, with growth |
|---|---|---|
| Births, largest change | -1.0% (rest of the world) | -3.5% (rest of the world) |
| People, largest change | -0.1% (rest of the world) | -2.7% (rest of the world) |
| The world's people | -0.1% | -1.9% |
| Secondary schooling at 20 to 39, largest change | +1.5 points (Portugal) | +20 points (rest of the world) |

In 2010 births within 0.3 of the United Nations' figures are 32.6% of people with the switch and without, and no country crosses the line. The rest of the world moves away from its figure, 2.72 births where it had 2.75 and the United Nations count 3.07. That counts against making it the default, whatever limit 2 says.

Higher education rose by 11.1 points from 2000 to 2010 among people of 25 to 34 in 23 rich countries, and by 2.2 in the model, with the switch and without. That gap is #2230.

## Spec changes

- 6.3 and `specs/pop/SPEC.md`: the rise and its switch.
- `specs/SWITCHES.md`: `section.school_trend`.
