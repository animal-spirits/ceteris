# RFC 0624. Currencies answer how tight a bank is, for as long as that lasts

Status: accepted
Date: 2026-12-25
Design sections: 9.2, 9.9, 17; money SPEC (P5a exchange rates)
Release: 1.0, P5a (#1843, #1188, #213)
Research: none of its own; the sources are read below

## Summary

A surprise rise of the policy rate by a point strengthens the currency by 0.08% in the model and by 2.45% within half an hour in the data. The rule counts one month of the difference between two rates, as if it were gone the month after. This RFC has the currency move by all that the difference is expected to earn, reads the difference between how tight the two banks are and not between their rates, and tells a surprise by the bank from its usual answer to inflation, which moves currencies far less.

## Evidence

A surprise by the bank, per point:

| Source | What | Currency |
|---|---|---|
| IMF WP/26/18 (2026) | Median of all its countries, half an hour around the decision, against the dollar | 2.45% |
| Ferrari, Kearns and Schrimpf (2017), BIS WP 626, Table 3 | Dollar, euro, pound, Australian and Canadian dollar, 2004 to 2015 | 4.3%, 4.5%, 6.1%, 5.6%, 6.3% |
| BIS WP 1170 | 18 emerging economies | 0.5% on the day, building to about 5% |

A rate that is a point higher for one month earns 0.083%. The currency moves thirty times as much, so markets expect a surprise to last some thirty months.

News of inflation, which a bank answers by its rule, per point:

| Source | What | Currency |
|---|---|---|
| Clarida and Waldman (2008), as cited in SARB WP/12/03 | Average over countries, minutes around the release | 0.2% |
| SARB WP/12/03 (2012) | The rand, 1997 to 2010; the targeted index alone | 0.06%; 0.13% to 0.16% |
| Engel and Wu (2024), Table 1 | The dollar against seven currencies, the month, inflation in the United States and abroad | 0.34%, 0.15% |

A rule with Taylor's coefficient puts the rate half a point above inflation for each point of it. A currency that moves by 0.2% then counts on 4.8 months of that half point.

## Decisions

### D1. How long does a difference count?

Options:

- A. Two horizons. What the bank adds by surprise counts for P264 = 29.4 months, the 2.45% of the median country over a twelfth of a point. What its rule adds for inflation and slack counts for P265 = 4.8 months.
- B. One horizon of 29.4 months for both. Tried and dropped: a point more inflation then strengthens the currency by 1.2%, six times the record. Import prices fall, inflation turns, and a year later the bank and the currency swing back further. On the CI pack two of four members end in runaway prices within six years.
- C. The life that the model's own policy shock has, a half-life of three months (ADR 0619): 0.4% per point, a sixth of the median.
- D. One month, as now.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1100

### D2. The difference of what?

Options:

- A. The banks' stances: the policy rate less inflation over the past year less the neutral rate of the bank's rule. At rest every stance is 0, whatever the target, the neutral rate and the inflation of the country. A bank stuck at the lower bound while prices fall is tight.
- B. The policy rates less the trends of prices (ADR 1059). A country whose neutral rate is higher then has a stronger currency for good.
- C. The policy rates.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1101

### D3. What does the expectation learn from?

The rate is anchored on an expectation that follows it with a half-life of P185 months.

Options:

- A. The rate less what the stances add to it. Markets know that a stance ends, so the expectation is of the rate at equal stances.
- B. The rate itself, as now. A stance that lasts then keeps moving the currency by 5.6% of its effect every month, on top of the effect.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1102

## Results

On the CI pack, 2026-12-25.

The rate-shock score of the P5a gate (32 members, a point on the United States' rate) meets every criterion:

| | Before | This RFC |
|---|---|---|
| Effective exchange rate, month 0 | 0.08% | 2.32% |
| The same, mean of months 0 to 2 | 0.07% | 1.84% |
| Output at its lowest | -0.23%, month 11 | -0.85%, month 10 |
| Output, mean of months 6 to 24 | -0.13% | -0.31% |
| Prices, mean of months 24 to 48 | -0.11% | -0.14% |
| Prices at their lowest | -0.18%, month 12 | -0.80%, month 12 |

The currency takes the extra fall in output through trade: a dearer one sells less abroad and buys more there. Prices fall early and come back, because import prices follow the currency at once.

Twenty years of members 0 to 3 (`crisis_report`) all finish, with 1 banking crisis, 1 currency crisis and 9 housing crises (1, 1 and 8 in RFC 0620).

With one horizon of 29.4 months for everything (D1 B), member 2 overflows in its 70th month and member 3 has prices 130 times their start after five and a half years. With 14.4 months both finish.

The effect of 1% of GDP more purchases in the United States after a year keeps its order: 0.15 of the cost where everyone has work, 0.17 in the steady economy and 1.27 in the slump (0.15, 0.17 and 1.35 before).

## Known limits

- Nothing makes the currency of a country with lasting inflation fall by the inflation itself. That comes through its trade: dearer exports, a deficit and the financiers' position (ADR 0413 tried a purchasing-power anchor and dropped it).
- The horizons are one number each for every currency. In emerging economies the first response to a surprise is smaller and the later one as large.
- A cut by surprise that the lower bound stops still counts in full.
- Import prices follow the currency at once and in full. In the data they take a year and stop short, which is part of why the swings of option D1 B grow.

## Tests

1. A point of surprise moves the currency by 2.45% at once, a point that the rule adds by 0.4%.
2. A rate that only makes up for a higher neutral rate or a higher target moves nothing.
3. A bank's stance is what its rule adds to inflation and the neutral rate; a peg has its anchor's rule.
4. Once the stance is over the rate is back at its expectation.
5. Without monetary policy the rule is bit for bit the old one.

## Spec changes

- 9.2 and money SPEC, P5a exchange rates (ADRs 1100 to 1102, amending ADRs 0405, 0622, 0748 and 1059).
- 17.1: P264 and P265.

## References

- Clarida, R. and D. Waldman (2008). Is bad news about inflation good news for the exchange rate? In Asset Prices and Monetary Policy, University of Chicago Press.
- Engel, C. and S. P. Y. Wu (2024). Exchange rate models are better than you think, and why they didn't work in the old days.
- Ferrari, M., J. Kearns and A. Schrimpf (2017). Monetary policy's rising FX impact in the era of ultra-low rates. BIS Working Paper 626.
- BIS Working Paper 1170. Monetary policy transmission in emerging markets: proverbial concerns, novel evidence.
- IMF Working Paper 26/18 (2026). Still packing a punch: monetary policy transmission in a new cross-country high-frequency dataset.
- South African Reserve Bank Working Paper 12/03 (2012). The high-frequency response of the rand-dollar rate to inflation surprises.
