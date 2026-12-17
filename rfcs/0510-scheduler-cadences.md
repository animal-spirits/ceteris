# RFC 0510. The quarterly and annual econ steps run as Quarterly and Annual systems

Status: accepted
Date: 2026-12-17
Design sections: 4.3, 4.4, 6.1, 6.3, 7.4; specs/core, pop and money SPECs; ADRs 0353, 0383,
0666, 0694, 0781
Release: 1.0, P5a (#1485)
Research: none new; the evidence is the code at 97f6b40 (`ceteris_core::schedule`,
`ceteris_econ::systems::schedule`, `investment_rule`, `pop`), spec 4.3 and 4.4, RFC 0469 D2 and
RFC 0477 D7

## Summary

Spec 4.3 runs enterprise investment quarterly and cohort ageing annually, and core's scheduler
has `Cadence::Quarterly` (`tick % 3 == 2`) and `Cadence::Annual { month }` (`tick % 12 ==
month`) for them. Every econ system is monthly, so ADR 0781 parked the two variants with this
issue as their wiring: only the P0 toy reaches them. The two steps exist inside monthly systems
today. The 7.4 order rule refreshes at the end of system 234 when its month counter, counted
from the tick-0 switch, reaches a quarter (ADR 0694), which is ticks 2, 5, 8 and so on. Ageing
and education progression run at the start of system 220 on the ageing tick, ticks 0, 12, 24 and
so on. This RFC moves each into a system of its own with the cadence spec 4.3 gives it, on the
same ticks and at the same place in the tick, so no state, journal or golden moves.

## Decisions

### D1. Where does the order rule's quarterly refresh run?

Evidence: `OrderRule::step` adds the tick to the quarter's sums, counts the month and, when the
count is a multiple of three, refreshes the orders, all inside system 234 (ADR 0694). Module
switches are refused after tick 0 (`edit.rs`), and `State::step` runs tick 0 first, so the count
after system 234 of tick t is t + 1 and the refresh falls on `tick % 3 == 2`, exactly
`Cadence::Quarterly`. RFC 0477 D7 states the same refresh as "at tick 3, from the means of ticks
0 to 2", which is the end of tick 2. The refresh reads the quarter's sums and each area's
expected inflation, set at T4 and not changed by system 234's draws. System 234 is the last
system before 210, which only asserts. Money's block is 230 to 249; 230 and 232 to 242 are
assigned and 231 is never reused (ADR 0383), so 243 is the first free ID. An ID is a hash domain
that changes only by RFC (ADR 0383).

Options:

- A. A system 243 `investment_order`, `Cadence::Quarterly`, scheduled right after 234: it reads
  each country's area expected inflation and calls `OrderRule::refresh`. System 234 keeps the
  quarter's sums and the month counter, which the snapshot keeps and its decode checks against
  the refreshes; the refresh asserts the counter is a whole quarter past the last refresh. The
  observation of system 234 no longer carries inflation. Amends ADR 0694's trigger: the refresh
  is the scheduler's quarter, not the counter.
- B. Keep the refresh inside 234 on its counter and keep `Cadence::Quarterly` parked: ADR 0353's
  wire-or-park leaves a scheduler variant that spec 4.3's first quarterly process does not use,
  and a second representation of "quarter" (the counter) does the scheduler's job.
- C. Delete `Cadence::Quarterly` and amend spec 4.3: the toy's entry and exit (`toy.rs`) and
  core's `cadences` and `systems_run_in_declared_order` tests use it, so the P0 fixture would need
  its own cadence, and spec 4.3's quarterly processes (investment, entry and exit, bond issuance)
  would each count months by hand.

Recommendation: A. The refresh fires on the same ticks after the same reads, so the run is bit
for bit what it was, and the quarter is now stated once, by the scheduler that spec 4.3 and the
core SPEC define for it. The counter stays as the snapshot's check of the rule's phase and as the
refresh's loud failure if a rule were ever switched on off the quarter. Rejected: C, since the
toy fixture and the core cadence tests need the variant; B, since it leaves a parked core service
whose user exists.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-17 (#1485).
Row: ADR 0790

### D2. Where do ageing and education progression run?

Evidence: `Demography::step_with` ages the cohorts and progresses education on the ageing tick
(`tick % 12 == 0`, `Cohorts::is_ageing_tick`, the cohort tick count and never a date, ADR 0241),
then applies mortality and fertility; system 220 calls it after counting each province's
persons and before checking the change against births less deaths. Ageing and progression move
persons between cells of one province only, so the province totals system 220 counts are the
same before or after them; disease's excess hazard reads prevalence and coverage, not the
cohorts; system 209 before it does not touch the cohorts. RFC 0469 D2 (ADR 0666) recorded the
four population systems as built and rejected a split into the SPEC's ten, because the split
changes no result and a separate assert would recount flows. The SPEC's original reservation
was 220 age, 221 mortality, 222 fertility, 223 education, 224 disease; 221 to 224, 226 and 228
stay reserved. Migration's yearly step, the reset of the admission year, is a candidate too, but
system 227 still needs the month of the year for the cumulative cap (`Account::room`), so moving
the reset leaves the month test inside a monthly system.

Options:

- A. A system 223 `ageing`, `Cadence::Annual { month: 0 }`, scheduled right before 220:
  `Demography::year` ages the cohorts and then progresses education. System 220 keeps mortality,
  fertility, the disease step and its check (`Demography::month_with`). `Demography::step` and
  `step_with` stay as the kernel's composition of the two, so kernel tests read as before.
  223 is the reserved ID whose original content (education) moves into the new system; 221, 222
  and 224 keep their reserved meanings, which stay inside 220. Amends ADR 0666: population runs
  five systems.
- B. As A at 221: the ID's reserved meaning (mortality) stays in 220, so the reservation would
  mislead.
- C. Keep ageing inside 220 (ADR 0666 as is) and keep `Cadence::Annual` parked.
- D. Delete `Cadence::Annual` and amend spec 4.3: the toy's census and core's `cadences` test use
  it, and spec 4.3's annual processes (cohort ageing, rate updates, catch-up, climate, elections,
  census, harvests) would each test the month by hand.

Recommendation: A. RFC 0469's reason, that the split changes no result, holds here too and is
now the reason it is safe, not a reason against it: ADR 0353's wire-or-park asks that a parked
service get its user or go, and spec 4.3 names cohort ageing as an annual process, so the
scheduler, not a month test inside a monthly system, should run it. The split adds no assert
and recounts nothing: 220 keeps the only population check of the demography flows. Ageing is
also the first annual step of the tick, and the better fit than migration's reset for the
reason in the evidence. Rejected: D, since the toy fixture and the core cadence tests need the
variant; C, for the reasons of D1's B.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-17 (#1485).
Row: ADR 0791

## Spec changes

- 4.3: a paragraph on the as-built quarterly and annual systems (D1, D2).
- specs/econ/SPEC.md, System order: 223 first among the population systems, 243 after 234
  (D1, D2).
- specs/core/SPEC.md, Scheduler: the two variants are reached by systems 243 and 223; no longer
  parked (D1, D2; ADR 0781's parked core services keep none of the cadences).
- specs/money/SPEC.md, System order: row 243 (D1); the 7.4 order rule paragraph names the
  refresh's system.
- specs/pop/SPEC.md, System order: five systems, row 223, 220's steps (D2).
- docs/odd.md, the system list: 223 and 243 (D1, D2).
- RFC 0507's status list: the cadences are wired (#1485).

## Tests

- `the_schedule_runs_quarterly_and_annual_systems_on_their_months`: 243 is quarterly right after
  234 and fires at ticks 2, 5, 8 to 35; 223 is annual in month 0 right after 209 and before 220
  and fires at ticks 0, 12, 24; every other econ system is monthly; with the rule on, the run
  has refreshed once per quarter's end passed; with population on, tick 0's cohorts equal
  `Demography::step` at tick 0.
- `refresh_off_the_quarter_panics`: a refresh after two months panics.
- `investment_rule_switches_on_over_capital_and_resumes_mid_quarter` (unchanged): ten refreshes
  in 30 ticks, resumed bit for bit from a mid-quarter snapshot.
- The state hash at every tick of 40, with the order rule on and with the toy population on, is
  unchanged from 97f6b40 at 1, 4 and 8 threads; the goldens of core and econ are unchanged.
