# RFC 0619. Investment that brings capital to what firms want in years, not decades

Status: accepted
Date: 2026-12-25
Design sections: 7.4, 17.1 (P211, P253 to P255)
Release: 1.0, P5b (#1837)
Research: [The investment logit](../docs/research/investment-logit-2026-12-13.md)

## Summary

RFC 0477 took the user-cost elasticity of 0.25 of Chirinko, Fazzari and Meyer (1999) and put it on the orders of each quarter. In their study it is the elasticity of the capital that firms want: they regress a year's investment over capital on the changes of the user cost in the years before, and the coefficients add up to it. A rise of 1% takes 0.25% off capital, which is 1.4% off a year's
investment where that is 17.3% of capital, and most of it goes in two years. In the model it took 0.25% off investment, and capital followed over the decades that buildings last. So a dearer policy rate, a bank short of capital or a bad year for risk moved investment, and output with it, too little: after a rise of bank capital the models of central banks lose several times as much output as this one (RFC 0615). This RFC adds the missing part.

## Decisions

### D1. How do orders follow the capital that firms want?

Options:

- A. As the study has it: on top of the orders of ADR 0689, which keep capital at its level in the end, a country's enterprises order the change of the capital they want, `P211` times the log fall of the user cost and P254 = 0.20 times the log rise of expected output. They go P253 = 58% of the way in a year. A change of 1% of capital is `1 / P255` = 5.8% of a year's orders, P255 = 0.173 the investment rate of the
  study's firms. All three are its own numbers: the user cost's lags of one and two years, 0.145 and 0.104 (Table 7, orthogonal deviations, the estimate behind "about -0.25"), sales growth's sum of 0.202 in the same regression, and the mean of Table 1.
- B. The same with the model's own ratio of capital to orders, some 28 years of orders, since structures wear out at 2% a year (P10). A point on the user cost would then stop building for a year or two. Listed firms hold far less capital per unit of investment than a country with its homes and roads.
- C. Raise the elasticity of the orders until the rate-shock gate has the depth of the literature. It would fit a parameter to a pass mark, which the laws forbid.
- D. Leave it. The rule then contradicts the study it cites.

Recommendation: A. Its first-year fall, 4% of investment for a point where the user cost is 0.2, is also near the 50 to 75 basis points of the investment rate in Gilchrist and Zakrajsek (2007). Steady states do not move: once the change is made, orders are those of ADR 0689.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1088

### D2. Which rate do they read?

The rule reads the policy rate of the quarter. Capital lasts years, and firms fund it with loans of years, whose rates follow the policy rate only in part.

Options:

- A. For this new part, the real cost of capital closes P231 = 0.2 of its gap to the current one each quarter, as for firms that enter (ADR 1056: five and ten-year yields move by 0.28 and 0.13 of a policy surprise, Gurkaynak, Sack and Swanson 2005). What lenders ask for risk or for want of capital is already a premium on long loans, so it counts at once.
- B. The policy rate itself. A rise that fades in months would then cut investment as if it lasted.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-25.
Row: ADR 1089

## Results

All on the CI pack, before and after this RFC on the same build otherwise.

From month 24 of a calm run (`EconParams::default`, the household rule, the sections of the rate-shock gate, banks, entry and exit, housing and governments, United States bank terms everywhere), a point more capital asked of every bank:

| Quarters after | Loans | Investment orders | Output | Orders before | Output before |
|---|---|---|---|---|---|
| 1 | -0.17% | -0.62% | 0.00% | -0.25% | 0.00% |
| 2 | -0.32% | -0.54% | -0.01% | -0.25% | 0.00% |
| 4 | -0.60% | -0.30% | -0.03% | -0.19% | -0.02% |
| 6 | -0.85% | -0.08% | -0.04% | -0.11% | -0.03% |
| 8 | -1.06% | -0.04% | -0.03% | -0.11% | -0.03% |
| 12 | -1.39% | -0.25% | -0.01% | -0.23% | 0.00% |
| 18 | -1.69% | -0.47% | -0.01% | -0.31% | 0.00% |

Investment answers more than twice as much at first. Output answers a sixth more at its lowest. The gap to the 0.16% of central banks' models (RFC 0615) stays open, so its cause lies elsewhere, not in this rule.

A surprise rise of 1 point in every country's policy rate takes 0.39% off orders in its first quarter (0.20% before) and 0.02% off world output (0.01%).

Twenty years of members 0 to 3 (`crisis_report`) all finish, and the falls of credit and house prices come nearer to those of 21 rich countries:

| | Before | After | Data |
|---|---|---|---|
| Credit, median fall | 0.4%, 1.2%, 0.4%, 5.7% | 2.1%, 2.6%, 0.9%, 7.7% | 4.0% |
| Credit, part of the time falling | 0.30, 0.34, 0.29, 0.44 | 0.35, 0.35, 0.29, 0.44 | 0.30 |
| House prices, median fall | 1.7%, 1.9%, 3.7%, 2.5% | 2.9%, 3.2%, 3.5%, 3.7% | 6.0% |
| House prices, part of the time falling | 0.29, 0.27, 0.26, 0.31 | 0.28, 0.26, 0.30, 0.32 | 0.41 |

Banking, currency and housing crises start as seldom as before: 1, 1 and 6 in the four runs, against 1, 1 and 5.

A rise of government spending by 1% of GDP adds 0.18% to output when labour is short, 0.55% in a steady economy and 1.49% in a slump with rates at zero (0.2%, 0.4% to 0.5% and 1.6% before).

The rate-shock score (P5a, 32 members, a surprise rise of 1 point in the United States) still meets every criterion, with more room: output is 0.23% lower at the trough, in month 11 (0.15% and month 10 before), and prices are 0.12% lower after four years (0.11%).

## Tests

1. A lasting premium of a point makes 58% of its change of capital in a year, a rise of the policy rate less than half as much, and both all of it in the end, with the orders of ADR 0689.
2. A lasting drop of output by a tenth takes more than a tenth off orders in its first year and a tenth in the end.
3. With the rate and output held, every order keeps the bits of O0.
4. The rule's state survives a snapshot, and one without it is refused.
5. The rate-shock score, the spending multiplier and the crisis report.

## Spec changes

- 7.4, 17.1 (P211, P253 to P255).

## References

- Chirinko, R. S., S. M. Fazzari and A. P. Meyer (1999). How responsive is business capital formation to its user cost? Journal of Public Economics 74. Read as Levy Economics Institute working paper 175, Tables 1 and 7.
- Gilchrist, S. and E. Zakrajsek (2007). Investment and the cost of capital. NBER working paper 13174. The abstract.
- Gurkaynak, R., B. Sack and E. Swanson (2005). Do actions speak louder than words? International Journal of Central Banking 1(1).
