# RFC 0641. A seller short of goods asks what its orders cost to make

Status: proposed
Date: 2026-12-26
Design sections: 8.2, 14; trade SPEC (Price rule); amends RFC 0626 D1 (ADR 1106)
Release: 1.0, P5a (#736, #1848)
Research: none of its own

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

B is the price at which the enterprise's own hiring rule makes what is ordered, so a small excess moves the price a little and a large one brings it to A. It adds no number. An enterprise that is far short, as the makers of electricity in Malta are in RFC 0626, asks nearly what A asks.

Recommendation: B, if it passes the tests below.

Decision:
Row:

## Pass criteria

Fixed before the change was run. The CI pack and the small test world, with the sections of the rate-shock score.

1. The 32 members of `register_priors` run for twenty years and none stops. Without the section member 22 stops in month 232.
2. The rate-shock score meets every criterion at both gates, as it does now (RFC 0638).
3. Members 0 to 3 run for a hundred years with everything of the gate on.
4. After the payment above, the world price level is at no time in ten years more than 1.9% higher, twice the rise of money. It is 4.5% today.
5. A world at rest does not move.
