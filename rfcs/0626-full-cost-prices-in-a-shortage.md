# RFC 0626. A seller short of goods asks at least what they cost

Status: accepted
Date: 2026-12-26
Design sections: 8.2, 14; trade SPEC (Price rule), money SPEC (test plan)
Release: 1.0, P5a (#1188, #1848)
Research: none of its own; the sources are read below

## Summary

The price rule of 8.2 reads orders, output and stock. It reads no cost. In a run whose price gain is small, a good whose inputs grow dearer sells below cost for years while its makers hire fewer people, and the shortage that follows moves its price by next to nothing. In the end a place stops making something that it needs for everything else, and prices run away until the ledger overflows. This RFC has
a market with more orders than goods ask at least its full cost.

## What goes wrong

Ensemble member 22 on the CI pack (kappa1 0.190, gain share 0.034, the sections of the rate-shock gate, twenty years) stops in month 232 with Bulgaria's price level at 5e18 and Malta's at 9e14. In Malta, with `section.output_target` on, which saves Bulgaria:

- By month 126 the fuel that a unit of electricity takes costs about 55% more than at the start, and electricity sells for 17% less, both slowly, since the small gain keeps a month's step to a few tenths of a percent.
- What is left for wages and capital per unit of electricity falls from 0.57 to 0.26, and its makers cut output by more than half, to a third of the start's in month 132. Orders are then twice the output, and the price rises by 2% in half a year.
- Services and construction need electricity, and electricity needs services. By month 144 most provinces have 0.3% of their people at work. Orders for construction and services are 35 to 45 times what is made, so their prices rise by the clip of 30% every month, take expected inflation, the policy rate and the currency with them, and do not bring back output, because the inputs rise as fast.

At the default gain share of 0.5 the same member stays calm for twenty years.

## Decisions

### D1. What does a market with more orders than goods ask?

Options:

- A. The greater of the rule's price and the full cost of a unit, `C = sum_k coef_k P_k + a_VA w L0 / (s_L A VA0)`: the inputs at the buyers' prices, and the value-added price at which the enterprise would employ its normal labour at the going wage. That holds the wages and the normal return on capital. The rise in a month is bounded by the clip of the rule. The opening price of a calibrated world is C
  (to 5e-16 in every market of the CI pack), so a world at rest does not move and no number is added.
- B. The same with the inputs alone, the least at which it pays to run a plant that stands already. Member 22 still overflows, at tick 200.
- C. A tenth of the gap to C a month. Member 22 still overflows, at tick 221: electricity falls behind its inputs as before.
- D. Every market moves by a part of its gap to C, up or down, whatever its orders. At 10% a month United States prices fall by 4.5% in a year and its output by 17%, and at 5% Bulgaria's prices rise 32,000-fold: a market with unsold goods is held up by its costs.
- E. A prior on the gain share that leaves out the runs that break. Member 22's prices are in fact near fixed, which no evidence supports, but the full pack's members stop at gain shares up to 0.98 (#1188).

In a survey of 11,000 firms in nine countries of the euro area, more than half set their price as a markup on cost (Fabiani et al. 2006, Table 4). Asked what makes them raise it, they score raw materials 3.1 and labour 3.0 on a scale of 1 to 4, and demand 2.2; asked what makes them cut it, competitors' prices come first at 2.8 (Table 10). Costs raise prices more than they lower them. Across 242 markets in the
United States prices follow costs up faster than down in two of three (Peltzman 2000, as Ritz 2015 reports it). A works in the one direction that both describe, and only where a seller can sell all it has.

What A leaves out: it moves the whole market's price to cost within the month, where the average firm changes its price once in most of a year. C shows that a slower rule of this form is not enough.

B, C and D were run without the capital factor in A, at which the plant an enterprise has built lowers the cost of a unit.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26.
Row: ADR 1106

### D2. Where is it on?

Options:

- A. In the configuration of the rate-shock gate and the reports that share it (`policy_shock::SECTIONS`) now, and by default at the next approval of the goldens, since it moves every golden with a shock. The shock, the windows and the criteria do not change.
- B. Off until the full pack has run with it.

Recommendation: A. The gate's last full-pack run failed and is on record (#1188). `member_report` now compares the gate with and without the section on the members that stopped there, so the next owner-side run says whether the cause is the same.

Decision: A, recommended, taken under the same rule, 2026-12-26.
Row: ADR 1107

The switch is `section.full_cost`, off by default.

## Results

CI pack, the sections of the rate-shock gate, 2026-12-26.

**Twenty years of the 32 members of `register_priors`.** Without the section member 22 stops in month 232. With it none stops, and the largest inflation over twelve months after the first two years is 10%, in Ireland in member 3. The standard deviation of annual inflation over the members, in points:

| | Years 3 to 10, median and largest | | Years 11 to 20, median and largest | |
|---|---|---|---|---|
| | Without | With | Without | With |
| United States | 0.90, 1.8 | 0.60, 1.1 | 0.40, 1.2 | 0.25, 0.6 |
| Germany | 1.15, 6.6 | 0.80, 1.8 | 0.25, 8.4 | 0.35, 1.0 |
| Japan | 0.70, 2.1 | 0.80, 1.5 | 0.25, 1.6 | 0.60, 1.5 |
| United Kingdom | 0.60, 1.7 | 0.50, 1.2 | 0.20, 2.8 | 0.40, 1.0 |

The members whose cycles #1848 reports are calm: Germany's in member 3 falls from 8.4 to 0.7 in the second decade, in member 29 from 4.7 to 0.7 and in member 30 from 3.6 to 0.3. The median member moves more than before in Japan and the United Kingdom. No shock drives these runs, so the record, about 1.2 in the United States in 2000 to 2019, is an upper bound for them.

**The rate-shock score** (`policy_shock_ci`, a surprise rise of 1 point in the United States, 32 members; without the section on main 8015a091):

| | Without banks | | With banks | |
|---|---|---|---|---|
| | Without | With | Without | With |
| Output at its lowest | -0.85%, month 10 | -0.80%, month 8 | -0.85%, month 10 | -0.86%, month 8 |
| Output, months 6 to 24 | -0.31% | -0.20% | -0.35% | -0.20% |
| Prices, months 24 to 48 | -0.14% | -0.12% | -0.08% | -0.01%, not met |
| Currency on impact | +1.8% | +1.8% | +1.8% | +1.8% |
| Real credit, months 12 to 36 | | | +0.17%, not met | +0.02%, not met |

The P5a criteria are met with and without. Under the P5b gate lending misses its sign on main already: prices fall by 0.8% within the year and lending does not follow, so what is lent is worth more. The section brings it closer to zero and not below. It also has output and prices recover faster, and with banks the mean of prices is then no longer below zero with confidence. Both are open under #217; the shock, the windows and the criteria stay as they are.

**Crises** (`crisis_report`, four members, twenty years): no banking or currency crisis and 0.16 to 0.31 housing busts a year per 100 countries, all in Bulgaria and Romania.

**Purchases** (`spending_multiplier`): what a purchase of 1% of GDP adds to output over its cost, by the share of labour at work: 0.20 at 0.98, 0.16 at 0.97, 0.25 at 0.955, 2.2 at 0.94, 1.4 at 0.92, 1.5 at 0.88 and 1.3 at 0.77. With the section on, governments that spend 0.85 of the made-up government's leave as many at work as those that spend all of it (0.967 against 0.978), so that state of the test had no slack to measure. It spends 0.83 now. What the test asks is unchanged.

## Tests

1. A market with more orders than goods asks the greater of the rule's price and its cost, up to the clip; one with fewer keeps the rule's price bit for bit.
2. The cost scales one for one with wages and input prices.
3. The switch survives a snapshot.
4. The rate-shock score, the crisis report, the multipliers and twenty years of the 32 members.

## Spec changes

- 8.2, 14; trade SPEC (Price rule), money SPEC (test plan), SWITCHES.

## References

- Fabiani, S., M. Druant, I. Hernando, C. Kwapil, B. Landau, C. Loupias, F. Martins, T. Mathä, R. Sabbatini, H. Stahl and A. Stokman (2006). What firms' surveys tell us about price-setting behavior in the euro area. International Journal of Central Banking 2(3).
- Peltzman, S. (2000). Prices rise faster than they fall. Journal of Political Economy 108(3). Read in Ritz (2015).
- Ritz, R. A. (2015). The simple economics of asymmetric cost pass-through. Cambridge Working Papers in Economics 1515.
