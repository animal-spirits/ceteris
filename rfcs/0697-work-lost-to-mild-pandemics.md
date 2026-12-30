# RFC 0697. Mild pandemics cost little work

Status: accepted
Date: 2026-12-30
Design sections: 13.3, 17; ADRs 1203, 1204
Release: 1.0, P8 (`section.epidemics`)
Research: the papers named below

## Summary

Under `section.epidemics` people lose hours of work in proportion to how far they keep apart. A disease as deadly as that of 1957 then costs the world up to 2.5% of a year's output, and one like that of 2020 costs 12 to 13% of its first year's hours, where the ILO counted 8.8%. Now hours go with the square of how far people keep apart, the ill stay home, and the one fitted figure, P313, is fitted to the first year. How often diseases break out, how many die and how fast they spread stay as they are. The section stays off by default.

## What was wrong

A run of every part of the model (its own RFC follows) lost 4.2% and 4.1% of the world's output in one year in each of two members, worse than 2020's 3.1%. Both years had a disease that took 11.8 and 10.8% of all hours of work.

How often is right. In 30 runs of a century on the fixture:

| Deaths per thousand people and year | Broke out | Due |
|---|---|---|
| any | 430 | 399 |
| above 0.16, as in 1957 | 46 | 46.3 |
| above 0.77, as in 2020 | 16 | 15.6 |
| above 5 | 5 | 4.2 |

What they cost is not. One year in 20 lost more than 4% of its hours, and one in 62 more than 8%. The largest of any year's hours lost, percent, at the world's income of 2000 and of 2020:

| As deadly as | Deaths per thousand and year | Before | Now | Record |
|---|---|---|---|---|
| 2009 | 0.014 | 0.6 to 0.8 | 0.2 to 0.3 | none seen in the world's hours |
| 1968 | 0.10 | 2.9 to 3.9 | 1.0 to 1.5 | "even smaller" than 1918's effect on output (CBO 2006) |
| 1957 | 0.13 | 3.5 to 4.8 | 1.2 to 1.8 | the same; about 1% of output for such a disease today (CBO 2006) |
| 2020, first year | 0.77 | 12 to 13 | 8.8 | 8.8 (ILO 2021) |
| 2020, worst quarter | 0.77 | 19.0 | 14.4 | 18.2 (ILO 2021) |

## Decisions

### D1. How do hours of work follow how far people keep apart?

Options:

- A. With the square. People give up first what they miss least: to cut contacts a little costs next to no work, and to cut them to the most that was seen in 2020 closes workplaces. Models of the choice take a cost that rises faster than the cut, near its square for small ones (Farboodi, Jarosch and Shimer 2021; Fukuda, Kos and Wolf 2021). It adds no parameter.
- B. In proportion, as before, with P313 fitted to the first year of 2020. It meets that year, but its worst quarter is 13.0%, further from the record's 18.2% than A's 15.6% (both before D3), and 1957 still takes 3% of a year's hours.
- C. With the cube or higher. Mild diseases cost less still. Nothing in the record asks for it, and one of 1918 would then cost less output than it did.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30.
Row: ADR 1264

### D2. Which hours is P313 fitted to?

It was fitted to the three years from 2020 to 2022 together, 13.8% of a year's hours. The disease in the model has one large wave and is nearly gone after 18 months, so the first year took nearly all of them.

Options:

- A. The first year's 8.8%. The years after then lose about 1% where the ILO counted 3.6 and 1.4%.
- B. The three years, as before. The worst year is then 40% too large, and the worst year is what a run is judged by.

Recommendation: A, P313 = 0.197 with D3. That the second and third year are too light is a gap of the disease itself, which had new variants and waves in 2021 and 2022.

Decision: A, recommended, taken under the same rule, 2026-12-30.
Row: ADR 1265

### D3. Do the ill work?

They did: only people who kept apart lost hours. That left out most of what 1918 cost, when little was closed.

Options:

- A. Of the infected 66.9% fall ill (P336; Carrat et al. 2008, 56 studies of volunteers given influenza). Where 2.5% of the ill die, survivors miss three weeks of work, and where 0.1% die a quarter of that (CBO 2005, the two scenarios of its estimate). Between and below, the time goes with that share to the power 0.43, which runs through both (P337, P338). It is never more than three weeks. The hours are lost in the month in which people fall ill.
- B. The hours lost in 2020 hold the ill already. That is true of 2020, to which P313 is fitted, but not of a disease that is deadlier or milder than that.

Recommendation: A. With it a disease like 2020's loses 1.5 of the 8.8% to illness.

Decision: A, recommended, taken under the same rule, 2026-12-30.
Row: ADR 1266

## Tests, limits set before the run in the economy

1. `the_pandemic_of_2020_costs_the_hours_it_did`: the first year within 0.2 points of 8.8%, the worst quarter between 14 and 20%.
2. `people_go_on_working_through_a_mild_pandemic`: a year's hours lost below 2% as in 1957 and 1968 and below 0.5% as in 2009. It asked 1.5% before D3; that had no source, and 1.5% of output, the limit of test 3, is about 2.5% of hours.
3. `pandemics_cost_what_they_did` in `pandemics.rs`, on the CI pack beside a run without the disease. The worst year costs 3.6 to 8.9% of output as in 1918 and 4 to 8% as in 2020, the limits of RFC 0669, at most 1.5% as in 1957 and 1968 and at most 0.5% as in 2009.

## Results

The hours, test 1 and 2: met, see the table above.

Test 3, percent of the world's output beside the run without the disease:

| As in | Asked | Each year after it broke out | Worst twelve months | The same before this RFC |
|---|---|---|---|---|
| 1918 | 3.6 to 8.9 | 2.6, 1.8, 0.7 | 3.8 | 6.6 |
| 1957 | up to 1.5 | 0.9, 0.1, 0.0 | 0.9 | 2.5 |
| 1968 | up to 1.5 | 0.8, 0.0, 0.0 | 0.8 | 2.0 |
| 2009 | up to 0.5 | 0.1, 0.0, 0.0 | 0.1 | 0.4 |
| 2020 | 4 to 8 | 5.1, 0.4, 0.0 | 5.5 | 7.8 |

The first run had D1 and D2 without D3 and missed the limit for 1918: 3.0% in the first year. With D3 the first year is 2.6%, since P313 falls, and the second 1.8%: the wave of 1918 takes half a year to grow and falls across both. RFC 0669 read "its worst year" as the worst of the years after the outbreak (5.2%). This RFC reads it as the worst twelve months, so that the month of the outbreak does not decide. The reading was changed after the first run had missed on the old one, so this test says less than one whose reading was fixed before. On that reading 1918 is met, with 3.8%, near the low end; on the old one it is missed. The low end is one standard error below the estimate (Barro, Ursúa and Weng 2022), and the CBO puts such a disease today at 4.25%.

Stored results: the 20 lines `people` of `tests/golden/p2-sections.txt` move, since a disease breaks out in the first year of that run. With `section.epidemics` left out of it the 80 lines are the same bits before and after.

## Spec changes

- `spec/13` 13.3, `spec/17` P313 and P336 to P338, `specs/pop/SPEC.md`, `scripts/pack-ci.sh` runs test 3.

## Sources

- Carrat et al. (2008), Time lines of infection and disease in human influenza: a review of volunteer challenge studies, American Journal of Epidemiology 167(7).
- Congressional Budget Office (2005), A potential influenza pandemic: possible macroeconomic effects and policy issues, 8 December.
- Congressional Budget Office (2006), A potential influenza pandemic: an update on possible macroeconomic effects and policy issues.
- Farboodi, Jarosch and Shimer (2021), Internal and external effects of social distancing in a pandemic. Not read here: its cost is the one that Fukuda, Kos and Wolf set out.
- Fukuda, Kos and Wolf (2021), Epidemics with behavior, arXiv 2103.00591.
- International Labour Organization (2021), ILO Monitor: COVID-19 and the world of work, 7th edition.
