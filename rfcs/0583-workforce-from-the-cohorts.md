# RFC 0583. The workforce follows the cohorts

Status: accepted
Date: 2026-12-24
Design sections: 4.4, 6.3, 8.6, 8.7, 9.2; pop SPEC (Labour force and heads); money SPEC (system 230)
Release: 1.0, P4 (#1293)

## Summary

Births, deaths, ageing, schooling and migration changed the cohorts and nothing else: the labour
market, demand per person and transfers read the pack's people of 2000 in every month of a run. This
RFC reads each pop's labour force and heads off the cohorts at the start of every month.

## Decisions

### D1. What does a pop's labour force follow?

Options:

- A. The pack's labour force of the pop times its persons aged 15 to 64 now over those when the
  section went on. Each pop keeps its participation rate of 2000. Ageing out of work, longer schooling
  and migration then change the workforce as they happen.
- B. Participation by age and sex, from ILOSTAT. It would also carry the shift of a workforce towards
  its fifties. The pack has one rate a country, so this needs a new table first.
- C. A growth rate for each country's labour force from data, whatever the cohorts do.

Recommendation: A. It uses the rate the pack's labour force was built from, and it starts at the
pack's numbers bit for bit. B can replace the ratio later without a change to what reads it.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1004

### D2. What do a pop's heads follow, and who reads them?

The cohorts hold every child at the lowest level, though children live in the households of all levels.

Options:

- A. A pop's heads move with its adults, and a province's pops are then scaled so that all its heads
  move with its persons. Spending per person, transfers, the rebate and one-off payments by head read
  them. Shares in profits stay with the owners of 2000: people who move do not bring firms along.
- B. A pop's heads are the cohorts at its level. Every birth would then make the least educated pop
  larger and poorer per head.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1005

### D3. What is potential output when the workforce changes?

The central banks read output over potential, value added at every enterprise's natural-rate employment
`L0` (ADR 0686). With `L0` fixed, a country whose workforce grows 2% a year would seem to overheat more
every year.

Options:

- A. `L0` moves with its province's labour supply over the pack's.
- B. `L0` stays, and the gap is measured against a trend.

Recommendation: A, the same definition at the workforce there is.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1006 (amends ADR 0686)

## What a larger workforce does

With its capital fixed, a country with a tenth more people employs 6.7% more, makes 3.5% more and pays 5.8%
less after two years (the fixture test `more_people_make_more_at_a_lower_wage`). That is the short run
of the textbook, where the wage falls by capital's share over the elasticity of substitution for each
percent of labour. With `section.capital` on, investment can answer.

On the CI pack two years of population move labour forces between -1.2% and +4.7%. In the quarter of
countries whose labour force grows most, wages are lower and output higher than without population.
In some countries where the labour force shrinks, output still rises, because the young who enter work
have more schooling than the old who leave.

## Tests, fixed before the code

1. The first month has the pack's people bit for bit; a hand-worked province gains tertiary workers and
   loses its old, and an emptied one keeps a token of labour.
2. On the CI pack each country's labour force moves with its persons of working age within one
   percentage point over two years.
3. More people make more at a lower wage. The numbers survive a snapshot.

## Not covered

Mortality still holds its level of 2000 whatever income does (#1783). The disease section's labour loss
is not applied yet (#731). #1708 moves the cohorts to 22 age groups, so `WORKING_BANDS` becomes `4..14`
when the two meet.

## Spec changes

- Section 4.4; pop SPEC (Run switch, Labour force and heads, System order); money SPEC, potential.
- `specs/COUPLINGS.md`: rows 22 and 23. `specs/SWITCHES.md`: population and migration.
