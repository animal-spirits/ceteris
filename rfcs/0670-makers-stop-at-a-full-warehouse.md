# RFC 0670. Makers stop at a full warehouse

Status: accepted
Date: 2026-12-28
Design sections: 7.3, 8.2; econ SPEC (Output target), trade SPEC (Markdowns); amends ADRs 1031, 1094 and 1159 where `section.markdowns` is on
Release: 1.0, P9 (#1932)
Research: none of its own; the sources are those of RFCs 0592 and 0621

## Summary

With `section.markdowns` on, sellers with far too much stock cut its price (RFC 0592). After borders grow a tenth dearer Slovenia, Portugal and Latvia then never come to rest, so RFC 0666 left the section off. This RFC lets the makers of such a good stop, and lets their price fall while they stand idle.

## The cause

The world of the border test is frictionless: whoever wants work has it, and an enterprise hires for the output that pays best at the posted price. Slovenia's makers of fuel, 0.07% of its jobs, see a price a little above their cost and grow a hundredfold within two years. Their orders do not grow. The price is slow to answer, since its gain is held at what the small market of 2000 could bear, so they go on for a full warehouse. Markdowns clear it in two years. By then the makers have stopped, the price rises, and they start again, every four years, with the wage of the whole country.

RFC 0592 tried a limit on output while stock is high (its D1, option D) and found that the ledger overflows, "what is produced still sells at the old price". That was a second flaw. A maker that the limit stops makes nothing, and the price rule compares orders with what is made. Orders above nothing raise the price, however much the idle makers would gladly sell at it. ADR 1094 mends that for makers who hold back a part of their output, by the ratio of what they could make to what they do. A maker who has stopped has no such ratio, and there the rule fell back on what is made: nothing.

## Decisions

### D1. When do makers stop?

Options:

- A. When the market's stock reaches the level at which sellers start to cut the price: P224, twice its target. With `section.markdowns` on, output is at most the month's orders and what is missing up to that stock. No new number. The limit starts with the first orders of a run, and a run whose prices clear every market has none. In a frictionless run, where everyone has work, people whom nobody else in their province can use go on making goods for the warehouse, spread over its makers by their size. Stock-to-sales ratios in the United States have peaked at 1.25 times their median since 1992 (RFC 0592), so an ordinary recession does not reach the limit.
- B. At the target itself. The limit would then bind in ordinary months, which is what `section.output_target` is for, at the pace that firms show (P261).
- C. `section.output_target` for goods that can be stored in frictionless runs too. RFC 0652 weighed it (its D1, option B): unemployment that no wage ends, and world output at 0.91 to 0.94 where 0.98 is right.
- D. New limits on the price gains after a shock, since those of 2000 no longer fit. The gain of a market that has grown a hundredfold is indeed too small, but a gain that moves with the market makes the stability of every run a new question.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28.
Row: ADR 1205

### D2. What does the price rule read where makers have stopped?

Options:

- A. The units they would make in the month if they could sell them. The same as ADR 1094 has it, where a ratio cannot say so.
- B. What they make, as now. The price of a maker who has stopped then rises.

Recommendation: A, for this limit and for `section.output_target` alike.

Decision: A, recommended, taken under the same rule, 2026-12-28.
Row: ADR 1206

The switch is `section.markdowns`, as before. It stays off by default here: turning it on moves stored results, which the owner approves.

## Pass criteria

Written after runs of Slovenia alone, 600 months with the limit at once, twice, three, six and twelve times the target, and before every other run.

1. CI pack, borders a tenth dearer, frictionless, with the four sections of #1907 on: every country is at rest by ADR 1131, and the benchmark tests pass unchanged.
2. The same world: no country's income is below zero in any month from month 12 on.
3. CI pack, borders ten times dearer, 1,200 months, with the sections of the border test: at rest by ADR 1131, with world output from month 100 on at most a hundredth below the run without this rule.
4. A calm run of 50 years of the played model on the CI pack, with markdowns on: world output and jobs within a tenth of a percent of the run without this rule in every year.
5. The sector matrices close, and no stored result moves.

## Results

CI pack, 2026-12-28, on the build of RFC 0666.

Slovenia alone, borders a tenth dearer, the four sections on, by the stock at which makers stop. The first column of results is without D2.

| Stop at, times the target | D1 alone | D1 and D2 |
|---|---|---|
| 1 | breaks down: a half of its industries stop for good and prices grow two hundredfold in six years | at rest from month 72 |
| 2 | not run | at rest from month 72 |
| 3 | nearly at rest, its fuel makers still growing after 22 years | not run |
| 6 | swings on from year ten | swings on, though less after year 35 |
| 12 | swings on | not run |

Against the criteria:

1. Met. All 32 countries are at rest. Welfare against the ACR formula: correlation 0.924, median ratio 1.155, as without markdowns (0.924 and 1.159). The benchmark's tests of the formula, of Japan's loss, of trade shares and of openness pass unchanged.
2. Met. From month 12 on no country's income is below zero in any of 600 months. The least is Malta's, 0.29 of the first month's in month 14. Without markdowns Slovenia's is below zero for eight years.
3. Met on the final build, after a miss. Output differs from the run without the rule by this much, in hundredths of month 1's:

   | Month | 100 | 120 | 200 | 300 | 400 | 500 | 600 | 1,200 |
   |---|---|---|---|---|---|---|---|---|
   | first build | -0.4 | -0.2 | +0.3 | -1.4 | -0.2 | -0.1 | -0.1 | 0.0 |
   | final build | -0.1 | -0.2 | -0.1 | -0.7 | -0.1 | -0.1 | 0.0 | +0.1 |

   The first build missed the one hundredth allowed at month 300. The final one differs by the third point below, which was mended for another world and not for this figure. In either run output moves by up to two hundredths between those months, so the margin is thin. So is the one at rest: over the last 50 months prices moved by 0.42% on average, just what ADR 1131 allows, where the first build had 0.04%. Three fifths of that is the rest of the world, where a market begins to move again near month 1,100. Without the rule households owe 0.1 to 0.3 of the opening money by years 9 to 16, with it 0.01 to 0.03.
4. Met. World output and jobs are the same to four digits in every year, and so is every country's price level: no stock comes near the limit.
5. The sector matrices close with markdowns on (`sfc_ci`), and the price level, household response, steady state and swings tests pass with it on. No stored result moves here.

Five things came up on the way:

- Before the first orders of a run every maker stopped. A run now opens without the limit.
- With borders ten times dearer up to a tenth of the world's workers had no work in some years, in provinces where every maker had stopped at once. They now work on for the warehouse, and at most 1.6% fewer have work in any year than without the rule.
- With `section.output_target` on too, makers with room could wait for inputs that the province makes to order, and 0.4% of people were out of work for a month in a small world where everyone should have work. The room for the warehouse now doubles, five times at most, until all have work.
- Two other limits brought nothing on the first build. Where makers also look at the orders they expect, output is 1.0 hundredths below the run without the rule at months 200 and 300 both. With the stop at four times the target it is within 0.3 hundredths over years 9 to 16, and Slovenia swings again from year 14 with borders a tenth dearer.
- A gradient run, from which calibration takes its derivatives, read idle makers' output as nothing and a markdown as fixed. Its prices in the long run came out up to 5.5% off the reference model's. It now follows both, and its derivatives are within 1% of the reference's with markdowns on and off. With them on the derivatives take longer to settle, about 1,800 months, so the test runs 2,400 there.

## Tests

`world/tests/rfc0670.rs`: a full warehouse stops its makers and not without the section, in a frictionless world and in the other; nobody is out of work in the frictionless one because every warehouse is full; the price of idle makers falls by more than the markdown; a calm year is the same to the bit. `ceteris-calibrate/tests/reference_gradient.rs` runs with markdowns on too, and `systems/tests.rs` has the tangent of the room for the idle.

## Spec changes

- 7.3 and 8.2: the limit on output and what the price rule reads.
- econ SPEC, Output target; trade SPEC, Markdowns.

## References

- Barro, R. and Grossman, H. (1971), A general disequilibrium model of income and employment. American Economic Review 61(1).
- RFC 0592, RFC 0621, RFC 0637, RFC 0652, RFC 0666.
