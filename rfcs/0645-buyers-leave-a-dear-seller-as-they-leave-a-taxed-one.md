# RFC 0645. Buyers leave a dear seller as they leave a taxed one

Status: accepted
Date: 2026-12-27
Design sections: 8.3, 17.2 (S12)
Release: 1.0, P5a and P5b (#1188, #1848)
Research: none; it settles two forms that RFC 0027 gives for one lag

## Summary

With S12 on, buyers abroad change where they buy at P53's monthly rate. RFC 0027 lets the weight of a border crossing close that part of its gap in logs, and the weight of an origin's price in levels. For a small change the two are the same. For a large one they are not: in levels the quantity weight of an origin falls by at most `rho`, 2.2% a month at 30.6 months, whatever its price. A seller ten times as dear then keeps three quarters of its orders after a year and takes in almost eight times as much.

That feeds runaway prices. When the world comes to want much more from a small country, its price rises until the orders fit what it can make, and the orders hardly answer. On the CI pack a subsidy of half the price on Lithuania's exports takes its price level to 343 times the data state's in four years with banks on, and with trade at once it stays at 1.0. In the owner-side run of 26 December one member of the full pack still stopped until this lag was off too (#1188).

## Decisions

### D1. In which form does the weight of an origin's price adjust?

Options:

- A. In logs, as the crossings do: `ln w_t = (1 - rho) ln w_(t-1) + rho ln w*_t`, with `w* = p^-(theta + 1)`. A price that rises by `x` in logs has moved the units ordered by `(theta + 1) x (1 - (1 - rho)^n)` after `n` months at any size, which is what 8.3 says of a tariff. RFC 0458 asks for this: "one rule for every part of the delivered price keeps a tariff and an equal price rise equivalent to the buyer".
- B. In levels, as now. Each month a part `rho` of the buyers looks at prices again and the rest keep their quantities at any price. The measured short-run responses are of tariffs of a few points, where A and B agree, so they do not tell the two apart.
- C. The crossings in levels too. Then a tariff of ten times the price also leaves three quarters of the orders after a year.
- D. S12 off in the score. Antonio decided that it is on (ADR 1124).

P53 keeps its value: it is fitted on tariff changes, which reach sourcing through the crossings (ADR 0589).

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27; amends ADRs 0027 and 0633.
Row: ADR 1142

## Pass criteria

Fixed before the runs of 2 to 4, on the CI pack unless it says otherwise. The run of 1 was seen first.

1. Member 3 with banks and a subsidy of half the price on Lithuania's exports from month 13: its price level stays below twice the data state's for five years.
2. The rate-shock score with 32 members meets every criterion, without banks and with them.
3. The same 32 members last twenty years with banks.
4. The nesting test of S12 holds (`s12_nesting.rs`).
5. On the full pack all 32 members last the score's five years, without banks and with them. Owner-side.

## Results

RESULTS

## Known limits

- An origin whose price rises tenfold for a month and falls back loses 23% of its orders at 4.0 for `theta`, and wins them back as slowly.

## Tests

1. A price a hundredth, a hundred times and a hundredth part as high moves the quantity weight by `1 - (1 - rho)^n` of its way in logs after each of 24 months, and spending on an origin a hundred times as dear is below its start within a year.
2. `sticky_sourcing_is_as_slow_for_an_exchange_rate_as_for_a_price` asked for the mean in levels and now asks for logs, as D1 A decides. The other tests of S12 stay as they are: a settled run at any `rho` is the instant one bit for bit, and snapshots with a wrong weight are refused.

## Spec changes

- 8.3, 17.2 (S12), trade SPEC. S12 is off by default, so no golden moves. A snapshot keeps its form.

## References

- RFC 0027 (short and long run trade elasticities), RFC 0458 (quantity weights), RFC 0635 (S12 in the score).
