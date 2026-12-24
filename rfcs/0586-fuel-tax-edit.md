# RFC 0586. Fuel taxes and subsidies as a scenario edit

Status: accepted
Date: 2026-12-24
Design sections: 9.6, 14.2; money SPEC (Fiscal state)
Release: 1.0, P5a (#1781)
Research: sources below

## Summary

`section.energy_policy` starts each country's fuel tax at its level of 2000 and holds it (ADR 0278). A
scenario cannot raise a fuel tax or end a subsidy, though buyers already answer a change. This RFC adds
the edit.

## Decisions

### D1. Which target, in which unit?

A government sets an amount per litre. The run's fuel goods have no litres, and a player cannot know
the model money per model unit that the state holds.

Options:

- A. The Policy edit `energy_tax.<country>.<energy good>`, the energy good 0 crude oil and gas, 1 refined
  fuels, 2 electricity. Set, the value is the tax as a share of what the good cost at the base in the
  country: 0.5 adds half the price of 2000. Below 0 it is a subsidy, above -1. Multiplied (`mul`), it
  scales the tax in force: 1.2 raises it by a fifth, whatever its level. It stands until set again.
- B. A share of the current price. The tax then moves with every price, as a VAT does. Fuel excises are
  amounts per litre almost everywhere, so a rise in the oil price leaves them and inflation wears them down.
- C. A share of GDP, the table's unit. The rate it needs depends on the purchases it changes.

Recommendation: A. The base cost is the mean over the country's provinces weighted by their base income,
in the country's money after any currency union. The multiple answers the common question, a fuel tax
twice as high, without knowing the level of 2000.

The edit needs the energy policy on, and is refused by name without it. An unknown country or good, a
value outside the range and an amount beyond the ledger are refused before anything changes.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1013

## What an edit does

As for the other taxes (ADR 0972), spending does not follow the receipts: a higher fuel tax lowers the
deficit. A scenario that gives the money back adds a `transfer` edit beside it.

A country that sold fuel below its untaxed price in 2000 starts at a tax of 0 (ADR 1000). Its negative
ratio in `econ_energy_wedges` gives the size of that gap, which an edit closes with a tax above 0.

On the small test world, doubling a tax of about 18% of the base price raises the price with tax by about
15%. After a year the country buys 5% less fuel, an elasticity of about -0.3, and the receipts are 91%
higher. Labandeira, Labeaga and López-Otero (2017) average the published estimates at -0.2 in the short run
and about -0.7 in the long run for gasoline. Households alone cut by 18%, partly because the tax takes
income that nobody gives back.

## Tests, fixed before the code

1. A doubled tax doubles the amount per unit, cuts households' purchases and raises receipts; other
   countries keep theirs.
2. A set tax is the share of the base cost, in the country's money; 0 ends it; a negative one is paid by
   the government and raises purchases.
3. Every refusal leaves the world's snapshot unchanged.

## Sources

- Labandeira, X., Labeaga, J. M. and López-Otero, X. (2017), "A meta-analysis on the price elasticity of
  energy demand", Energy Policy 102, 549 to 568; read as RSCAS Working Paper 2016/25, Table 4:
  https://cadmus.eui.eu/bitstream/handle/1814/40870/RSCAS_2016_25.pdf

## Spec changes

- Money SPEC, Fiscal state; 14.2, the Policy row; `specs/SWITCHES.md`, `section.energy_policy`.
