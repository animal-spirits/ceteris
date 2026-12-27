# RFC 0646. Dear capital goods hold orders back

Status: accepted
Date: 2026-12-27
Design sections: 7.4, 17.1
Release: 1.0, P5a (#1887, #1848)
Research: none; two published studies measure what the rule leaves out

## Summary

The order rule of 7.4 answers the cost of capital and expected output, and never the price of the machines and buildings themselves. When they get dearer than what a country makes, its enterprises order as many as before. The study behind P211 multiplies the user cost by that relative price (Chirinko, Fazzari and Meyer 1999). RFC 0644 tried this at P211 = 0.25 and a year late, which changed little.

Two studies split the user cost into its parts, and capital answers the relative price far more than interest rates.

- Bond and Xing (2015), 11 manufacturing industries in 13 countries, 1982 to 2007: capital falls by 1.49% in the end for each 1% (standard error 0.22), for equipment by 1.47% and for structures by 1.54%. Taxes move it by 0.75% (0.36).
- Schaller (2007), equipment in Canada: 0.9% for the relative price, 0.9% for taxes and about zero for the real interest rate.

## Decisions

### D1. How do orders answer the relative price of capital goods?

Options:

- A. With an elasticity and a pace of its own, for each asset class, from Bond and Xing's Table 4.3. For a relative price dearer by `x` in logs, capital moves by `-P277 x` within the year of the change, and goes `P278` of the rest of the way to `-P276 x` in each later year. P211, P270 and P271 stay as the answer to the cost of capital.

| | P276, in the end | P277, within the year | P278, a year | P279, wear a year |
|---|---|---|---|---|
| Structures | 1.536 (0.354) | 0.010 (0.006) | 0.017 (0.003) | 3.61% |
| Equipment | 1.474 (0.189) | 0.178 (0.021) | 0.066 (0.010) | 12.25% |

- B. Inside the user cost, at P211 and a year late, as in Chirinko, Fazzari and Meyer. Their price indices are of industries, and their estimate rests mostly on what differs between firms. Both studies above reject one elasticity for all parts of the user cost, for total capital at 6% and for structures below 0.1% in the first.
- C. Schaller's 0.9. One country and one class, and it has no pace that the abstract gives. It is the low end of the range of P276.
- D. Leave it. Then no price of machines, however high, lowers what a country orders.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27.
Row: ADR 1143

### D2. How does a change of capital become orders?

An enterprise orders what wears out and what it adds. The capital that wears out falls with capital itself, `exp(m)` for the log change `m` made so far. What it adds or lets go is the change of `m` over the yearly wear of capital in the study (P279), so that a 1% rise in the price of equipment takes 1.45% off a year's orders of it at first. The alternatives are P255, which is the investment rate of listed American firms and three times the wear of structures, and the model's own 2% for structures and 15% for equipment (P10). The study's changes of capital go with the study's own wear.

Decision: as described, under the same rule, 2026-12-27.
Row: ADR 1144

### D3. Which relative price?

The study divides the price index of capital formation of the class by that of value added. The rule divides the price of the class's capital in the switch-on orders, at the buyers' prices, by the price of what the country's enterprises make, weighted by their value added at the start. The price of value added itself can pass through zero in a month when inputs are dear, and its log then has no value. Both are ratios to the first quarter's, so a country at rest keeps its orders bit for bit.

Decision: as described, under the same rule, 2026-12-27.
Row: ADR 1145

## Pass criteria

Fixed before any run. On the CI pack, with the sections of the rate-shock gate.

1. The rate-shock score with 32 members meets every criterion, without banks and with them.
2. The same 32 members last twenty years with banks, and the largest standard deviation of yearly inflation in the United States is no more than 0.2 points.
3. Half the price off one country's exports, for each of the 32 countries in turn: no price level goes above that of today's rule by more than a tenth.

## Results

On the CI pack, 2026-12-27. "Before" is main at 9d66d7d0.

1. Met. Means of the 32 members against no rate rise, output over months 6 to 24, prices over months 24 to 48 and credit over months 12 to 36:

| | Output | Prices | Dollar on impact | Credit |
|---|---|---|---|---|
| Without banks, before | -0.10% | -0.13% | +1.96% | |
| Without banks | -0.09% | -0.13% | +1.96% | |
| With banks, before | -0.11% | -0.14% | +1.96% | -0.33% |
| With banks | -0.11% | -0.14% | +1.96% | -0.34% |

2. Met. All 32 last twenty years with banks. The standard deviation of yearly inflation of the United States is at most 0.15 points (0.16 before) and 0.08 in the middle run. Japan moves most, by 0.59 points in one run (0.67 before).
3. Met, for member 3 over five years. With banks the highest level is above that of today's rule in most cases by 1 to 3%, and by 5% at most, in Malta. Without banks it is 5% at most too. In the worst case, half the price off Poland's exports, Slovakia's prices peak at 5.3 times their start with banks and 4.8 without, where they peaked at 7.1 and 7.2.

## Known limits

- The study is of manufacturing. Homes and roads take the numbers of structures.
- P276 to P279 are the same in every country.

## Tests

1. A relative price dearer by 1% moves the capital that orders add up to by P277 at once and by P278 a year after it for 40 years, for each class, and orders by that change over P279. The other country keeps its orders, and a rise of both prices alike changes nothing.
2. The tests of the rule at rest, and the snapshot of a rule in mid-quarter.
3. `a_buffer_raises_capital_and_the_cost_of_loans` (RFC 0610) let five years build 0.80 to 0.95 points of a buffer of one point, and it is 0.955 now, since the loans in the ratio's denominator fall a little further. The upper bound becomes the buffer itself.

## Spec changes

- 7.4, 17.1 (P276 to P279). `section.investment_rule` is off by default, so no golden moves. The rule's part of a snapshot gets a new tag.

## References

- Bond, S. and Xing, J. (2015). Corporate taxation and capital accumulation: evidence from sectoral panel data for 14 OECD countries. Journal of Public Economics 130, read in the working paper of the University of Oxford.
- Chirinko, R., Fazzari, S. and Meyer, A. (1999). How responsive is business capital formation to its user cost? Journal of Public Economics 74.
- Schaller, H. (2007). Long-run effect of taxes, prices, and the interest rate on the capital stock. Working paper.
