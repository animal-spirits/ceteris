# RFC 0598. How fast investment sees that output changed

Status: accepted
Date: 2026-12-24
Design sections: 7.4, 17.1 (P226)
Release: 1.0, P5a (#1188)
Research: [The 7.4 investment rule](../docs/research/investment-logit-2026-12-13.md)

## Summary

The 7.4 order rule moves a country's investment one for one with its expected output (ADR 0689). It expects output with P45, the gain of inflation expectations, 0.006 a month (ADR 0692). RFC 0477 borrowed that
gain because no value for output had been read. At 1.8% a quarter half of a change is seen after nine and a half years, so the accelerator does almost nothing: in a run where a country's output halves, its orders stay
where they were (border costs times 10, #985). This RFC takes a gain measured on forecasts of output and its neighbours.

## Decisions

### D1. At what gain are output and returns expected?

Options:

- A. P226 = 0.6 a quarter for every country, fixed before any rate-shock run with it (#1188, 2026-12-24). Coibion and Gorodnichenko (2010) regress forecast errors on forecast revisions. On 13 variables of the US Survey of
  Professional Forecasters since 1981 they find "a weight of 60% being assigned to new information" each quarter. Their estimate for inflation alone gives 0.45, the low end of the range; 1 is the high end.
- B. P45, as now. It is the learning gain of a trend in inflation, and it follows a currency area's inflation regime, which says nothing about output.
- C. Last quarter's value, a gain of 1. The rule would then answer one quarter's noise in full.

Recommendation: A. Forecasters are better informed than most firms, so 0.6 is more likely too fast than too slow; no estimate for firms' own output was found.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24. Amends ADR 0692; the expected inflation in the user cost stays the area's.
Row: ADR 1044

## Results

P5a gate item 2 on the CI pack, 32 members, commit of this PR, 2026-12-24. The gain was written on #1188 before the run, and it does not help the one criterion that misses:

| | P45 | P226 |
| --- | --- | --- |
| Output depth after the US rate shock, 0.1% asked | 0.093% | 0.090% |
| Month of the trough | 9 | 10 |
| Prices below the baseline, mean | 0.064% | 0.053% |
| The other criteria | met | met |

- Investment answers the shock's fall in output, but a fall of 0.09% moves orders by as little, and most of an order reaches output through building times of 6 to 24 months.
- With border costs times 10 (the case of #985) the orders fall to 0.44 of their start by month 36 at a gain of 0.46 and to 0.46 at a gain of 1, where they stay at 1.02 with P45. Those runs still overflow, at months 61 and 79 in
  place of 71.

Off by default, so no golden moves.

## Tests

- `orders_follow_output_within_a_year`: output falls by a tenth for good; after four quarters the orders have made at least 97% of the fall.
- `output_scales_the_total_and_the_floor_holds` reads the gain from the rule and holds as before.

## Spec changes

7.4, 17.1 (P226).

## References

- Coibion, O. and Gorodnichenko, Y. (2010). Information rigidity and the expectations formation process: a simple framework and new facts. NBER Working Paper 16537; American Economic Review 105(8), 2015.
