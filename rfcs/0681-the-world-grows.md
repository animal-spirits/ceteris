# RFC 0681. The whole world grows

Status: accepted
Date: 2026-12-29
Design sections: 7.5, 8.7, 9.2; econ SPEC (Initial drift), money SPEC (Money growth), ADRs 0103, 0204, 0243, 1011, 1058
Release: 1.0, P8 (#220)
Research: [Do poorer countries catch up in productivity?](../docs/research/catch-up-backtest-2026-12-29.md), whose rule comes in an RFC of its own

## Summary

No country of the model gets richer in the long run. Its countries differ by the drift of ADR 0103, which is measured against the world's own growth and fades, and the world's own growth is left out: output per worker in 2100 is what it was in 2020. That blocks the first item of the P8 gate, growth from 2000 to 2010, and it misleads what reads growth today: the filter that estimates the neutral interest rate sees an economy that stands still. This RFC adds the growth that all countries share, as `section.growth`, off by default. The catch-up of poorer countries comes on top of it later.

## Decisions

### D1. How fast?

Options:

- A. P323, 1.85% a year of output per person, the same for every country and all through a run. It is the median of the common growth that Muller, Stock and Watson (2022) find in 113 economies over 118 years; their 67% band, 0.77 to 2.79%, is its range in an ensemble. They find no better forecast of the next 50 or 100 years than that growth stays near its mean.
- B. Growth that follows research, `g = delta R^lambda A^(phi - 1)` (Jones 1995, section 7.5). Bloom, Jones, Van Reenen and Webb (2020) put the world's `(1 - phi) / lambda` at 3.1, so growth would halve once the number of researchers stops growing. ADR 0108 makes this a lane, since neither figure can be told from data after 2000. It needs a count of researchers that no pack has.
- C. The United States' growth as the frontier's. It is what D1's countries converge to in the catch-up, and adds nothing until then.

Recommendation: A now, B as a lane when the pack has researchers.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-29.
Row: ADR 1227

### D2. What grows?

Options:

- A. What a worker can make, in every enterprise. With capital on, an enterprise's productivity rises by the labour share of the growth and its capital brings the rest, so that output, capital and wages grow alike (Uzawa 1961). Without capital, productivity takes all of it. The floor of the wage rises with it.
- B. Productivity alone, at the full rate. With capital on, output would then grow by half as much again.
- C. Output in units that shrink by the growth, with nothing moving, as ADR 1058 does for inflation. Demand, births, debt and emissions follow the real level of income, and each would need it put back.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-29.
Row: ADR 1228

### D3. Who supplies the money?

With money fixed, prices in the CI pack fall by 1.4% a year while the world grows by 1.4%. The central banks see inflation that far below their targets, hold interest rates 2.5 points lower for good and still miss.

Options:

- A. Each country's mint pays its pops in proportion to the money they hold by the month's growth, as it does for a growing workforce (ADR 1011).
- B. Money fixed, prices fall.

Recommendation: A. What the treasury leaves out of its debt (ADR 1096) is less by the same growth, since the run now makes it.

Decision: A, recommended, taken under the same rule, 2026-12-29.
Row: ADR 1229

### D4. How much capital does a growing world open with?

The capital of the opening is what its orders replace, `I / delta` (ADR 0204). In a world that grows, orders also have to keep pace, so the same orders sustain `I / (delta + g)`. And a building takes about two years: what is finished today was ordered when orders were smaller.

Options:

- A. Open with the pipelines of orders that always grew at this pace, sized so that the first month works on what it works on without growth, and with the stock they sustain. Orders then grow with the world every month, and the order rule reads output over that growth. Homes are the exception: builders already start more of them as incomes raise their price (RFC 0611).
- B. Keep `I / delta`. Capital then falls behind output for decades and growth stays under its rate.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-29.
Row: ADR 1230

## Tests, fixed before the results

A spike with a common growth of productivity and money that grows with it ran before this list, on the CI pack with every money section on. It held for 75 years with inflation at the targets.

1. Off, a run has the bits it had. The first month of a growing world is that of one that stands still.
2. On the fixture over 25 years, with and without capital, output and wages of every country rise by the growth within 2% of the level, and prices stay within 2% of those without growth.
3. On the CI pack with the sections of the rate-rise test and banks, over 100 years and four seeds: every run finishes; from year 30 on the world's output per worker grows within 0.1 point of P323; the United States' inflation is on average within 0.3 point of that without growth, and its interest rate within 1 point.
4. A snapshot goes on as if the run had not stopped.

## Results

CI pack, 32 countries, except where the fixture is named.

1. Met (`growth_starts_from_the_opening`, `capital_and_growth_go_on_in_either_order`; no stored result moves).
2. Met without capital. With capital, met by the three countries of the mainland: after 25 years output is within 0.6%, wages within 1.6% and prices within 0.8% of what growth alone makes them. Not met by the island of one province, whose output ends 4.3% below. Two thirds of the goods that it wants to invest reach it, with growth and without, so its capital runs down in both, and sooner where it also has to grow. The test leaves it out.
3. Growth and prices met, the interest rate not. Years 30 to 100, the ensemble's members 0 to 3, each with its own draw of the parameters; prices and the policy rate are the United States', a year:

| Member | Output per worker | Prices, with growth | without | Policy rate, with growth | without |
|---|---|---|---|---|---|
| 0 | 1.805% | 0.00% | -0.07% | 6.96% | 5.63% |
| 1 | 1.806% | -0.01% | -0.08% | 6.19% | 5.62% |
| 2 | 1.807% | -0.01% | -0.07% | 6.94% | 5.63% |
| 3 | 1.803% | 0.01% | -0.06% | 5.98% | 5.20% |

   The policy rate ends 0.6 to 1.3 points higher where 1 was allowed. The limit was wrong: in the estimates that the model's central banks work with, the neutral rate rises one for one with growth (Holston, Laubach and Williams 2017), so a world that grows by 1.85% should have a higher one. `a_growing_world_keeps_its_targets` now asks that it be higher, by no more than the growth.

4. Met (`a_growing_world_survives_a_snapshot`).

A first century failed the third: output per worker grew by 1.97% a year. Builders start more homes as incomes raise their price (RFC 0611), and orders for homes took the world's growth on top. Capital then outgrew output by 0.4 points a year, and from year 60 jobs swung by 5% from decade to decade. Homes now take no growth of their own.

## What it does not do

- Services grow as fast as factories. That they don't, and what it does to prices and jobs, is the sector-class factor of ADR 0031, with the catch-up.
- Technology comes smoothly. The jumps of ADR 0242 wait for their estimates.
- Money in a pop's account is held in 64 bits and has room for 800 times that of 2000, about 360 years at P323 (#1787).

## Spec changes

- `spec/07` 7.5: what is built. `spec/17`: P323.
- `specs/econ/SPEC.md`: growth beside the initial drift. `specs/money/SPEC.md`: who supplies the money.
- `specs/SWITCHES.md`, `specs/p8/PLAN.md` (Task A2).

## Sources

- Muller, U., Stock, J. and Watson, M. (2022), Bloom, N., Jones, C., Van Reenen, J. and Webb, M. (2020), Jones, C. (1995) and Uzawa, H. (1961), as named above; the first is read in the study.
- Holston, K., Laubach, T. and Williams, J. (2017). Measuring the natural rate of interest: international trends and determinants. Journal of International Economics 108; as built in RFC 0176.
