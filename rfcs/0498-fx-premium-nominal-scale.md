# RFC 0498. The exchange-rate premium is on the position over current nominal output

Status: accepted
Date: 2026-12-14
Design sections: 9.2, 17; money SPEC (P5a exchange rates)
Release: 1.0, P5a (#1403)
Research: [The scale of the exchange-rate premium: the position over current nominal output](../docs/research/fx-premium-nominal-scale-2026-12-14.md)

## Summary

ADR 0749 values the financier's position at base parity and P184 scales Gamma_c by Y_c(0), so
Gamma_c Q_c = Gamma q_c / Y_c(0) with q_c in c's own units: a currency's inflation and its real
growth since the base year raise the premium on the same real position, and a redenomination
by k multiplies it by k. RFC 0496 D2 recorded this as a known limit (its option D). The study
finds that Gabaix and Maggiori's nominal model divides Gamma by the current money supply of the
position's currency for exactly this reason, and that the layer already holds current nominal
output with no new state: each enterprise's base value added times its productivity and capital
factors and the posted price of its output over the data state's. This RFC scales P184 by that
sum over the currency's countries of the tick, which also gives a union the output of its
members after an entry. P184 stays 1, the form of ADR 0748 stays, and the member prior and
ensemble of the gate runs are unchanged.

## Decisions

### D1. The scale of Gamma_c

Options:

- A. Leave it: the 9.9 demand system replaces the rule in P5b. The RFC 0451 gate run is P5a,
  and at the 146% a year its member seed 5 reached, a constant real position of 0.1 of output
  reads 9.0 after 5 years.
- B. Real base output, Y_c(0) P_c(t) / P_c(0): removes inflation and keeps real growth, so a
  country whose potential doubles pays twice the premium on the same share of its output; it
  needs a base-normalised index per currency, re-linked at each union entry.
- C. Current nominal output from actual output or sales: output reads employment and sales are
  last tick's flow; on the fixture both reach 0 within 6 ticks of ADR 0407's shock, so 1 / Y_c
  has no bound.
- D. Current nominal potential output: Y_c(t) = 12 times the sum, over the enterprises of the
  currency's countries, of VA0 times the drift and capital factors of A times p(t) / p_o.
  Gamma_c = P184 / Y_c(t) and Q_c = q_c, the balance in c's own units, so Gamma_c Q_c is the
  position as a share of the area's annual nominal output. At the data state Y_c(t) = Y_c(0)
  exactly. Employment does not enter.

Recommendation: D, because it is the published nominal model's scale (Gamma over the current
nominal size of the position's currency), the only option that passes a redenomination and
removes both inflation and growth, and it reads no cyclical quantity.

Decision: D, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR 0757

### D2. The price that values potential output

Options:

- A. The area's consumer index `Currencies::price_level` (ADR 0484): buyer prices, so imports
  at the border and border wedges are in it (3.25 at tick 1 of the ntb x10 shock with output
  prices at 0.97) and the rate passes into it as import prices are refreshed. Needs a stored
  base per currency, kept at a missing observation and re-linked when membership changes.
- B. Each country's consumer level (`systems::price_levels`): the same index, with a stored
  base and a kept last value per country, restated at an entry.
- C. The posted price of each enterprise's output over the data state's price p_o of that
  output (`EconInputs::base_output_price`, ADR 0098). VA0 is valued at p_o, so nothing is
  stored. Posted prices are finite in every cell, so no observation is ever missing; they are
  restated at a union entry (ADR 0712), so the scale needs no unit factor; they are set at T4,
  before system 231, from last tick's rate, so the rate never reads itself within a tick.

Recommendation: C, because nominal output is output at output prices, and it is the only
option with no stored base, no missing observation and no direct pass-through from the rate.

Decision: C, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR 0758

### D3. The scale at a union entry

Options:

- A. Gamma_c per currency fixed when the rule opens, as now: after an entry the host keeps its
  own base output and the entrant's position is priced against it.
- B. Fixed at open and recomputed at each entry: a second code path for the same fact.
- C. Y_c(t) summed each tick over the countries the currency has that tick. At an entry at
  cross rate r the host's scale is its own output plus the entrant's at r in the next rate,
  and a retired currency has no country and no rate rule.

Recommendation: C, because membership is then read from the one place that holds it.

Decision: C, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR 0759

### D4. Stability accounting for the loop through prices

The scale puts the area's output prices into the premium. A deficit currency depreciates, its
prices rise and its position shrinks against output; a surplus currency appreciates, its prices
fall and the same balance is a larger share, with gain |Gamma_c Q_c| kappa a step, kappa the
pass-through of the rate into the area's output prices. kappa = 1 within the tick is the
valuation ADR 0749 rejected.

Options:

- A. Bound the amplifying side: a floor on Y_c(t) / Y_c(0) or a smoothed price. Each is a new
  register parameter with no source, and a floor breaks the redenomination.
- B. Add the loop to the block map under P03d's margin now, without a measured kappa.
- C. Neither now. The loop is stable for |Gamma_c Q_c| kappa below 1. On the fixture a short
  position of 0.4 of output closes by tick 120 and output prices move within 8% while the rate
  moves 87%. The fixture runs that end with no output do so under ADR 0749's rule too. A gate
  member that stops in system 231 with a surplus position and falling output prices opens B
  with its numbers.

Recommendation: C, because no instability was measured where the economy runs, and a bound
without a number breaks the spike rule.

Decision: C, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR 0760

### D5. The checkpoint

Options:

- A. Keep a Gamma_c per currency in the snapshot as a cache of the last scale: a second
  representation of what the prices and the membership already say.
- B. The rule's state is P184 and the decay. The currencies section takes its sixth version;
  a fifth-version section is refused at its tag, with or without the rule on.

Recommendation: B, because the scale is derived and a derived value in a checkpoint can
disagree with its source.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR 0761

### D6. P184's value and the gate runs

P184's register row says its value 1 was "Set by Antonio 2026-11-28 before the gate run; no
change after it". The value is the unit convention Gamma_c = 1 / Y_c with Y_c annual nominal
output. D1 changes the date Y_c is read at, not the value: at the data state Gamma_c is
1 / Y_c(0) as before (`at_the_data_state_the_scale_is_annual_base_value_added`). The gate the
row names, ADR 0407's, was run on 2026-11-28 and is a recorded no-go; it is not rerun or
rescored here and no criterion of it moves. The RFC 0451 gate run has scored no response: ADR
0751 holds it for the rule of RFC 0496, and `policy_shock::measure` stopped at member 5.

Options:

- A. P184 stays 1. The RFC 0451 gate run, still waiting under ADR 0751, runs on this scale with
  its criteria (ADRs 0619 to 0621), member prior and 32 members unchanged.
- B. Rescale P184 so a chosen run starts where it did: changes a value set before a gate run.
- C. Hold this RFC until the RFC 0451 run has been scored on ADR 0749's scale: scores the gate
  on a rule known to misprice its high-inflation members.

Recommendation: A, because the value is untouched and no run has been scored that the change
could be tuned to.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR 0762

## Pass criteria

- At the data state Y_c is 12 times the monthly base value added of the currency's countries,
  exactly on the fixture and within 1e-12 with country price levels of 0.25 to 2
  (`at_the_data_state_the_scale_is_annual_base_value_added`).
- Prices and the balance of a currency times 2 and 100 leave the rate where it was, exp(0.3)
  for a short position of 0.3 of output, within 1e-9 (`a_redenomination_leaves_the_premium_unchanged`).
- The same balance after the currency's prices doubled gives exp(0.15), whatever another
  currency's prices did (`own_inflation_shrinks_the_premium_of_a_fixed_balance`).
- Potential twice the base gives exp(0.15); employment halved changes no bit of the rate
  (`potential_growth_shrinks_the_premium_and_employment_does_not_enter`).
- After a union entry at cross rates 1 and 2 the host's Y_c is its own plus the entrant's at
  the cross rate within 1e-12, the retired currency's is 0, and the next rate of a position
  short 0.2 of the union's output is m exp(0.2) within 1e-9
  (`a_union_entry_scales_p184_by_the_unions_output`).
- A fifth-version currencies section is refused at its tag
  (`a_fifth_version_currencies_section_is_refused`).
- A floating currency other than the numeraire whose posted prices are all 0 stops system 231
  by name (the numeraire and a held peg do not read the scale)
  (`a_currency_without_nominal_output_is_refused`).
- The tests of RFC 0496 pass with their assertions unchanged. Their helper `short` read Y_c as
  1 / Gamma_c from the rule's state, which no longer holds a Gamma_c; it now reads
  `fx::nominal_output`. On that fresh world the two are the same number bit for bit, so no
  oracle moves.
- Not shown here: the RFC 0451 gate run on the full pack, and ADR 0407's gate. Neither was run.

## Spec changes

- specs/money/SPEC.md, P5a exchange rates: Q_c in own units, Gamma_c = P184 / Y_c(t), what
  Y_c(t) is, the loop through prices; the known limit of RFC 0496 is removed (D1 to D4).
- specs/money/SPEC.md, union entries: the host's scale after an entry (D3).
- spec/09 9.2: the position over the area's current nominal potential output (D1).
- spec/17 P184: Gamma_c = Gamma / Y_c(t); value 1 unchanged (D1, D6).
- Snapshot: currencies section version 6 (D5), CHANGELOG.
