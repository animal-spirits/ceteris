# RFC 0513. The data state's input stocks at the order-up-to level

Status: accepted
Date: 2026-12-17
Design sections: 7.3, 15.3 (V1); econ SPEC State components, Initial state and the order rule; amends ADR 0266's note that the data state holds one month of every input
Release: 1.0, P2 (#1260)
Research: [Input stocks of the data state](../docs/research/data-state-input-stocks-2026-12-17.md)

## Summary

A start from the data state (`EconWorld::start_data_state`) held one month of base input use and
nothing in flight, while E3 orders up to an inventory position of 1 + COVER + L_k months (P149,
the econ SPEC's order rule). Tick 1 used the month, E3 ordered 2 + L_k months, traded orders landed
a lead later, and ADR 0266's cap cut labour to the stocks: on the CI pack world unemployment went
from 6.41% at tick 0 to 60.46% at tick 2 (frictionless, `--no-drift`; issue #1260), and on the
fixture to 7.35% at tick 2 and 30.4% at tick 7 (unbalanced). This RFC stocks the data state at the
order-up-to level, (1 + COVER + L_k) months of base use on hand, L_k the lead at the data state's
prices, nothing in flight. The owner's 2026-10-26 stress test from the data state stays as it is.

## Decisions

### D1. What input stocks does the data state hold?

Options:

- A. Stocks at the order-up-to level, (1 + COVER + L_k) coef_k Y0 of every input, L_k the lead
  to the enterprise's province at the data state's prices (0 for local goods), nothing in flight.
  The inventory position of the steady state, on hand; E3's first order replaces one month.
- B. (1 + COVER) months on hand and the base orders in the pipeline, as `start_steady`: the
  steady state's composition, but a third construction of base dispatch at load (after
  calibration stage 5 and `equilibrium::settle`), households' pipelines too for consistency, and
  goods in flight where the owner's record names the data state as having none.
- C. Keep one month and name the transient in the SPEC.

Evidence (study):

- The owner's gate decision of 2026-10-26 made the data-state run a stress test (`xfail(strict)`,
  now `v1_full_pack_from_the_data_state_stays_open`) and recorded what it stresses: "after the
  coal-led shock output stays at full employment while demand collapses", the coal-led gap being
  the equilibrium's coal output at about twice base output (econ SPEC, P2 gate and Open
  questions). It names the start as "prices 1, nothing in flight". The labour cap of ADR 0266
  came four days later; before it a short input could cut output but not employment. The
  tick-2 unemployment spike is the cap meeting the one-month start, not the coal-led gap, and it
  contradicts the record's "full employment". Option A keeps prices 1 and nothing in flight, and
  the test still fails if V1 from the data state holds, sending the question to the owner as the
  P2 gate says. Changing the stocks does not reverse the decision, so this item is not reserved.
- Caiani et al. (2016, JEDC 69, sections 1.1 and 4) set every initial stock from the stationary
  state so that stocks and flows are compatible from the start; Sterman's beer game is
  "initialized in equilibrium" with the supply line full. A start whose stocks sit below the
  agents' own targets gives a transient that belongs to the initialisation.
- Fixture (main 1514a863): under A frictionless unemployment stays within 1e-13 of its tick-0 value
  through tick 12 and at 6.31% at ticks 24 to 600 on both fixtures; the coal-led price gap stays (unbalanced fixture, world price
  index 1.072 at tick 120 against 1.132 at tick 24 before, both 1.057 to 1.058 at tick 600). The
  issue's CI-pack check with four months of stocks kept unemployment at 6.4148% through tick 3.

Recommendation: A, because it removes a transient that comes from an inventory position
inconsistent with the order rule, as the initialisation literature requires, keeps the start the
owner named for the stress test (prices 1, nothing in flight), reads the target from the same
COVER and lead E3 orders on, and needs no dispatch at load. B matches the steady state's
composition too, but duplicates base dispatch a third time and adds goods in flight to the start
the owner named. C keeps an artefact the stress test was not set up to measure.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-17 (#1260).
Row: ADR 0799

## Consequences

- The P2 fixture golden (`tests/golden/p2-econ.txt`, from tick 0) and the P3 workbench golden
  move; re-blessing them is the owner's.
- Fixture tests whose scenario is the one-month start's rationing lose their premise: the
  rationed province ticks of `frictionless_unemployment_is_the_natural_rate`, the chain binding
  of `local_chain_terminates_on_cycles` and `exact_fill_equals_converged_iteration`, the clip
  count of `world_counts_clip_bindings`, the starved enterprise of
  `input_orders_plan_on_notional_output_for_the_short_input`, the month-and-a-half setup of
  `short_input_is_ordered_on_notional_output_and_the_rest_on_constrained_output`, and the caps at
  L0 of `rationed_frictionless_wage_is_the_last_one_that_clears` (which still passes, on the
  unrationed root). Their rewrites set their stocks explicitly instead of reading them from the
  data state.
- The full-pack figures of the stress test are not measured here; the owner's pack run gives
  them.

## Spec changes

- Econ SPEC, State components: the data state's input stock is (1 + COVER + L_k) months of base
  use (ADR 0799).
- Econ SPEC, Initial state: input stocks at E3's order-up-to level, with the paragraph "Input
  stocks of the data state" (ADR 0799).
- Econ SPEC, the order rule's tie margin and the frictionless wage's flat stretch: the one-month
  start named as the start before ADR 0799.
