# RFC 0469. Section 4.4 and the population SPEC record the population schedule as built

Status: accepted
Date: 2026-12-12
Design sections: 4.4, 4.6; population SPEC (Status, State, Equations, System order, Invariants); econ SPEC (System order); ADRs 0031, 0032
Release: 1.0, P4 (records; no kernel change)
Research: spec audit of 2026-12-11 (#1243, tracker #1253)

## Summary

The spec audit of 2026-12-11 found that section 4.4, the population SPEC and the econ SPEC describe
a population schedule the code does not run. Section 4.4 puts demography before the labour market
and migration after politics; the schedule runs demography, sector switching, migration and
settlement after E4's payouts and before monetary policy, FX, fiscal and investment. The population
SPEC reserves ten systems, 220 to 229, with 229 as a population assert; the code runs four, with 229
as settlement and the conservation checks inside the systems that move persons. The econ SPEC says
systems 201 to 210 run "in this order", though eleven systems now run between 209 and 210. Two
lines are plain corrections: the population SPEC says nothing in it is built, and its age residue
row describes a monthly `u16` residue the SPEC's own yearly ageing equation and the code do not use.
This RFC records the order and the system ids, and corrects the rest.

## Decisions

### D1. Where do the population systems run in the monthly tick?

Section 4.4 orders: 3 demography, 4 labour market, 5 to 8 production, demand, markets and trade,
9 finance, 10 fiscal, 11 investment, 12 politics, 13 diplomacy, 14 migration. The schedule
(`systems::schedule`, `docs/odd.md` section 3) runs 201 to 209 (T1 deliver to E4 distribute), then
220 demography, 225 wage grid and sector switching, 227 migration and admissions, 229 settlement,
then 230 monetary, 231 FX, 232 fiscal, 233 energy policy, 234 investment, and 210 assert last.

Options:

- A. Section 4.4 follows the schedule: demography after the tick's payouts (E4), then sector
  switching and migration on this tick's wages, then finance, fiscal and investment. Politics and
  diplomacy, not built, keep their places after investment; an RFC that builds them places them
  against what they read.
- B. Move demography before the labour market and migration after fiscal, as 4.4 has it.

Recommendation: A. As built, demography reads only its stored parameters (Brass, fertility, the
`Progression` ratios) and disease's excess hazard, and migration reads the province wages E1
sets; the labour market reads its supply from the pack inputs, not the cohorts (#1293). So A
puts no input in a worse place than B. Once the population SPEC's feedbacks are wired, demography
at the end of tick t reads the incomes E4 has just settled and the labour market of tick t + 1
sees the population it leaves, as 4.4's placement before t + 1's labour market would give; the
one difference is that tick t + 1's interventions apply after it, not before. The wage grid
(225) runs before migration (227) as built; migration does not read the grid. B changes every
hash with population on and moves no input a system reads into a better place.

Amended 2026-12-12 (#1290): the recommendation had described the SPEC's intended inputs as built
and a migration dependency on system 225 that the code does not have. The decision is unchanged.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-12.
Row: ADR 0665

### D2. Which population systems exist, and where are the population checks?

The population SPEC reserves 220 age, 221 mortality, 222 fertility, 223 education, 224 disease,
225 sector switch, 226 internal migration, 227 international admissions, 228 households and
229 population assert. The code runs 220 demography (ageing and education on the yearly ageing tick,
then mortality with disease's excess hazard, fertility, then the disease step), 225 wage grid (the
province wage split over sectors and skills, then sector switching), 227 migration (internal moves,
then capped international admissions) and 229 settlement. Households are a function of the cohorts
(`Headship::households`), with no system of their own. Demography and migration each compare every province's change with its own flows (#1244), and
`end_tick` reports the first breach.

Options:

- A. Record the four systems as built. Ids 221 to 224, 226 and 228 stay reserved for population;
  229 is settlement. The population checks run in 220 and 227, which own the flows they compare,
  and fail the tick at `end_tick`; there is no population assert system.
- B. Split into the ten systems the SPEC lists, with a separate assert at 229 and settlement moved.

Recommendation: A. The split runs the same steps in the same order, so it changes no result; a
separate assert would have to recompute flows the moving systems already count. Settlement keeps
the id its snapshots and tests use.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-12.
Row: ADR 0666

## Corrections

- Population SPEC, Status: Branches A to D are built behind their switches; the line now says so.
- Population SPEC, State, Age residue: `u8` persons (0..4) carried per cell, the remainder of
  `(N_c + r_c) / 5` at the last yearly ageing step, as `Cohorts::age` and the SPEC's own yearly
  ageing equation, which now states that transfer.
- Population SPEC, Invariants: "checked at 229" pointed at settlement; the checks are at 220 and
  227. Conservation keeps RFC 0032's statement, per cell and in aggregate, which #1244's edit had
  narrowed to per province; the run checks it per province, and a test checks it per cell for
  every flow (#1290). No negative cell holds by construction (every outflow is at most its
  cell's count), with `u64` arithmetic panicking in debug builds and tests.
- Econ SPEC, System order: 201 to 209 in order, then the population, money, fiscal and capital
  systems, then 210 last.
