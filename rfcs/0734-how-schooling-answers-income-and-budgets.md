# RFC 0734. How schooling answers income and school budgets

Status: accepted
Date: 2027-01-02
Design sections: 6.3, 17.1 (P164); specs/pop/SPEC.md; ADRs 0032, 0720, 0730, 0731
Release: 1.0, P9 (#2044)

## Summary

In the model people move from one level of schooling to the next at the yearly rates of their country in 2000, times a factor f. ADR 0032 has f answer two things: what households earn per person, and what the government spends per student, each against the first year of a run. Both elasticities (P164) have been 0, so schooling answered nothing. This RFC sets them from studies, 0.05 for income and 0.47 for spending, and has spending count beside income.

## The record

**Income counts for little.** Behrman and Knowles (1999, p. 214) went through 42 studies of 21 countries. The median elasticity of a child's schooling to household income is 0.07, and few exceed 0.20. Their own for Vietnam is 0.19 for grades passed per year.

**Spending, compared between countries, shows no clear effect.** Clemens (2004, table 6) finds none that is significant on how fast enrolment rose from 1960 to 2000. Al-Samarrai (2002) finds a slope of -0.02 for enrolment on spending over income, not significant, and of 0.07 for pupils who reach grade 5 on spending per pupil. In an African panel it is 0.21 to 0.28 for primary school and 0.33 to 0.44 for secondary (Anyanwu and Erhijakpor 2007). In such comparisons the countries that spend more differ in much else, so they can't tell what more money does.

**Two studies can, since rules and not wishes set who got more.**

- United States, pupils born from 1955 to 1985: courts made states spend more on poor districts. 10% more per pupil through all 12 years brought 0.31 years of schooling more (Jackson, Johnson and Persico 2016).
- Brazil, 1982 to 1985: towns just above a population limit got more money and spent 20% more per person, on schools, roads and housing together. Of people aged 19 to 28 in 1991, those of these towns had 7% more schooling, 0.3 years on 4.3. By 2000 the gap was 4% (Litschig and Morrison 2013; Carvalho Filho and Litschig 2022, table 2).

Both are about pupils who were at school before 2000. For Brazil I take it that school budgets rose as much as all spending did; the study gives no figure for schools alone.

## Decisions

### D1. Against what does spending count?

Most of a school's budget is pay. Where everyone earns twice as much, a school that spends twice as much has the teachers that it had.

- A. Its own level in the first year, at constant prices (ADR 0032 as built). Then every country that grows educates nearly everyone to the top in the end, for teachers who merely earn more.
- B. Income: what counts is spending per student over income per person, against that of the first year with both. So `f = (income / first year's)^a (spending over income / first year's)^b`. A run without budgets has no spending, and then only income counts.

Recommendation: B. Both studies compare places with the same pay, so that is what they measured.

Decision: B, under the owner's standing rule (law 9, ADR 0528).
Row: ADR 1337

### D2. Which values?

f multiplies the chance of each step, and a study gives years of schooling. So each finding is put through the model's own steps, with the rates of a country like the one studied, and solved for the elasticity of f:

| Finding | Rates | Elasticity of f |
|---|---|---|
| Income, 0.07 of years | China, rest of the world, Portugal, Romania | 0.047 to 0.056 |
| Income, 0.20 of years | the same | 0.14 to 0.24 |
| Spending, 10% for 0.31 years | United States | 0.79 |
| Spending, 20% for 7% of years in 1991 | the rest of the world's, lowered to 4.3 years | 0.28 |
| The same people in 2000, 4% | the same | 0.16 |

- A. 0.05 for income. For spending 0.47, the geometric mean of 0.79 and 0.28. Ranges 0.05 to 0.20 and 0.16 to 0.79.
- B. 0 for spending, as between countries.
- C. A fit to how schooling changed from 2000 to 2010. Most of that change came with time in every country (Clemens 2004), so a fit would hand time's part to income.

Recommendation: A.

Decision: A, under the owner's standing rule (law 9, ADR 0528).
Row: ADR 1338

## What it leaves open

Schooling rose everywhere with time. Clemens finds that enrolment followed a logistic curve in time, at much the same speed in every country. The model has the rates of 2000 for good, so new pupils do no better in 2050 than in 2000 but for income and budgets. That is #2224.

## Limits

Written before any run with the values.

1. With both ratios at 1, and wherever population is off, every result stays as it is to the last bit.
2. Put through the steps of the United States' rates, 10% more spending at the same income gives 0.2 to 0.45 years more, and 10% more income gives less than 0.1.
3. In a run, a government that spends more of its budget on schools gets more people with secondary schooling than without, and one that merely grows with its country's income gets what income alone gives.
4. Small map, 2000 to 2010: births and people of every country are given before and after. Births of no country move by more than 0.5%, since ten years of income growth move f by 5% at the most and few of those pupils have children by 2010.

## Results

2027-01-02, the small map. All four limits are met.

1. At both ratios 1, f is 1 and the shares are the fitted rates bit for bit (`income_above_the_first_year_reference_raises_the_response`). Of the stored hashes only the 20 lines of the run with the P4 gate's sections change (`people` in `tests/golden/p2-sections.txt`).
2. On the United States' rates, 13.48 years of schooling become 0.22 more with a tenth more spending and 0.08 more with a tenth more income (`schooling_answers_budgets_and_income_as_the_studies_found`). The second is above 0.02, what the elasticity alone gives, since a chance near 1 soon reaches it.
3. Half as much again of the budget for schools, for two years, raises the share with secondary schooling (`a_government_that_spends_more_on_schools_gets_more_people_through_them`). Spending that grows with income leaves the ratio at 1 (`without_spending_added_the_spend_ratio_stays_one`).
4. To July 2010, with people and migration on and budgets off, since the small map has no tables for them:

| Income elasticity | Births, largest change | People, largest change | Secondary schooling at 20 to 39, largest change |
|---|---|---|---|
| 0.05 | +0.06% (rest of the world), -0.007% (Croatia) | +0.007% (Bulgaria) | -0.20 points (Bulgaria), +0.10 (Estonia) |
| 0.20, the top of the range | +0.23% (rest of the world), -0.03% (China) | +0.03% (Bulgaria) | -0.80 points (Bulgaria), +0.27 (Estonia) |

So P4's figures for 2010 hardly move. Real incomes per person end between 0.76 and 1.29 of the first year's there, for that run has no growth of productivity.

With `section.growth` on, real incomes per person in 2050 are 1.7 to 2.6 times those of the first year. Against the same run without the response, by then:

| Income elasticity | Births, largest change | People, largest change | Secondary schooling at 20 to 39, largest change |
|---|---|---|---|
| 0.05 | -0.4% (rest of the world) | -0.2% (rest of the world) | +3.3 points (China) |
| 0.20 | -1.6% (rest of the world) | -0.9% (rest of the world) | +10.0 points (China) |

Budgets were tested in the test world only, since the small map has none.

## Spec changes

- 6.3 and `specs/pop/SPEC.md`: f and its two elasticities. The marked shortcut goes.
- 17.1, P164: the values, their sources and ranges.

## References

- Al-Samarrai, S. (2002). Achieving education for all: how much does money matter? DFID education paper 57.
- Anyanwu, J. C. and Erhijakpor, A. E. O. (2007). Education expenditures and school enrolment in Africa. African Development Bank working paper 92.
- Behrman, J. R. and Knowles, J. C. (1999). Household income and child schooling in Vietnam. World Bank Economic Review 13(2), 211 to 256.
- Carvalho Filho, I. de and Litschig, S. (2022). Long-run impacts of intergovernmental transfers. Journal of Human Resources 57(3), 868 to 917.
- Clemens, M. A. (2004). The long walk to school. Center for Global Development working paper 37.
- Jackson, C. K., Johnson, R. C. and Persico, C. (2016). The effects of school spending on educational and economic outcomes. Quarterly Journal of Economics 131(1), 157 to 218.
- Litschig, S. and Morrison, K. M. (2013). The impact of intergovernmental transfers on education outcomes and poverty reduction. American Economic Journal: Applied Economics 5(4), 206 to 240.
