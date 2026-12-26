# RFC 0575. Tax rates, spending and monthly transfers as scenario edits

Status: accepted
Date: 2026-12-24
Design sections: 9.6, 14.2; money SPEC (Fiscal state)
Release: 1.0, P5a (#1651 items 2 to 4)
Research: sources below

## Summary

A scenario can set tariffs, export taxes, one-off transfers and government purchases, but no tax
rate, no spending share and no transfer that recurs. The engine holds the first two as state of the
fiscal system. This RFC gives them edit targets, adds the third, and decides what spending does
when a tax rate is edited. The targets need the fiscal system on, like `one_off` (ADR 0710), so from
a pack they wait for its tables (#949).

## Decisions

### D1. Which targets, in which units?

All three are Policy edits, set only, in force from the edit's tick until set again. Each is
refused while the fiscal system is off, for an index out of range, and for a value outside its
range, before anything changes.

| Target | Value | Range |
| --- | --- | --- |
| `tax_rate.<country>.<instrument>` | the instrument's rate tau, by its index in `fiscal.rs` | 0 to 1; trade taxes (4) and seigniorage (7) refused |
| `spending.<country>.<category>` | the category's share of the revenue that spending reads (D2) | at least 0; energy subsidies (6) refused |
| `transfer.<country>` | model money per person a month, in the country's unit | at least 0, the total within the ledger's range |

Options:

- A. As the table: each edit sets a quantity the state already holds, or for the transfer the monthly
  form of `one_off`'s amount per person.
- B. Changes in points of GDP, as fiscal plans are quoted. The engine has no GDP target to hold, so
  a level would have to be worked out at the edit from the month's bases, which vary.

Recommendation: A. The statutory rate and the budget shares are what a government legislates, and
collection (kappa, informality, compliance) then stays between the rate and the revenue, as ADR
0884 needs. Trade taxes keep their own targets, and energy subsidies are the wedges of system 233
(ADR 0887), so a second way to set either would pay it twice.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0971

### D2. What does spending do when a tax rate is edited?

ADR 0361 pays out a held share of the tick's revenue. Under it a tax cut lowers spending by as much
at once, and no deficit appears.

Options:

- A. Spending reads revenue at each instrument's reference rate, the rate it started the run with. An
  edited rate then moves revenue and the deficit, and spending changes only with the tax bases or by
  a `spending` edit. A run with no `tax_rate` edit is unchanged.
- B. As now, a share of what is collected. A tax cut becomes a balanced-budget cut.
- C. Spending held at its level at the edit. The level then no longer follows the economy, so
  spending drifts as a share of income for the rest of the run.

Evidence: Romer and Romer (2009) take United States tax changes that were not made for reasons tied
to spending, and find no sign that tax cuts lower later spending; the budget returns through later
tax rises. Payne's (2003) survey of the tax-spend literature covers many countries. Its abstract
gives no common direction, and the paper itself was not read.

Recommendation: A, because it matches the cleaner evidence, and lets a scenario separate a
deficit-financed cut from a balanced one, which it makes with a `spending` edit beside the rate.

Trade taxes have no rate in the fiscal state, so their receipts count as collected. A tariff change
still reaches pops through spending, as the rebate gave it back (ADR 0870).

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0972

### D3. How is a monthly transfer paid?

Options:

- A. By system 232 with the tick's spending: `round_half_even(v x population x MINOR_PER_UNIT)`
  under GOV_TRANSFER, split over the pops by population, on top of the budget's shares. The
  consumption rule reads it as income it expects to go on, unlike `one_off` (ADR 0711).
- B. Under ONE_OFF every month: the rule would treat a standing payment as a windfall for ever.

Recommendation: A, because a transfer announced as standing is permanent income to the household
that gets it, and the account and matrices already read GOV_TRANSFER.

The amount is money of the country's unit. It converts when the country enters a currency union (ADR
0712), and `money_scale` leaves it, as it leaves the standing purchases (ADR 0909).

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0973

## Tests, fixed before the code

1. A VAT edit changes that tick's VAT by the ratio of the rates to the minor unit's rounding, leaves
   spending unchanged, and moves the government account by the difference.
2. A `spending` edit changes the category from its tick to `minor(v R)` with `R` the revenue at
   reference rates.
3. A `transfer` pays every pop its population share each month until set to 0; the tick's budget check
   (ADR 0873) holds; a run is the same through a snapshot.
4. Every refusal of D1 leaves the world's snapshot unchanged.

## Fixed with it

A country that entered a currency union at a rate other than 1 kept its standing purchases
(`final_demand`, ADR 0910) as amounts of its old money. They now convert with its other local
amounts.

## Sources

- Romer, C. D. and Romer, D. H. (2009), "Do Tax Cuts Starve the Beast? The Effect of Tax Changes on
  Government Spending", Brookings Papers on Economic Activity, Spring 2009, 139 to 214; NBER Working
  Paper 13548, abstract read at nber.org.
- Payne, J. E. (2003), "A Survey of the International Empirical Evidence on the Tax-Spend Debate",
  Public Finance Review 31(3), 302 to 324, abstract read at ideas.repec.org.

## Spec changes

- Money SPEC, Fiscal state: the three targets, the reference rate and the monthly transfer.
- 14.2: the targets in the Policy row.
