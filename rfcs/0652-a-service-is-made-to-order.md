# RFC 0652. A service is made to order in frictionless runs too

Status: accepted
Date: 2026-12-27
Design sections: 7.3, 8.2; econ SPEC (Output target, Labour); amends ADRs 1093, 1094 and 1153 for frictionless runs
Release: 1.0, P5a (#985)
Research: none of its own; the sources are those of RFC 0621 and RFC 0649

## Summary

With `section.output_target` on an enterprise hires for no more than it expects to sell (RFC 0621). A frictionless run did not read that target: its wage clears the labour market, so everyone stays at work, in services that nobody buys if need be. RFC 0649 took the bill for those services from the country's owners and left it with the enterprise. The enterprise pays its workers all the same. Its loss is written off only against what the country's people hold, and where they hold nothing it runs on an overdraft without end. That is new money every month, and prices follow it.

On the full pack, with borders ten times dearer, households hold 47.2 units of money at month 400 and 62.2 at month 1,200, where they started with about 25 and their debt has gone (`border_report`). Prices move by 1.08% a year at the end, where ADR 1131 allows 0.1%.

This RFC lets the target bind in frictionless runs for local goods. The wage still clears the labour market: whoever the services do not need works on goods that can be stored and shipped.

## The cause

The CI pack shows it with borders 30 times dearer, frictionless, with the three sections of the border test on, main 54ad3dec:

- By month 600 the world price index is 23 times its start.
- Enterprises owe 2.3 times the money of the start, where the loss caps of all of them (ADR 0112) add up to 0.53. Almost all of it is owed by electricity, construction and services in the Netherlands, Italy, Romania, Sweden, Portugal and Croatia, whose households hold nothing.
- Held money less all debts stays constant, so the rise in what households hold is what enterprises owe.

| At ×30 | Index | Enterprises owe |
|---|---|---|
| With `section.banks`, month 400 | 22.3 | 13.4 |
| With `section.entry_exit`, month 600 | 4.3 | 2.8 |

Banks roll the loans over, since they cannot write off more than their capital. Entry and exit close some of the losers, and the rest still owe more than the money of the start.

## Decisions

### D1. For what output does an enterprise of a local good hire where the wage clears?

Options:

- A. The lesser of what pays best at the price and wage, and what it expects to sell, as in every other run. A service cannot be stored, so output without an order is lost. The wage then clears on what enterprises want within those limits.
- B. The same for every good. Where all enterprises of a province are at their limit no wage clears, and the last wage is kept (ADR 0266), so the frictionless run has unemployment that no wage ends.
- C. What pays best, as now, with a limit on the overdraft: an enterprise beyond its cap pays wages out of its sales alone. A loss-making enterprise at its limit then has no way back, as the input credit of ADR 0571 had none.
- D. `section.entry_exit` or `section.banks` on in the border test. Neither ends the new money, see the table.

Recommendation: A. The Barro-Grossman (1971) firm that cannot sell all it wants needs no sticky wage, only a price that has not moved yet, and prices are sticky in frictionless runs as well.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27.
Row: ADR 1159

### D2. What does the price rule read?

Options:

- A. As ADR 1094 has it: what the enterprises would make in the month if they could sell it, here at the wage that clears.
- B. What they make. A service made to order has no gap between output and orders, so its price would stay where it is.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-27.
Row: ADR 1160

## Pass criteria

Written after the first 200 months of a run at ×10 and at ×30 had been seen, and before the runs that decide.

1. CI pack, ×10, 1,200 months: prices are at rest by ADR 1131, what households hold is never more than 5% above the first month, and world output from month 100 on is at most a hundredth below the run without this rule.
2. CI pack, ×30, 600 months: what households hold is never more than 10% above the first month, and the world price index stays below twice its start.
3. The sector matrices close, and no stored result moves.
4. The full pack, ×10: prices are at rest by ADR 1131. An owner-side run decides it, and #985 stays open until it does.

## Results

CI pack, `border_report` with the resting sections, main 84c5a19b, 1,200 months at borders ten times dearer:

| | Before | This rule |
|---|---|---|
| Prices move over the last 50 months, sales-weighted; ADR 1131 allows 0.42% | 0.26% | 0.12% |
| Most that households hold, over the first month | 1.14 | 1.01 |
| World price index at the end | 1.108 | 1.056 |
| World output over month 1, months 100, 600 and 1,200 | 0.988, 0.986, 0.989 | 0.994, 0.980, 0.980 |

At borders 30 times dearer, 600 months:

| | Before | This rule |
|---|---|---|
| World price index at the end | 23 | 1.13, at most 1.42 |
| Most that households hold, over the first month | 17.5 | 1.04 |

Criteria 1 to 3 are met. Output ends up to 0.9 hundredths lower than before, close to what criterion 1 allows: the earlier figure counts services that nobody bought. Criterion 4 waits for an owner-side run.

With option B of D1, a limit for every good, money stays as flat, and world output is 0.91 to 0.94 of month 1 from month 300 to month 500 where option A has 0.98.

## Known limits

- At borders 30 times dearer prices are not at rest after 600 months: they move by 1.7% over the last 50. The gate reads 1,200 months at ten times.
- The limit on what an enterprise may owe is still not a limit on paying wages. An enterprise of a traded good that loses money for good, in a country whose households hold nothing, can still run on an overdraft. No run here shows one that matters.

## Tests

1. `a_service_is_made_to_order_while_all_have_work`: after households lose nine tenths of their money, what services make is closer to what they sell in each of the next nine months, and employment is what it is without the section.
2. `a_frictionless_run_reads_the_forecasts_of_local_goods`: expecting no orders of traded goods changes nothing, expecting none of local goods does. It replaces `a_frictionless_run_does_not_read_the_forecasts` (RFC 0621).
3. The tests of RFC 0649, among them that every sector's accounts close.

## Spec changes

- 7.3: which goods the target holds for in a frictionless run (ADR 1159).
- econ SPEC, Output target: the same, and the output that the price rule reads (ADR 1160).

## References

- Barro, R. and Grossman, H. (1971), A general disequilibrium model of income and employment. American Economic Review 61(1).
- RFC 0112, RFC 0571, RFC 0621, RFC 0637, RFC 0649.
