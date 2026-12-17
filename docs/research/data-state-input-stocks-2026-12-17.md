# Input stocks of the data state: the inventory position at the start

2026-12-17, main 1514a863, issue #1260. Feeds RFC 0513 (ADR 0799).

## Question

A data-state start (`EconWorld::start_data_state`) holds one month of base input use and nothing
in flight. E3 orders up to an inventory position of 1 + COVER + L_k months (econ SPEC, the order
rule; P149 COVER = 1, L_k the lead of input k), and traded orders land L_k later. Should the
start hold the order-up-to level on hand (A), the steady state's split of 1 + COVER months on
hand and base orders in the pipeline (B), or keep one month and name the transient (C)?

## What the records say

- Econ SPEC, Initial state (as of 1514a863): the data state holds "input stocks at one month of
  base use ... nothing in flight". The calibrated steady state holds (1 + COVER) months on hand and
  the pipeline (calibration stage 5; `ceteris-calibrate` `steady.rs`), an inventory position of
  1 + COVER + L.
- ADR 0266 (2026-10-30): the labour cap on traded inputs; it notes the data state "holds one month
  of every input", which sets the tie margin `SCARCEST` and caps every fixture enterprise at L0 at
  tick 0. Its own steady-state check rests on stocks of (1 + COVER + L) months, where the cap never
  binds.
- Owner gate decision, 2026-10-26 (econ SPEC, P2 gate, Measured and Changes; `specs/pre-p3/PLAN.md`
  Step 3; `p2_gate.rs`): V1 is the run from the perturbed steady state; the run from "the data
  state of the calibrated inputs (prices 1, nothing in flight)" is a stress test, expected to fail
  V1, and `v1_full_pack_from_the_data_state_stays_open` fails when it passes "so that the question
  is reopened", reported to the owner before it is inverted. The recorded content of the stress:
  "after the coal-led shock output stays at full employment while demand collapses, merchant
  losses become pop debts ... and the price level returns slowly"; the SPEC's open question names
  the cause: "the equilibrium's coal output is about twice base output and intermediate demand is
  inelastic in units".
- The decision predates ADR 0266 by four days. Before the cap an enterprise short of an input
  still hired at its target, so the one-month stock could cut output but not employment. The 60%
  world unemployment at tick 2 (issue #1260, CI pack) is the cap meeting the one-month start; it
  is not in the owner's description, which says the opposite ("output stays at full employment").

## Literature (read)

- Caiani, Godin, Caverzasi, Gallegati, Kinsella and Stiglitz (2016), "Agent based-stock flow
  consistent macroeconomics: Towards a benchmark model", JEDC 69, 375-408; author accepted
  manuscript at eprints.kingston.ac.uk/35296, read 2026-12-17. Section 1.1: the values of stocks
  and flows "should be compatible since the beginning". Section 4 (calibration): the initial
  stocks of every sector are set from the stationary state of the aggregate model, and the
  history before the start (loan and capital vintages) is backed out "in each of the periods
  before the simulation starts" as if values had been constant. Section 5.1: scrapping the first
  periods is "a common practice", which the authors depart from by reporting the whole path.
- Sterman's beer game (MIT page `web.mit.edu/jsterman/www/SDG/beergame.html`, read 2026-12-17):
  "The game is initialized in equilibrium. Each inventory contains 12 cases and initial
  throughput is four cases per week." A 2022 replication (arXiv 2202.12786, read 2026-12-17)
  gives the standard start, citing Sterman (1989): 12 units on hand, 4 in transit at each
  shipping stage and 4 orders in the order chain. Inferred, not stated by either: the equilibrium
  start fills the supply line, so a player's first order replaces throughput, not a missing
  pipeline.
- Cited by ADR 0266, not read here: the order-up-to policy (Arrow, Harris and Marschak 1951;
  Scarf 1960).

The common point: a start whose stocks are inconsistent with the agents' own targets produces a
transient that belongs to the initialisation, not to the economics. Both sources start every
stock at the level the decision rules hold in the stationary state.

## Measurements (fixture, main 1514a863 and the change of option A)

World unemployment (1 - sum L / sum L^s) and world price index, data-state start, frictionless:

| Fixture | Rule | t1 | t2 | t6 | t8 | t24 | t120 | t600 |
|---|---|---|---|---|---|---|---|---|
| balanced (`small_world`) | one month | 0.0631 / 1.018 | 0.0735 / 1.046 | 0.0631 / 1.068 | 0.0631 / 1.068 | 0.0631 / 1.069 | 0.0631 / 1.050 | 0.0631 / 1.033 |
| balanced | A | 0.0631 / 1.018 | 0.0631 / 1.020 | 0.0631 / 1.023 | 0.0631 / 1.023 | 0.0631 / 1.023 | 0.0631 / 1.034 | 0.0631 / 1.034 |
| unbalanced (`unbalanced_world`) | one month | 0.0631 / 1.018 | 0.0735 / 1.053 | 0.2007 / 1.093 | 0.2612 / 1.101 | 0.0631 / 1.132 | 0.0631 / 1.101 | 0.0631 / 1.057 |
| unbalanced | A | 0.0631 / 1.018 | 0.0631 / 1.025 | 0.0631 / 1.040 | 0.0631 / 1.045 | 0.0631 / 1.064 | 0.0631 / 1.072 | 0.0631 / 1.058 |

Under A frictionless unemployment stays within 1e-13 of its tick-0 value through tick 12 and at
6.31% at every tick printed to 600, on both fixtures. The coal-led price shock stays: on the unbalanced fixture the index still rises, to
1.072 at tick 120 (1.132 at tick 24 with one month), and both rules reach 1.057 to 1.058 at 600.
The one-month start also orders 2 + L months of every input at tick 1, a demand burst that the
order-up-to start does not have (default mode, balanced: unemployment 4.5% at tick 2 with one
month, 6.3% under A).

Default mode, world unemployment: balanced one month 0.0447 (t2), 0.0860 (t24), 0.0630 (t600);
A 0.0632, 0.0910, 0.0632. Unbalanced one month 0.0441, 0.5845 (t12), 0.0594 (t24), 0.0618 (t600);
A 0.0628, 0.2066 (t12), 0.0930 (t24), 0.0628 (t600). The default wage rule's own adjustment remains
in both.

Not measured here: the CI pack and the full pack (no pack in this environment). The issue's
local check with four months of stocks on the CI pack kept unemployment at 6.4148% through tick 3
and within 0.07 points to tick 8.

## Reading

A gives the start the steady state's inventory position, which is what E3 reads, with the
quantity on hand instead of in flight; it keeps "nothing in flight", which the owner's record
names as part of the data state, and needs no dispatch at load. B gives the steady state's
composition too, as the beer game does, at the cost of a third construction of base dispatch
(after calibration stage 5 and `equilibrium::settle`) and, to be consistent, households'
pipelines as well; it also changes the "nothing in flight" the owner named. C keeps a transient
that comes from ADR 0266 meeting the start, not from the price and quantity gap the stress test
was set up to stress. The stress test itself is untouched: it still runs V1 from the data state
and still reports to the owner if V1 holds.
