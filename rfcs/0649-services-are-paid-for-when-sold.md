# RFC 0649. Services are paid for when they are sold

Status: accepted
Date: 2026-12-27
Design sections: 7.3, 8.2; econ SPEC (Output target, Income); amends ADR 0112 (Markets) where `section.output_target` is on
Release: 1.0, P5a (#985)
Research: none; the national accounts say what the output of a service is

## Summary

A province's market buys all that its enterprises make, at the posted price, and sells what is ordered (ADR 0112). Traded goods that nobody orders go into its stock. A local good keeps no stock: what is not sold is lost, and the market has paid for it. The market's loss passes to the country's owners as a negative dividend. An owner who owes money buys nothing (RFC 0480), so fewer services sell, and the loss goes on.

The border test of the P5a gate shows it. After borders ten times dearer the services of the countries hit hardest make up to 3.6 times what they sell for years, since the frictionless wage keeps everyone at work. On the CI pack households in debt owe 1.32 after 100 months, where all households hold 25.8 at the start (`border_report`, in units of the money before the first month). On the full pack they owe 32.5 at month 1,200, and prices still move by 0.71% a year where ADR 1131 allows 0.1%.

This RFC pays an enterprise of a local good for what it sells, where `section.output_target` is on.

## Decisions

### D1. When is a local good paid for?

Options:

- A. When it is sold. The market pays the enterprises the posted price for the units it sold, each by its part of what was made. National accounts value the output of a service this way: it "must have been provided to the consumers" when its production is complete, and sales are recorded when it is provided (SNA 2008, 6.17 and 6.98). An hour that a barber waits is no output.
- B. When it is made, as now. The owners pay for services that nobody had.
- C. When it is sold, traded goods too. ADR 0112's second decision built this, with a plan for output, and the frictionless runs hyperinflated. The E3 package (RFC 0342) has it as well. A traded good that is not sold still exists, and the merchant who holds it paid for it.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27.
Row: ADR 1151

### D2. Who bears the loss?

Options:

- A. The enterprise, by the rules that hold for its other losses: it keeps up to P148, three months of base sales, repays from later profits, and what lies beyond is written off against what the country's people hold (ADR 0112), or borne by its banks where they have books (RFC 0589). No owner is taken below zero.
- B. A rule of its own.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-27.
Row: ADR 1152

### D3. Where does it hold?

Options:

- A. With `section.output_target` on. That section already says that a good without a stock is made to order (ADR 1093), and the border test has it on (RFC 0637). It is off by default, so no stored result moves. In a frictionless run, where hiring does not read orders, this rule is all that the section does.
- B. Always. In a calm run the services made and sold differ by little, but every golden would move.
- C. A section of its own. One more switch, for a rule that has no use without the other.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-27.
Row: ADR 1153

## Pass criteria

The run of 1. had been made with a rough version of the rule when these were written.

1. CI pack, borders ten times dearer, 1,200 months: prices are at rest by ADR 1131, and households in debt owe less than 0.1 of `border_report`'s unit at every reported month, from up to 1.34.
2. The sector matrices close, and no stored result moves.
3. The full pack: prices are at rest by ADR 1131. An owner-side run decides it, and #985 stays open until it does.

## Results

CI pack, main dbf7a829 with this change, `border_report` with the resting sections, borders ten times dearer, 1,200 months:

| | Before | This rule |
|---|---|---|
| Prices move over the last 50 months, sales-weighted; ADR 1131 allows 0.42% | 0.33% | 0.26% |
| Most that households in debt owe, any reported month | 1.34 | 0.07 |
| World output over its start, month 100 | 0.964 | 0.988 |

Criterion 1 is met. Criterion 2: every sector's accounts close in six months of unsold services, and the tests and stored results are unchanged, but for the one test named below. Criterion 3 waits for an owner-side run.

With critical inputs (S24) on as well, a rough version of the rule left debt as low, but prices moved by 0.57% over the last 50 months, because prices of a few markets in Slovenia and Portugal cycle. S24 alone gives 0.34% on this pack, and on the full pack 0.91% a year against 0.71% without it, so it is not used in the border test.

## Known limits

- The enterprises owe more than before, up to their cap. On the CI pack households hold 29.5 at month 100 where they held 27.2 without the rule, and the difference is what enterprises owe. It falls back later.
- Frictionless wages still keep everyone at work on services that nobody buys. In the default mode the output target cuts jobs instead.
- An enterprise of a local good that uses its own good as input is paid for it like any other buyer's.

## Tests

1. `a_service_earns_what_it_sells`: D1, with and without the section.
2. `owners_do_not_pay_for_unsold_services`: D2.
3. `the_matrices_close`, for six months in which services go unsold.
4. `a_frictionless_run_does_not_read_the_forecasts` (RFC 0621) compared the section on with the section off. The two now differ by this rule, so it compares forecasts that are read as they are with forecasts set to zero every month.

## Spec changes

- 7.3, econ SPEC (Output target, Income) and trade SPEC.

## References

- United Nations and others (2009), System of National Accounts 2008, chapter 6. Read in the version of the Statistical Commission's 39th session.
- RFC 0112, RFC 0342, RFC 0621, RFC 0637.
