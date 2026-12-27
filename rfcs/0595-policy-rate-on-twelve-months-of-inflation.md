# RFC 0595. The policy rate reads twelve months of inflation

Status: accepted
Date: 2026-12-24
Design sections: 9.2; `specs/money/SPEC.md` (Policy rule)
Release: 1.0, P5a (#1188)
Research: [Monetary initial conditions of 2000](../docs/research/monetary-initial-conditions-2000-2026-12-13.md)

## Summary

System 230 sets each floating bank's rate from the last month's price change times twelve. With the exchange-rate rule on, that swings: a month's price jump lifts the rate by about eighteen times the jump, the currency
rises, import prices fall, the next month's inflation is negative, and the rate falls to its bound. In member 1 of the gate ensemble Lithuania's rate alternates between 0% and 253% a year, its currency by 22% a month and its price level
by 12%. On the full pack members 1 and 27 stop on an overflow at months 55 and 58 (run of 2026-12-24 at 7786c22c). This RFC has the rule read inflation over the last twelve months.

## Decisions

### D1. Which inflation does the rule read?

Options:

- A. The log change of the price level over the last twelve months. Taylor (1993) defines the rule's inflation as "the rate of inflation over the previous four quarters", and his 1.5 and 0.5 are what a bank without its own estimate
  takes (ADR 0679). A month's jump of 1% then moves the rate by 1.5 points for a year, in place of 18 points for a month.
- B. One month's change, annualized, as now. No estimate behind P35 reads monthly inflation at an annual rate.
- C. One quarter's change, annualized. Several estimates of P35 are on quarterly data, and all of those smooth the rate; the model's rule takes their long-run response and does not smooth, so it would still answer
  a quarter's jump of 1% with 6 points at once.
- D. A smoothed rate, `i_t = rho i_(t-1) + (1 - rho) i*_t`, on one month's inflation. It needs a coefficient per bank, and ADR 0679 chose long-run responses without one.

Recommendation: A. No parameter is added, and none changes.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1037

### D2. What was inflation in the year before a run?

Options:

- A. The bank's target, `P_(-k) = P_0 exp(-pi* k / 12)`, as the neutral-rate filter already assumes for 1999 (ADR 0882). At rest the first rate is then the one the bank opens with.
- B. Each country's 1999 inflation from the pack. The model's price level starts at rest at its calibration, so an inflation it does not produce would move rates for a year.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1038

## Results

CI pack, the gate's five sections, no shock, months 46 to 61 (`members_that_stop_with_parts_switched`, commit of this PR, 2026-12-24):

| Member 1 | One month, annualized | Twelve months |
| --- | --- | --- |
| Largest monthly move of a currency | 23% | 1% |
| Largest monthly move of a country's price level | 16% | 2% |
| World price index at month 60, over its start | 1.56 | 1.32 |

With the investment rule off the first two were 25% and 15% and are 2% and 5%, so the swing is the policy rule's and not the investment rule's. Member 27 moves its currencies by at most 1%. The full pack's members 1 and 27, and
the gate's score, are owner-side runs that follow.

## Tests

- `the_rule_reads_twelve_months_of_inflation`: prices rising at the target keep the opening rate from the first month; one month's jump of 1% raises the rate by `(1 + a_pi)` points, for twelve months.
- `union_entry_at_a_cross_rate_converts_the_entrant`: a country that changes its currency area keeps the inflation its bank reads, now over the whole year.
- `members_that_stop_with_parts_switched` (`ceteris-calibrate`, owner-side): members 1 and 27 on the full pack.

The regime hazards read the same twelve months in place of the change since the last January. The neutral-rate filter keeps its quarterly observations (ADR 0876). The monetary snapshot
section takes a new tag. Monetary policy is off by default, so no golden moves.

## Spec changes

- `specs/money/SPEC.md`: Policy rule.

## References

- Taylor, J. B. (1993). Discretion versus policy rules in practice. Carnegie-Rochester Conference Series on Public Policy 39, 195 to 214. The definition of p read 2026-12-24 as quoted in Kahn, G. A. (2010), The Taylor rule and the practice of central banking, Federal Reserve Bank of Kansas City RWP 10-05, p. 2.
