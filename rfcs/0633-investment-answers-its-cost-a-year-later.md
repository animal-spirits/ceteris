# RFC 0633. Investment answers its cost a year later

Status: accepted
Date: 2026-12-26
Design sections: 7.4, 17.1 (P253, P270, P271)
Release: 1.0, P5b (#217)
Research: [The investment logit](../docs/research/investment-logit-2026-12-13.md)

## Summary

RFC 0619 took two lags of the user cost from Chirinko, Fazzari and Meyer (1999), 0.145 and 0.104, and had orders start on the first in the quarter the cost changes. In the study they are the lags of one and two years. For the year of the change it estimates 0.02 with a standard error of 0.06, and leaves that term out. So in the model a rise of the policy rate cuts investment within a quarter, output follows at once, and the central bank reverses. This RFC gives the lags the dates they have in the study.

## Decisions

### D1. When does the user cost reach orders?

| Year after the change | Table 6, instruments | Table 7, no term for the year itself |
|---|---|---|
| The same | +0.021 (0.062) | left out |
| One | -0.129 | -0.145 |
| Two | -0.120 | -0.104 |

Options:

- A. Orders read the user cost of P270 = 4 quarters before, and then go P271 = 88% of the way in a year. A change spread over a year then has 58% of its effect in the next and the rest after, as 0.145 of 0.249. It holds for the orders that keep capital at its level (ADR 0689) and for those that change it (ADR 1088), which are the same demand for capital.
- B. Status quo: 58% in the first year. It is off by a year from the numbers it cites.
- C. Only the orders of ADR 1088 wait. The study reads all investment.

Orders go on answering output at once, at P253 = 58% a year, since the study's term for sales growth in the same year is there and large.

Old value: no wait and 58% a year. New value: a year's wait and 88% a year. Reason: the source's own dates.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26; amends ADRs 0689 and 1088.
Row: ADR 1121

## Results

RFC 0635, Results, with the changes that land around it.

## Known limits

- The wait is the same for homes, offices and machines, and for a change that lasts and one that does not.
- The study's firms are listed ones in the United States.

## Tests

1. A dearer cost of capital leaves a country's orders as they are for a year and lowers them in the quarter after, structures more than equipment.
2. A premium for good has none of its effect after a year and P271 of it after two; all of it in the end, orders at -P211 of the user cost.
3. Banks short of capital lower investment in the second year.

## Spec changes

- 7.4; 17.1, P253, P270 and P271. `section.investment_rule` is off by default, so no golden moves.

## References

- Chirinko, R. S., S. M. Fazzari and A. P. Meyer (1999). How responsive is business capital formation to its user cost? An exploration with micro data. Journal of Public Economics 74(1). Read in the working paper of 1998.
