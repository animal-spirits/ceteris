# RFC 0566. Carried totals land on the right ages: deaths split by age group first, carries started spread

Status: accepted
Date: 2026-12-24
Design sections: 6.2, 6.5; `specs/pop/SPEC.md` (State components, Equations: carried totals, mortality; Migration; System order; Invariants); amends ADRs 0916, 0933 to 0935, 0937 and 0938
Release: 1.0, P4 (#1756; found under #1743)
Research: [A country's deaths on the right ages](../docs/research/carried-split-ages-2026-12-24.md)

## Summary

RFC 0563 rounds a month's deaths once per country and shares them over the country's cells. The
total is right within one half person, but every cell's carry starts at zero, so for years the
leftover units go to the cells with the largest residuals, which are the large, old cells. Malta
records 27 of 139 expected deaths at ages 15 to 49 in 2000 and 127 too many at 70 to 89 (study,
finding 1). The population left is too young and the crude death rate drifts below the same run in
`f64` in years 2 and 3 (finding 3), which RFC 0563 saw and did not trace. Departures have the same
fault inside each province (finding 7).

This RFC splits a country's deaths over (age group, sex) before cells (D1), and starts the
carries of deaths and departures spread evenly over [-0.5, 0.5] with a zero sum in each group,
instead of at zero (D2). Exits and births are frequent enough that their start does not show, and
keep it. On the CI pack, that puts every age range within 3
persons of its expected deaths over five years, small provinces within 45 where they were 205
short, and Malta's crude death rate within 0.002 per 1000 of `f64` in each of the five years
(finding 5). The code goes on the kernel of PR #1708 before it merges. No golden moves:
population, migration and settlement are off in every golden run.

## Decisions

### D1. Over what is a country's monthly death total split?

Options:

- A. As now (ADR 0934): over its cells in one step. Up to 266 deaths on the wrong age range
  in five years (Slovenia; finding 5).
- B. Over its 44 (age group, sex) groups, then each group's deaths over its cells. Country total
  `U` as in ADR 0934. Group g, in (age group, sex) order, has `E_g` the sum of its cells' `e_i`,
  `R_g` the sum of their death carries and a cap the sum of their counts; the groups take `U_g`, the
  carried split of `U` with exact total `E`, weights `E_g / E`, carries `R_g` and those caps. Then
  each group with `E_g > 0` shares `U_g` over its cells by the carried split with exact total `E_g`,
  weights `e_i / E_g`, the cells' own carries and caps their counts. Ties go to the lowest index in
  both steps. `R_g` is not stored: it is the sum of the group's cell carries.
- C. A total of its own per (country, age group, sex), rounded alone: RFC 0563's D1 option E. The
  country's deaths are then the sum of 44 roundings, off by up to 22, and a small country's young
  groups are back to waiting for one half.

Recommendation: B. It keeps ADR 0934's country total to the unit, and holds each age group to
about one person of its expected deaths because there are 44 members to share over, not thousands
(finding 5, variants C and D: at most 3 persons on a range of 8 to 10 groups). A cell's carry
keeps its meaning, exact less integer cumulative deaths, so ADR 0938 and the snapshot are
unchanged. Education is left to the second step: its levels differ in rate by the Brass gaps, and
no output reads deaths by education.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0955

### D2. Where does a carry start?

Options:

- A. At zero (ADRs 0916, 0933, 0938). With D1's split the ages are right but the smaller half of
  Slovenia's provinces is 270 deaths short in five years, Malta's 148 of 2,932 (finding 5,
  variant C). A province's departures at a leaving rate of 0.0002 fall 387 too many of
  2,532 on ages 15 to 49 in Slovenia (finding 7).
- B. Spread, for deaths and departures. At the start of a run each group starts its members' carries at
  `(rank + 0.5) / m - 0.5`, `m` the group's members that hold someone and `rank` a member's place
  among them by its phase `frac((j + 1) a1 + (g + 1) a2)`, `j` from 0 its place among those `m` in
  the group's order, `g` from 0 the group's index, `a1 = 0.7548776662466927`, `a2 = 0.5698402909980533` (the reciprocal and the
  squared reciprocal of the real root of `x^3 = x + 1`), ties to the lower `j`. The carries are the
  `m` midpoints of [-0.5, 0.5], so they sum to zero up to rounding. Other members start at zero. Groups:
  - deaths: the cells of a (country, age group, sex), `g` the (age group, sex) within the
    country;
  - departures: the cells of an origin province, `g` the province.
- C. B for exits (per country, age group, sex) and births (per country, sex) too. The first draft of
  this RFC took it, held to exits no worse than from zero. The code failed that in all six
  countries: the gap of the smaller half of the provinces went from 17 to 32 of 283,784 exits in
  Slovenia, and births moved by under 7 either way (finding 8).
- D. Spread by random draws. The same mean, with noise of order `m^(-1/2)` in place of
  `log(m) / m`, and a stream to key.
- E. From a run-in: step the flows for some years and keep the carries. The carries are then those
  of the kernel itself, but the run-in has to hold the stock still while its people age and die,
  and its length sets the start.

Recommendation: B. Residuals that have forgotten their start are spread evenly over an interval
of length one (finding 2), so B starts a run where A would take years to arrive. A cell
of 1,000 loses 17 people a month to the next age group but may wait years for a death, so exits
and births reach that state within months from zero, and C buys nothing. The sum is
zero, so every total keeps RFC 0563's bound of one half person from the first month. It takes
no draw and depends only on the start counts, so it is the same at any thread count.
Departures keep their one-step split: an origin's 44 groups are themselves small, and two steps
leave the fault in place (finding 7).

In every carried total of ADRs 0934 to 0937 a member expecting nothing has cap zero: it takes nothing
and keeps its carry. D1 needs that for an age group nobody is in, and births had no guard: a
province whose women have left with a positive carry could still be given a newborn.

The destination, admission and settlement carries (ADRs 0929, 0931, 0932) keep their zero start
until they are measured (Follow-ups).

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0956

### D3. What must the code meet?

Options:

- A. The criteria below, fixed before the code is written, on top of ADR 0939's, none of which is
  loosened.
- B. ADR 0939's alone: the kernel as built passes them with a fifth of Malta's deaths under 50
  recorded.

Recommendation: A. Gaps are recorded less expected, the expectation taken on the kernel's own
month-start stocks and summed over the months.

1. Ages: on the CI pack, for Malta, Slovenia, Latvia, Cyprus, Luxembourg and Ireland, and for the
   first five's copies with every cell divided by 36 and by 100, the deaths at 0-14, 15-49, 50-69,
   70-89 and 90+ within 5 persons of expected after each of years 1 to 5 (measured: 3 the worst).
2. Provinces: in the six countries unscaled, the deaths of the smaller half of the provinces within
   the square root of their expected number after five years, the standard deviation a Poisson
   count of the same mean would have (measured: Slovenia 45 against 118, Malta 15 against 54; the
   zero start fails both). The copies are reported.
3. Level: in each of years 1 to 5 the crude death rate within 0.02 per 1000 of the same run in
   `f64`, or within two deaths where two deaths are more (measured: 0.002 the worst unscaled).
4. Departures: every cell of Slovenia and of Malta leaving at 0.002 and at 0.0002 a month, refilled
   monthly: over one year, the sum of the five age ranges' absolute gaps at most half of the zero
   start's (measured, Slovenia: 151 against 409 and 127 against 791), and every origin within one
   half person of its exact flow.
5. Unit tests on synthetic cells: every (country, age group, sex)'s cumulative deaths within one
   and a half persons of expected every month for 120 months in a country of 1,056 cells expecting
   0.001 or 0.002 a month; each group's start carries sum to zero within 1e-12 a member and are the
   midpoints; a province without mothers
   bears nobody.
6. ADR 0939's criteria 2 to 7 and 9 pass unchanged, RFC 0562's ten-year limits among them.
7. The full pack, owner-side, with ADR 0939's criterion 8: criterion 1's age ranges are reported for
   every country.

System 220's time a month on the CI pack is recorded before and after, with no limit.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0957

## Spec changes

- `specs/pop/SPEC.md`, State components: the start of the death and departure carries
  (ADR 0956).
- `specs/pop/SPEC.md`, Equations: carried totals (ADRs 0955, 0956), mortality (ADR 0955).
- `specs/pop/SPEC.md`, System order: system 220 (ADR 0955).
- `specs/pop/SPEC.md`, Invariants: deaths by age group (ADRs 0955 to 0957).
- `spec/rows.toml`: ADRs 0955 to 0957; ADR 0934 `status_by` D1; ADRs 0916, 0933, 0935, 0937
  and 0938 `status_by` D2.

## Follow-ups

- The code, on the kernel branch of #1708: #1756.
- The destination, admission and settlement carries' start, measured the same way (#1759).
