# RFC 0677. State-owned oil, gas and power can be switched on in a run: `section.state_cells`

Status: accepted
Date: 2026-12-28
Design sections: 9.6, 14.2; money SPEC (Pack tables, Fiscal state, Fiscal start)
Release: 1.0, P5a (#629, #949 table 14)
Research: none of its own; it lands what ADR 0278 decided

## Summary

ADR 0278 has the state own part of oil and gas extraction and of power, and take that part of the profits. The code has done so since #533, but no run could switch it on: ADR 0419 counts it as unwired, and it is the fourth such kernel where ADR 0353 allows three. This RFC names the pack table, says what a government does with the profits, and adds the switch. No pack has the table yet, so the switch is refused by name on a real pack, as `section.banks` and `section.energy_policy` were when they landed.

## Decisions

### D1. What does the pack hold?

Options:

- A. `econ_state_share`, one row a country: `oil_gas` and `power`, the state's part of the value added of each in 2000. Every enterprise of the good in the country has it.
- B. One row for each province and sector, as #949 lists it. The sources looked at for #629 give ownership by country (petroleum in Brunnschweiler and Poelhekke 2021, power in the OECD's regulation indicators), so every province of a country would repeat one number.

Recommendation: A. With the ten goods, `oil_gas` falls on the good that holds crude oil, gas and refined fuels together, as the fuel taxes do (RFC 0582).

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28.
Row: ADR 1215

### D2. What does a government do with the profits?

`econ_spending` adds up to all revenue less the primary balance, and all revenue includes `other_revenue`, where the profits of state enterprises are. A run raises no `other_revenue`, so spending is its share of the taxes alone.

Options:

- A. It spends the same share of the profits as of the taxes. They are the part of `other_revenue` that the run then does raise, and the primary balance over revenue stays that of 2000.
- B. All of them pay down debt, as the code did. An oil state would open with a surplus that the tables of 2000 do not have, and its people would lose the income for good.

Recommendation: A. The rule of ADR 1085 for slumps and debt acts on the larger spending as on the smaller. The part of spending that buys goods opens at what final demand had, so the profits add to transfers.

Known limit: where a run's profits are above the table's `other_revenue`, the section's log names the country and spending is higher than the tables say.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28.
Row: ADR 1216

### D3. When does the section go on?

Options:

- A. Before `section.fiscal` or `section.energy_policy`, whose rates are then set on incomes without the profits (ADR 0976), so that the taxes of 2000 are met. A run that starts without either halts in its first month and names them.
- B. It opens the fiscal system itself, as the fuel taxes do. The two could then not run together.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28.
Row: ADR 1217

## Tests, fixed before the first run

1. The table reads back by country, and a share above 1 is refused.
2. On the CI pack, with a made-up table: the switch is refused by name without the table and after `section.fiscal`. With it, a country above the 5% threshold gets profits in the first month and one below gets none, each country's taxes stay within 1% of those without the section, and spending over taxes and profits is that share of taxes without the section, within 1e-6. Prices move against the fiscal system alone.
3. Nothing moves with the section off: every golden is unchanged.

Changed after the first run: `state_cells_post_profits_to_the_government_account_against_the_fiscal_only_run` asserted that the government ends up with more money than without the profits, which was option B of D2. Its made-up government spends more than it takes, so with option A it ends up with less. The test now asks that every government is paid and that its account moves.

## Not covered

The table's sources and their licences (#949), the investment of state cells (ADR 0278), and foreign owners of oil.

## Spec changes

- 9.6 and 14.2; money SPEC, Pack tables, Fiscal state and Fiscal start.
- `specs/SWITCHES.md`: `section.state_cells`, and the count of kernels with no run path, now three; `specs/COUPLINGS.md`, row 13; `specs/p5/PLAN.md`, C4.

## References

- RFCs 0278, 0353, 0373, 0582.
- Brunnschweiler, C. and Poelhekke, S. (2021), Pushing one's luck: Petroleum ownership and discoveries, replication data, CC BY 4.0: https://data.mendeley.com/datasets/fgw25tgfmw/2 (page read for #629 on 2026-12-24; the variables are only in the files)
