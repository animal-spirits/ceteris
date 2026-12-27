# RFC 0641. A seller short of goods asks what its orders cost to make

Status: accepted
Date: 2026-12-26
Design sections: 8.2, 14; trade SPEC (Price rule); amends RFC 0626 D1 (ADR 1106)
Release: 1.0, P5a (#1881)
Research: none of its own; the source is read below

## Summary

With `section.full_cost` on, a market with more orders than goods asks at least the full cost of a unit at the enterprise's normal employment (ADR 1106). An enterprise that employs fewer people than normal has a lower cost for the next unit, and its price has come down to it. A small excess of orders then lifts its price at once to the cost of a full plant. This RFC has it ask what the orders cost to make.

The tests below were fixed before the change was run.

## What goes wrong

In the small test world every household receives 10% of a month's income once, in new money that stays (#736). That is 0.95% more money.

| World price level | After 3 months |
|---|---|
| The price rule alone | +0.2% |
| With `section.full_cost` | +4.5% |
| With `section.full_cost` and `section.output_target` | +1.5% |
| Clearing prices (RFC 0465) | +0.7% |

- Before the payment services sell for about 9% less than their cost at normal employment, since their makers employ fewer people than normal and orders are 3% below output.
- In the month of the payment orders for services exceed output by 0.7%. Their price rises by 9.2% in that month.
- At that price the makers of services hire: their output rises by 8.7% within four months while orders fall by 3.4%. They take people from other trades, wages rise by 2.8% in five months, and the other goods run short and ask their own full cost in turn.
- The price level comes back over five years.

## Decisions

### D1. What does a market with more orders than goods ask?

Options:

- A. As now, the cost of a unit at normal employment.
- B. The cost of the last unit that its orders take: the inputs at the buyers' prices, and the wage over what one more worker adds at the employment at which the enterprise makes its orders, `w / MPL(L)`, `L = min(L(D), L0)`, with production's own function. Each enterprise of a market takes its part of the orders by its part of the market's output. At normal employment and above this is the cost of A. The greater of this and the rule's price counts, within the clip, as before.
- C. As A, a tenth of the gap a month. RFC 0626 ran it: the prices of one member still run away.

In 21 industries of the United States from 1972 to 2011 a seller's price answers orders little where capacity is idle and more the fuller the plant: the inverse elasticity of supply is 0.26 (standard error 0.09) at average utilization, 0.41 at two standard deviations above it, and not different from zero at low utilization (Boehm and Pandalai-Nayar 2020). A gives the steepest answer to an idle plant and none to a full one. B rises with orders as they find it.

B is the price at which the enterprise's own hiring rule makes what is ordered, so a small excess moves the price a little and a large one brings it to A. It adds no number. An enterprise that is far short, as the makers of electricity in Malta are in RFC 0626, asks nearly what A asks.

Recommendation: B, if it passes the tests below.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26.
Row: ADR 1130

## Pass criteria

Fixed before the change was run. The CI pack and the small test world, with the sections of the rate-shock score.

1. The 32 members of `register_priors` run for twenty years and none stops. Without the section member 22 stops in month 232.
2. The rate-shock score meets every criterion at both gates, as it does now (RFC 0638).
3. Members 0 to 3 run for a hundred years with everything of the gate on.
4. After the payment above, the world price level is at no time in ten years more than 1.9% higher, twice the rise of money. It is 4.5% today.
5. A world at rest does not move.

## Results

Small test world and CI pack, 26 December 2026.

1. **Met.** All 32 members run for twenty years. Yearly inflation of the United States has a standard deviation of 0.04 to 0.15 points over them, 0.09 in the middle one, against 1.20 in the record (`swings_report`).
2. **Met.** 32 members, the P5a gate (`policy_shock_ci`): output is lowest in month 22 at -0.20% and lower by 0.10% on average over months 6 to 24, prices are 0.13% lower over months 24 to 48, and the currency is 2.0% dearer at once. The score with banks is on #1883, which merges only once it is met too.
3. **Met.** Members 0 to 3 run for a hundred years with everything of the gate on, banks too. The standard deviation of yearly inflation of the United States is at most 0.04 points in every decade, and at most 2.3 in any country (Bulgaria). Under A it was 0.03 to 0.12 and 2.4 (RFC 0635).
4. **Met.** The world price level is at most 1.1% higher in ten years, against 0.95% more money, and 0.9% higher in the end. It was 4.5% after three months.
5. **Met.** In a settled world no price moves by 1e-9 in five years.

At payments of 0.5 to 10% of a month's income the extra income is now the same share of the payment to 0.01. Under A it changed with the size, by up to a half (RFC 0640, Correction).

## Spec changes

- 8.2: what a market with more orders than goods asks.
- Trade SPEC, Price rule: the full cost block.

## Tests

1. `the_cost_is_the_price_at_which_the_orders_are_made`: at the price asked the enterprise hires what makes its orders; the price rises with them and stops at the full cost.
2. `a_payment_to_all_moves_prices_no_more_than_twice_the_money`: criterion 4.
3. `the_opening_price_is_the_full_cost` and the other tests of RFC 0626 hold unchanged: criterion 5.

## References

- Boehm, C. and N. Pandalai-Nayar (2020). Convex supply curves. ECB Working Paper 2460. Table 3 and the text below it.
