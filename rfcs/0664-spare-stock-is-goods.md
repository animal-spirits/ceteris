# RFC 0664. Spare stock is goods

Status: accepted
Date: 2026-12-28
Design sections: 8.2; trade SPEC (Price rule); amends ADR 1106
Release: 1.0, P5a (#1907)
Research: none of its own; the sources are those of RFC 0626

## Summary

With `section.full_cost` on, a seller with more orders than it made this month asks at least its full cost (ADR 1106). With `section.markdowns` on as well, a seller with too much stock cuts its price. A seller with a mine full of unsold ore and orders a tenth above this month's output is under both: its price cannot fall below cost, so its stock never sells. On the frictionless fixture, which must settle on the reference within 1%, prices then stay up to 6% off for ever. In the worst market the stock is worth 73 months of output. With either section alone they settle within 0.01%.

## Decisions

**D1. What does "short of goods" count?**

- A. What was made this month and the stock above the seller's target. ADR 1106 rests on a seller that can sell all it has, and one with spare stock cannot. The stock that it wants to hold stays out, as in the price rule.
- B. All stock. A seller would then count as short only once its shelves are bare, and by then it has turned buyers away.
- C. No stock, as it is, and full cost off where markdowns act (stock above twice the target). Between once and twice the target the two would still pull apart.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28.

**D2. How far does the price of a market that is short move?** ADR 1106 takes it to cost at the first order too many. At rest orders and goods are equal but for rounding, so which of the two is larger decides whether a price jumps, and where cost is above the settled price (a country away from its opening employment) the price jumps up, loses orders, falls and jumps again. With the three sections on, prices at rest still moved by 8e-5 a month (`a_tariff_passes_through_to_the_border_price_by_at_most_its_size` asks 1e-6), and a run against the moving reference drifted by 0.3% of trade in a year (`no_burn_in_against_the_moving_reference`).

- A. All the way, with a margin on the comparison. The margin stops the rounding, not the jump.
- B. By the share of the orders that it cannot fill. A market is many sellers. Those that have run out ask their cost and the rest follow their orders, and the market's price is their mean. A small shortage moves the price a little, one with no goods at all takes it to cost, and there is no new number to fit.
- C. By a share that grows faster than the shortage. It needs a number that nothing here measures.

Recommendation: B.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28.

Row: ADR 1193

## Pass criteria

Fixed before the first run.

1. With the three sections of #1907 on, the frictionless fixture settles on the reference within 1%, and slow and instant sourcing share a long run (`v1_fixture_frictionless_matches_reference`, `s12_nesting`).
2. The rate-shock score with banks, 32 members on the CI pack, meets every criterion that it meets without this change.
3. In 32 calm runs of 20 years no country's inflation swings more than its record.
4. No stored result moves.
5. With the three sections on, a world at rest stays at rest (the two tests of D2 pass).

## Results

On the CI pack, the pack of 32 countries, where a run is not on the fixture.

1. Met. With `section.markdowns`, `section.local_refill` and `section.full_cost` on, `v1_fixture_frictionless_matches_reference` and both tests of `s12_nesting` pass. Before, prices were up to 6% off in the first.
2. Met. Every criterion of the P5b gate passes: output is 0.25% lower at its trough in month 22, prices 0.19% lower after two to four years, credit 0.21% lower, and household purchases are lower in 32 of 32 members.
3. Met. The largest swing of inflation in the 32 members is 0.23 points, Japan's, against 1.01 in its record. The United States' is 0.14 against 1.20.
4. Met.

Over a century with `section.population` on (members 1 and 3) Japan's workforce falls to 40% of what it was, and its inflation swings more from decade to decade: its yearly inflation ranges over 1.3 points in the second decade of member 3 and over 15 in the seventh. Its sellers' targets fall with their sales, so they always hold spare stock, and they still asked full cost. With this RFC the range is 1.0 in the second and 3.6 in the seventh. The rest has another cause (RFC 0665).

What still fails with the three sections on, for the day they become the default (#1907):

- Two tests of the money-anchored price rule, which is no longer planned as the default (ADR 1133). In the x10 border ensemble (`e3_x10_ensemble_record`) prices stay within 10% and output above 90% of the start for 700 months in 15 of 32 members, and the band asks 27. Without this RFC it is 0 of 32. After a nominal shock a currency is 2.4% off after 60 months, where the test asks 2%, and 1.1% after 72.
- Tests that hold numbers of the old default.

## Spec changes

- 8.2, trade SPEC (Price rule).

## Tests

`rfc0626.rs`: a market's price moves toward its cost by the share of its orders that it cannot fill; a seller whose stock is five times its target follows its orders.
