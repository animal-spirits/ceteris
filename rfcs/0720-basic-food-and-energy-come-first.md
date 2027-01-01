# RFC 0720. Basic food and energy come first in a shortage

Status: accepted
Date: 2026-12-31
Design sections: 8.2, 8.6, 17.1
Release: 1.0, P4 (#2053)
Amends: RFC 0020 (rationing within the tick)

## Summary

When a market has less than what is ordered, the design fills what households can't do without first, then what enterprises order, then the rest (8.2). The first of the three was left for later (RFC 0020), so enterprises have come before people in every shortage: where makers alone order more grain than there is, people get none. This RFC says how much food and energy a person can't do without, and has it filled first, at the sellers of traded goods and in each province's own power.

## Decisions

### D1. How much is essential?

Food. The cheapest diet with enough energy, 2,109 kcal, costs 0.57 international dollars of 2011 a day on average over the world's countries, and about the same in poor and rich ones, 0.50 to 0.67 by income group (Bai, Alemu, Block, Headey and Masters 2021). At the consumer prices of 2000 that is 159 dollars a year.

Energy. A home that is warm or cool enough, lit, with hot meals and a fridge takes 19 EJ a year for shelter and 20 EJ for food for the 9.2 billion people of 2050, which is 4.2 GJ a person (Kikstra, Mastrucci, Min, Riahi and Rao 2021, reference case). Untaxed diesel at 0.30 dollars a litre (ADR 1000) and 35.9 MJ a litre makes that 35 dollars a year.

- A. These costs, food at the country's price level. Each is split over the goods that meet it (farm goods and food; oil, gas and fuels, coal, and power) as the country's households split their spending in 2000, and is no more than they spent. A person's order counts as essential up to it.
- B. A part of what each country bought in 2000, the same everywhere. It would call far more essential in rich countries than in poor ones.
- C. The part of households' orders that the preferences keep whatever the income (8.6). PIGL has no such part.

Recommendation: A. It comes from what people need, and with the tables of 2000 it makes 6 to 13% of the spending on food essential in western Europe, Japan and the United States, 29% in China and 42% in the rest of the world, and 4 to 21%, all, and 50% of that on energy. In China homes spent 20 dollars a person on fuel and power in 2000 and burnt straw and wood beside it.

Decision: A, under Antonio's standing rule (law 9, ADR 0528).
Row: ADR 1310 (P363, P364)

What it leaves out: the diet's cost is one of shops, and the model's spending on food is what makers get, with the shops' part in services, so the food is somewhat overstated. The energy is that of 2050's homes, whose stoves waste less than those of 2000.

### D2. Where does it come first?

- A. At the sellers of a traded good, once orders are in: each buyer's essential orders go to its sellers as its other orders do, and every seller fills those first, then enterprises pro rata, then people's other orders. All households that order from a seller get the same part of what they ordered, as now. For power, builders and services, which can't be stored, enterprises draw on the month's output before people order. There a producer keeps what people ordered of it last month that they need.
- B. The same with a class of its own for essential orders on the way to the buyer, so that a poor buyer gets all of its need and a rich one no more than its own. It costs half as much again in the most expensive step of the month, in every month, for a difference between buyers of one seller.

Recommendation: A. The extra step runs only for a good that is short somewhere.

Decision: A, under Antonio's standing rule (law 9, ADR 0528).
Row: ADR 1311

It acts under `section.essentials`, off by default, where shortages are shared by priority. The proportional and the mixed rule keep their numbers.

## Limits

Written before the runs on the pack.

1. Without the section, and under the mixed and the proportional rule, nothing moves.
2. With it a calm year on the pack is the same to the last bit.
3. In a shortage that both classes feel, the essential orders of a seller are filled in full or up to all that it has, before enterprises get any.

## Results

CI pack, 2026-12-31, commit of this PR.

1. Met: `essential_orders_come_first`, `people_get_what_they_need_first`.
2. Met: `a_calm_year_keeps_its_bits`, with up to 3 markets short in a month.
3. Met: `people_get_what_they_need_first` on the fixture, `power_for_homes_is_kept` for power.

What it does when farms everywhere bring in less from the first month on (`people_eat_first_when_harvests_fail`). For each of the 32 countries the least that its sellers gave people in any of 24 months, buyers abroad included, over what its people need:

| Farms bring in | Countries below 1, without the rule | With it | Germany | Austria | Japan | Slovakia |
|---|---|---|---|---|---|---|
| a half | 0 | 0 | 15.80, 15.80 | 9.64, 9.63 | 10.40, 10.39 | 3.91, 4.01 |
| a twentieth | 22 | 20 | 3.66, 3.63 | 1.48, 3.33 | 0.10, 0.64 | 0.00, 0.49 |

With half of the harvest nobody goes below what they need, with the rule or without it: people in 2000 bought several times the cheapest diet, and the shortage falls on that. With a twentieth the rule decides who eats: the worst month gets better in 28 countries and worse in three that had more than they need. One of those, the rest of the world, falls from 2.12 to 0.95: its sellers also serve the essential orders of buyers abroad. All on the CI pack with the data of #1529.

## What it does not do

- The section stays off by default until the P4 verdict, since a run with shortages moves.
- Hunger has no consequence yet (P58, RFC 0029).
- The government's purchases come with the other orders of households.

## Spec changes

- `spec/08` 8.2 and 8.6, `spec/17` P363 and P364, `specs/trade/SPEC.md` (Deviations, rationing row), `specs/econ/SPEC.md` (Production), `specs/SWITCHES.md`.

## References

- Bai, Y., Alemu, R., Block, S., Headey, D. and Masters, W. (2021). Cost and affordability of nutritious diets at retail prices: Evidence from 177 countries. Food Policy 99, 101983. CC BY 4.0.
- Kikstra, J., Mastrucci, A., Min, J., Riahi, K. and Rao, N. (2021). Decent living gaps and energy needs around the world. Environmental Research Letters 16, 095006. CC BY 4.0.
- Pichler, A. and Farmer, J. D. (2022), as RFC 0020 read it.
