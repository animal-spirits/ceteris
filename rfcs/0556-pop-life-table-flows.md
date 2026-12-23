# RFC 0556. The population kernel dies at life-table rates, ages every month and holds infants apart

Status: accepted
Date: 2026-12-23
Design sections: 6.1, 6.2; `specs/pop/SPEC.md` (State components, Pack tables, Bounds, Ageing, Mortality, Invariants); amends ADRs 0722 and 0723
Release: 1.0, P4 (#1695, #1671)
Research: [The population kernel's band rates, ageing and infants against WPP 2000](../docs/research/pop-life-table-flows-2026-12-23.md)

## Summary

On the full pack, ADR 0898's CDR criterion put 113 of 224 countries outside under RFC 0554's
measure. Measured owner-side (study), three parts of the kernel cause it besides the rounding
RFC 0555 fixed: the yearly ageing step on the January tick (#1671), band risks taken as the
constant hazard of the life table's five-year survival where WPP's rates are deaths over
person-years, and an under-5 band that cannot hold the infants of a growing population, whose
deaths WPP counts by single year of age. A float copy of the kernel's year with life-table
rates, life-table exit rates every month and an age-0 group leaves 1 country outside (the Holy
See, 0.51 per 1000) and 3 without a score until their infant rows are combined (study, findings
6 and 8). This RFC adopts that design. The criterion's limits do not change.

## Decisions

### D1. At what rate does each age group die?

Options:

- A. As now: the Brass monthly risk spread from the five-year survival, a constant hazard
  `h = -ln(l_{x+5} / l_x) / 5`, the open band `1 - exp(-1 / (12 e100))` (ADR 0723). Loses deaths
  where mortality falls steeply within a band (Niger 0.54 per 1000, study finding 3).
- B. The life table's occurrence-exposure rate `m = d / L`: each cell's annual rate is its Brass
  hazard times the national 2000 table's `m / h` for that age group and sex, so the education
  levels of ADRs 0895 and 0896 keep their gaps; the month's expected deaths are `N m / 12` on
  the month-start stock; the open band's `m` is `1 / e100`. The factor is pack data, computed by
  the builder from the national WPP 2000 table (not the education-adjusted standard above 15)
  and stored in `econ_mortality` by country, sex and group; where `m` is zero (equal
  survivorship at both edges) the factor is 1 and deaths are zero.
- C. B with the exponential conversion `1 - exp(-m / 12)`: misses a stationary table's CDR by
  3e-3 (study finding 7).

Recommendation: B, because `m` is the rate WPP's deaths are counted at, it reproduces a
stationary life table exactly together with D2, and it keeps the Brass structure and its
education gaps; A is the measured loss and C an approximation of B. The factor `m / h` is held
at its 2000 value as alpha moves: a marked shortcut, reviewed when alpha responds (P7).

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0917

### D2. How do persons move to the next age group?

Options:

- A. As now: a fifth of each band once a year on the January tick, with a residue (ADR 0722's
  kernel, #1671). Moves the CDR most of all, in both directions (study finding 1).
- B. Every month, each age group except the open one leaves for the next at the life table's
  exit rate `l_{x+n} / L_x` a year, a twelfth on the month-start stock, at the same time as its
  deaths, in system 220 every month; `L_x = d_x / m_x`, or `n l_x` where `m_x` is zero. The exit
  rates are pack data from the national table, beside D1's factors. Band 10-14's exits are split
  across levels on entry to 15-19 every month (ADRs 0730, 0731). Each cell's ageing remainder is
  carried as RFC 0555 carries deaths (`f64`, clamped to [-0.5, 0.5], floored at zero, held to
  the cell's count less its deaths), replacing the `u8` age residue.
- C. Every month at a fixed `1 / (12 n)`: 26 countries outside (study finding 1).
- D. Every month at the density at the group's upper edge from the actual counts: as close as
  B on the aged countries (22 outside without D1 and D3), but couples neighbouring cells and is
  noisy where a group is small or empty.

Recommendation: B, because with D1 it is the life table's own flow, exact for a stationary
population (study finding 7), and it needs no neighbouring cell; A and C are measured to bias
the CDR and D adds coupling for no measured gain. Education progression stays yearly on the
January tick (ADRs 0730, 0731).

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0918

### D3. Are infants held apart?

Options:

- A. As now: one under-5 group. Cannot reproduce WPP's under-5 deaths in a growing or
  shrinking population (study finding 4); with D1 and D2, 2 low countries remain.
- B. The kernel has 22 age groups: 0, 1 to 4, 5 to 9, ..., 95 to 99, 100 and over. Age 0 dies
  at WPP's `m_0` and leaves at `l_1 / L_0`; ages 1 to 4 die at `m_{1-4}` and leave at
  `l_5 / L_{1-4}`; newborns join age 0, education 0. The pack tables keep WPP's 21 five-year
  bands (ADR 0722); at the start of a run each country's age-0 target by sex is its 2000 births
  times `L_0` times the sex's share (105 to 100), capped at its band-0 persons of that sex, and
  is apportioned over its provinces in proportion to their band-0 persons of that sex by largest
  remainder (ties to the lowest province index), each province's share taken from its band-0
  cells and held to their count; ages 1 to 4 keep the rest. `econ_mortality` gains each country's `m_0`, `l_1`, `L_0`, `m_{1-4}` and `L_{1-4}` by
  sex, and its 2000 births.
- C. B with age 0 started at the stationary share `L_0 : L_{1-4}`: 1 low country remains (study
  finding 6).
- D. Single years of age throughout: 101 groups, five times the cells, against a measured
  residual above age 5 of at most 0.13 per 1000.

Recommendation: B, because the abridged life table's own split (0, 1 to 4) carries nearly all
the within-band heterogeneity WPP's single-age projection resolves, and the births start is
measured better than the stationary one; D costs five times the state for no measured gain.
The cells grow from 771,792 to 808,544 at 4,594 provinces.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0919

### D4. What infant rows does a country that WPP splits take?

Options:

- A. Its parts' rows combined as `country_tables` combines the tables (ADR 0913): each value
  weighted by the part's WPP 2000 persons of that sex, births summed.
- B. The World's rows.

Recommendation: A, because it is the same entity the pack and ADR 0913 already model.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0920

### D5. What does the criterion report for a country outside it?

Options:

- A. The limits stay (ADR 0898); a country outside after this RFC is reported by name with its
  measured figures and an issue; the Holy See's 0.51 per 1000 (697 persons, a population kept
  by adult arrivals) is expected outside.
- B. Exempt countries below a size.

Recommendation: A, because a pass criterion fixed in advance is not changed after seeing
results; the Holy See's cause is inferred, not measured, and stays an open issue.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0921

## Pass criterion

Unchanged: ADR 0898, measured as ADRs 0912 and 0913 say. Expected from the float copy before the
code lands: every country with a score inside except the Holy See; the full pack is measured
again owner-side after the code PR, and the result is reported against these limits whatever it
is.

## Spec changes

- `specs/pop/SPEC.md`, State components: 22 age groups in the kernel, the age carry replaces the
  age residue (ADRs 0918, 0919).
- `specs/pop/SPEC.md`, Pack tables: `econ_mortality`'s infant rows and births (ADRs 0919, 0920).
- `specs/pop/SPEC.md`, Bounds: 808,544 cells (ADR 0919).
- `specs/pop/SPEC.md`, Ageing and Mortality: the monthly exit and the life-table rate, the
  zero-mortality rule and the age-0 start apportioned over provinces (ADRs 0917 to 0919);
- `specs/pop/SPEC.md`, System order: ageing moves from 223 (annual) into 220 (every month);
  Invariants: the yearly-ageing row becomes a monthly one (ADR 0918); the carried-rounding invariant's bound stated for totals from the start of a run
  (review of #1701).
- `spec/rows.toml`: the five rows; ADR 0722 `status_by` RFC 0556 D3, ADR 0723 `status_by` RFC
  0556 D1.

## Tests

- The kernel's year on a synthetic stationary life table reproduces its CDR within 1e-9
  relative, with exits at a fixed fifth failing it (the float copy's test,
  `the_life_table_year_keeps_a_stationary_population`, ported to the kernel).
- Every flow is conserved by cell with 22 groups (`every_flow_is_conserved_by_cohort_cell`).
- A newborn reaches ages 1 to 4 within its first year at the expected share, and the band-0
  split at the start of a run gives age 0 the year's births times `L_0`, capped.
- A `PARTS` country's infant rows are its parts' combined (`a_split_country_is_held_to_its_parts_combined`
  extended).
- Snapshots round-trip the 22 groups and the age carry; state and journal hashes are
  bit-identical across runs and thread counts.
- Owner-side: `every_country_with_its_own_wpp_rows_meets_the_criterion` on the full pack.

## Follow-ups

- #1671 (January ageing) is closed by D2 once the code lands.
- The Holy See's 0.51 per 1000 (#1703).
- The code PR: kernel, pack builder columns, loader split, snapshot, goldens reported (population
  is off in every golden run today).
