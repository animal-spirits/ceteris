# RFC 0637. When prices are at rest after a border shock

Status: accepted
Date: 2026-12-26
Design sections: 21.1, 21.2; specs/p5/PLAN.md (Gate P5a)
Release: 1.0, P5a (#985)
Research: [Border x10: small industries that keep producing for full warehouses](../docs/research/x10-overproduction-2026-12-24.md)

## Summary

The P5a gate asks that a frictionless run with border costs ten times higher lasts 1,200 months, breaks no invariant and ends with prices at rest, where the largest move of any one price in any of the last 50 months is at most 1e-6 (ADRs 0090, 0341).
Three switches built since carry the run through: households that save (`section.consumption`), enterprises that make what they expect to sell (`section.output_target`, RFC 0621) and markdowns on unsold stock (`section.markdowns`, RFC 0592).
The world settles, and a few small makers never do. This RFC asks what the gate should read, and in which world. **The limit in D1, 0.1% a year, was chosen after the small map's 0.08% a year was known.** The gate's criteria are Antonio's to change, and he took D1 knowing that.

## What was measured

CI pack, frictionless, without capital, currencies or central banks, 1,200 months, 90e659b8 (`border_report`), 2026-12-26:

| Border | The three sections | Price index over its start | Households' debt over the starting money | World output over month 1 | Move of prices over the last 50 months, weighted by sales | Largest step of one price in a month |
|---|---|---|---|---|---|---|
| x1 | on | 1.00 | 0 | 1.000 | 6e-15 | 1e-11 |
| x2 | off | 1.75 | 0.70 | 1.013 | 1.4% | 0.30 |
| x2 | on | 1.02 | 0.06 | 1.014 | 0.03% | 0.30 |
| x10 | off | 428 | 370 | 0.988 | 17% | 0.30 |
| x10 | on | 1.10 | 0.71 | 0.986 | 0.33% | 0.30 |

The last column is the price clip (P03c). Makers with nearly constant returns, such as those of refined fuels in Slovenia and of metals in Finland, sell nothing below their cost and everything above it, so their price passes it by a clip and falls back. Over the last 50 months the price of one of them moves by 1.7 as a log, about fivefold. Markets that move by more than a hundredth in that time hold 5% of world sales with border costs at ten times and the sections on, and nearly all of them without the sections.
The CI pack has no known equilibrium past border costs of 2.28 times (#992), so at ten times there may be none to come to rest at.

Tried against the makers that switch on and off, and dropped (#985): stock above its target read as supply; that with a gap over the mean of orders and output, which nearly stops them at x2 and ends in hyperinflation at x10; and prices that stop at full cost on the way up, which set more markets moving.

## Decisions

### D1. What does the gate read as prices at rest?

- A. The change of each price over the last 50 months, a log, averaged with the value supplied as weight: at most 0.42%, which is 0.1% a year. Offices publish inflation to a tenth of a point, so a move below that does not show in the statistic. The report gives beside it the largest move of any one price over those months and the part of sales in markets that move by more than a hundredth. The full pack has to pass as well as the CI pack.
- B. The largest step of any one price, at most 1e-6, as now.
- C. No limit: the run must last and break no invariant.

Old value: the largest |d ln p| of any market in any of the last 50 months at most 1e-6. New value under A: the weighted mean of |ln p(1,200) - ln p(1,150)| at most 0.0042. Reason: the old value asks every market of a world with thousands of small ones to stand still, and no rule tried does that; the new one asks it of the economy.

Recommendation: A. The model is at 0.33%, which is 0.08% a year, and without the three sections at 17%.

Decision: A, by Antonio, 2026-12-26, with the largest move of one price reported beside it and the full pack passing too before the criterion counts as met.
Row: ADR 1131

### D2. In which world?

- A. The frictionless benchmark world with the three sections on. They are off by default: markdowns move two goldens, and the output target makes the P5b score miss its credit criterion (#1871).
- B. The benchmark world as it is by default. The run lasts, with a price index of 428, and fails D1 A and B.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26.
Row: ADR 1132

### D3. What happens to the anchored price rule that was to carry this criterion?

ADR 0341 put the criterion on the money-anchored rule and its package E3 (`PriceAnchor::e3`, off by default). With the three sections, CI pack, 1,200 months:

| Border | Price rule | Price index | World output over month 1 |
|---|---|---|---|
| x3 | E3 | 1.05 | 1.012 |
| x10 | E3 | 1.15 | 0.000, and 0.01 by month 150 |
| x10 | the default | 1.10 | 0.986 |

- A. The default rule carries the criterion. E3 is no longer planned as the default (#561), and its two open faults at ten times (#989, #1003) close with that. Whether the switch is deleted is for the review of switches at the gate (ADR 0354).
- B. Trace E3 at ten times first.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26.
Row: ADR 1133

## Known limits

- With capital, currencies, central banks and slow trade, border costs ten times higher still end in an overflow: Estonia's output dies within 140 months and restarts in a hyperinflation (month 253). At twice the border costs that world lasts 1,200 months (#985). The gate has always read the frictionless world.
- The full pack has not been run. The gate stays open until it passes.

## Tests

1. `border_report` prints the readings of D1 for the run with the sections on and off.

## Spec changes

- 21.1 and 21.2 where they name the border criterion; specs/p5/PLAN.md, Gate P5a; `tests/perf/p5a-gate.md`.
