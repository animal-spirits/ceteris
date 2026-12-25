# RFC 0606. Prices at rest are inflation at the target

Status: accepted
Date: 2026-12-25
Design sections: 7.4, 9.2, 9.3; money SPEC (Policy rule, Exchange rates); ADRs 0243, 0882, 1038
Release: 1.0, P5a (#1818)

## Summary

The model's economy at rest has constant prices. Its central banks have targets near 2%. So a year into a run without any shock every bank sees inflation two points under its target and holds the real rate under neutral for good: in the United States of the CI pack the policy rate falls from 5.8% to 1.8% and the real rate from 3.8% to 1.8%. The 7.4 order rule overstates the opening real rate on top: it takes expected inflation of 0 off a rate that has the target in it.

ADR 0243 decided this in 2026-10: from P5a on each country's price level has a trend at its inflation target, expected inflation starts there, and prices are measured against the trend. The policy rule never got it. This RFC adds it.

## Decisions

### D1. What inflation do the model's prices stand for?

Options:

- A. The trend plus the model's own price change. `pi_t = pi* + ln(P_t / P_(t-12))`, with `pi*` the target of the bank that sets the country's rate (a peg's and a follower's anchor). Prices are in units that lose `pi*` a year, as ADR 0243 has them. An economy at rest is at its target, and so are its rates.
- B. Constant prices are zero inflation, as now. The first two years of every run are then a monetary loosening that nobody ordered.
- C. A target of zero in the policy rule. It is the same as A for the rule, but the nominal rates of 2000, which banks, budgets and the lower bound read, would need the target added back everywhere.
- D. Money that grows at `pi*`, so that prices rise. Every nominal quantity of the model would drift, and the anchor of the price level with it, to produce what A gives by its choice of units.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25; amends ADRs 0882 and 1038, whose prices before the run rose at `pi*` and are now level.
Row: ADR 1058

### D2. Which rules read the trend?

Options:

- A. Every rule that sets a nominal rate against prices. The bank's inflation, also in the neutral-rate filter and the regime hazards. The expected inflation that the order rule and the entry rule (RFC 0605) take off the cost of capital, `pi* + 12 pi^e`. And the exchange-rate rule: `e_c` is measured against two trends, so each rate enters less its own, `i_c - pi*_c`; a currency with a higher target would otherwise fall every year without an end.
- B. The policy rule alone.

Without a central bank there is no nominal rate that could answer inflation. The two rules then take none off: the real cost of capital is the credit spread and the premium. Before, prices that rose made investment cheaper, and investment made them rise.

Recommendation: A. Loan and overdraft rates move with the policy rate since the opening and need nothing.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1059

## Results

CI pack, no shock, 2026-12-25. With `section.monetary` and `section.entry_exit` alone nothing moves over three years: the United States rate stays at 5.79%, where it fell to 1.85% before.

With investment (`section.capital`, `section.investment_rule`), currencies and the exchange-rate rule on as well, ratios to the start:

| Month | US policy rate, before | after | Orders of structures, before | after | World price index, before | after |
|---|---|---|---|---|---|---|
| 12 | 1.3% | 4.9% | 1.068 | 0.989 | 1.012 | 1.011 |
| 24 | 0.0% | 0.6% | 1.114 | 1.086 | 1.016 | 1.014 |
| 36 | 0.0% | 3.1% | 1.104 | 1.024 | 1.022 | 1.017 |
| 48 | 3.4% | 6.4% | 1.063 | 0.989 | 1.031 | 1.021 |
| 60 | 6.2% | 8.8% | 1.054 | 0.984 | 1.041 | 1.026 |

What is left comes from switching investment on: prices rise 0.6% in the first quarter, and the rate follows them for some years.

The rate-shock gate on the CI pack (P5a gate item 2, 32 members, United States up one point) meets every criterion, as before. Output is deepest at month 10, 0.153% below the baseline (0.108% before this RFC; 0.1% asked), prices are 0.08% lower
over months 24 to 48 and the dollar rises 0.08% at once.

## Tests

1. `the_rule_reads_twelve_months_of_inflation`: constant prices keep the opening rate from the first month, and one month's jump of 1% raises it by `(1 + a_pi)` points for twelve months.
2. A country at rest with a target of 6% keeps its exchange rate against one with a target of 2%.
3. The neutral-rate filter's tests hold with prices level before the run.

Monetary policy is off by default, so no golden moves. The monetary snapshot section takes a new tag.

## Spec changes

- 9.2 and money SPEC: Policy rule, Exchange rates; econ SPEC: the order rule's user cost, Firm entry and exit.
