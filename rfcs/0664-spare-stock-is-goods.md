# RFC 0664. Spare stock is goods

Status: accepted
Date: 2026-12-28
Design sections: 8.2; trade SPEC (Price rule); amends ADR 1106
Release: 1.0, P5a (#1907)
Research: none of its own; the sources are those of RFC 0626

## Summary

With `section.full_cost` on, a seller with more orders than it made this month asks at least its full cost (ADR 1106). With `section.markdowns` on as well, a seller with too much stock cuts its price. A seller with a mine full of unsold ore and orders a tenth above this month's output is under both: its price cannot fall below cost, so its stock never sells. On the frictionless fixture, which must settle on the reference within 1%, prices then stay up to 6% off for ever. In the worst market the stock is worth 73 months of output. With either section alone they settle within 0.01%.

## Decision

What does "short of goods" count?

- A. What was made this month and the stock above the seller's target. ADR 1106 rests on a seller that can sell all it has, and one with spare stock cannot. The stock that it wants to hold stays out, as in the price rule.
- B. All stock. A seller would then count as short only once its shelves are bare, and by then it has turned buyers away.
- C. No stock, as it is, and full cost off where markdowns act (stock above twice the target). Between once and twice the target the two would still pull apart.

Recommendation: A. The comparison gets the margin of ADR 0266, one part in 10^9: at rest orders and goods are equal but for rounding, and which of the two is larger then decided whether a price jumped to cost.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28.
Row: ADR 1193

## Pass criteria

Fixed before the first run.

1. With the three sections of #1907 on, the frictionless fixture settles on the reference within 1%, and slow and instant sourcing share a long run (`v1_fixture_frictionless_matches_reference`, `s12_nesting`).
2. The rate-shock score with banks, 32 members on the CI pack, meets every criterion that it meets without this change.
3. In 32 calm runs of 20 years no country's inflation swings more than its record.
4. No stored result moves.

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

`rfc0626.rs`: a seller whose stock is five times its target follows its orders, one at its target asks its cost.
