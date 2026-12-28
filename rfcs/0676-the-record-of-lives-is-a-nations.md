# RFC 0676. The record of lives is a nation's

Status: accepted
Date: 2026-12-28
Design sections: 6.2, 17.1 (P319); pop SPEC (Mortality); amends RFC 0657 D1
Release: 1.0, P4 (#1920)
Research: none of its own; the sources are read below

## Summary

In RFC 0657 the country with the longest lives goes on as the record has since 1840, and every other country closes part of its distance to it. On the full pack that country is Monaco, with 30,000 people. This RFC asks for at least 100,000 people, which makes it Japan.

## What the second run shows

The gate's first item ran again on 28 December 2026 with the mends of RFC 0674, on the full pack from 2000 to July 2010 with incomes held.

| | Asked | First run | Second run |
|---|---|---|---|
| Births per woman within 0.3 of the United Nations', by people | 90% | 77.7% | 79.9% |
| Life expectancy within 1.5 years, by people | 90% | 65.7% | 80.6% |
| The world's people | within 3% | -0.21% | -0.46% |

RFC 0674 expected 84% for births from the table's rounded figures. The table of the second run gives 84.1% so, since Indonesia and Korea are 0.30 off when rounded. Its third criterion is met.

The longest lives of 2010 in the run are Monaco's, 85.65 years, then Andorra's and San Marino's. Japan comes fourth with 83.76, where the United Nations have 82.92. The rich countries live too long: the United States by 1.7 years.

Oeppen and Vaupel (2002), whose pace of the record is P290, name the holder: "Among nations today, the longest expectation of life, almost 85 years, is enjoyed by Japanese women." Their record is held by nations such as Sweden, Norway, New Zealand and Iceland. Monaco's lives are long because rich people retire there, not because its medicine is ahead.

## Decisions

### D1. Whose lives are the record?

- A. Those of the longest-lived country with at least P319 = 100,000 people; of the longest-lived of all in a world without one. Any threshold up to 100 million picks Japan.
- B. Japan's, by name. The model has no named countries in its rules, and a world without Japan could not run.
- C. As now.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28.
Row: ADR 1214

## Pass criteria

Fixed after the second run and before any run with the rule.

1. A country below the threshold does not lead while one above it is there; a world of small countries keeps the longest-lived.
2. No stored result moves.
3. Full pack: the gate's own line. With incomes held the change moves every country's life expectancy of 2010 by the same factor, 83.3 to 83.4 over 83.76. From the second run's table I expect lives within 1.5 years for 85% of people, so still a miss.

## What is left

By my reading of the table, with the change:

- Countries with an AIDS epidemic in 2000, 4% of people: Uganda, Ethiopia, Tanzania, Malawi, Zambia and Rwanda gain 4 to 10 years less in the run than they did, and South Africa 4 years more. Treatment reached the first from 2003 on, and South Africa's epidemic was still growing in 2000. The model's endemic diseases (#731) are not in a run yet.
- Bangladesh, 2%, gains 3 years less than it did, and Mexico and the Philippines, 3%, 2 years more. Nothing of 2000 in the pack tells them apart.
- Haiti's figure of 2010 holds the earthquake.

## The gate's limits beside the United Nations' own forecasts

For whoever judges the gate. Its limits stay as they are.

| | Error out of sample | This model, second run |
|---|---|---|
| Births per woman, two five-year periods on | 0.41, root mean square (Alkema et al. 2011, Table 3) | 0.33 |
| Life expectancy, ten years on | 1.07 years, mean absolute; men, without the countries with an AIDS epidemic (Raftery et al. 2013, Table 1) | 1.60, all countries; 1.31 without 26 in Africa with the epidemic |

Errors of that size, were they spread like a bell curve, would leave 54% of countries within 0.3 births and 74% within 1.5 years.

## Spec changes

- 6.2 and pop SPEC, Mortality: the leader. 17.1: P319.

## Tests

`health.rs`: criterion 1.

## References

- Alkema, L., A. Raftery, P. Gerland, S. Clark, F. Pelletier, T. Buettner and G. Heilig (2011). Probabilistic projections of the total fertility rate for all countries. Demography 48(3).
- Oeppen, J. and J. Vaupel (2002). Broken limits to life expectancy. Science 296.
- Raftery, A., J. Chunn, P. Gerland and H. Sevcikova (2013). Bayesian probabilistic projections of life expectancy for all countries. Demography 50(3).
