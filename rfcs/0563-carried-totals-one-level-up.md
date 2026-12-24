# RFC 0563. Deaths, births, exits and departures carry their totals one level above the cell

Status: accepted
Date: 2026-12-23
Design sections: 6.2, 6.5; `specs/pop/SPEC.md` (State components, Equations: ageing, mortality, fertility, Migration; System order; RNG; Invariants; Open questions); supersedes ADRs 0914, 0915 and 0928, amends ADRs 0916, 0918 and 0933
Release: 1.0, P4 (#1734; found under #1708 and #1698)
Research: [Small cells: per-cell carries from zero bias every total down](../docs/research/pop-carry-totals-2026-12-23.md)

## Summary

The integer kernel rounds each cell's monthly deaths (ADR 0914), exits (ADR 0918) and
departures (ADR 0928), and each (province, sex)'s births (ADR 0915), with a carry of its own
that starts at zero. A cell records its first event only once its cumulative expectation
reaches one half, so where most cells expect under one half a year, all of them record none and
every total over small cells errs down. On the CI pack Malta's 2000 crude death rate is 6.801 per
1000 in the kernel against 8.002 for the same year in `f64` (WPP 7.87 +/- 0.5), and a copy of
Malta shrunk to 10,780 persons records no deaths in year 1 (study, findings 2 and 3). The same
mechanism leaves 24 small places below WPP on the full pack (#1708) and Micronesia's departures
1.96% short (#1698).

This RFC carries each total one level up and shares it over the cells with ADR 0929's carried
split: deaths per country a month, births per (country, sex), exits per (country, age group, sex)
and departures per origin province. Each total then stays within one half person of its exact
flow from the start of a run, whatever the number and size of its cells, while its expected
flow has never exceeded its cap: always for deaths, births and departures, not always for exits
(finding 7). In
emulation every unscaled CI country's 2000 CDR lands within 0.025 per 1000 of `f64` (Malta 7.977,
finding 5). The code goes in a later PR. No golden moves: population, migration and settlement
are off in every golden run.

## Decisions

### D1. How are a month's deaths rounded?

Options:

- A. As now (ADR 0914): per cell, `min(N, max(0, round(N q + k)))`, the carry held to
  [-0.5, 0.5] and zero at the start. Malta 6.801 against 8.002 in `f64`; Malta/36 0.000
  against 6.154 (findings 2, 3).
- B. A with each cell's carry started at an equidistributed phase, `frac((i + 1) phi) - 0.5`.
  The mean bias goes (Malta 8.069), but at 10,000 persons the noise is about 1 per 1000:
  Malta/36 5.182 against 6.154, Luxembourg/100 10.291 against 8.818 (finding 4).
- C. A carried total per province, shared over its cells. A country of P provinces is held to
  P / 2 persons; not measured.
- D. A carried total per country, shared over its cells. Country c's cells, in province-major
  cell order, expect `e_i = N_i min(m_i / 12 + extra_{p,a}, 1)` on the month-start stock
  (`extra_{p,a}` disease's excess, B2); with `E = sum_i e_i`, `P` the country's persons and `R`
  the sum of its cells' death carries, the country dies `U = min(P, max(0, round(E + R)))`, `round` half
  away from zero, and `U` is shared over its cells by ADR 0929's carried split with weights
  `e_i / E`, each cell capped at its count, ties to the lowest index. A country with `E = 0`
  takes no deaths and keeps its carries.
- E. A carried total per (country, age group, sex). Finer, but in a country of 10,000 persons
  a group such as 5-9 of one sex expects well under one half death a year, so its total
  brings back the zero-start delay (inferred, not measured).
- F. Stochastic rounding per cell: rejected in RFC 0555 (D1, option C) for its noise and stream.

Recommendation: D. The country is the unit ADR 0898 measures and the unit of the Brass tables.
Its cumulative deaths stay within one half person of their exact expectation from the start of
a run, and neither the country's nor a cell's count binding can break that, because a month's
expected deaths never exceed the persons (finding 7). Each cell's carry stays within one person
of its weight's share of `R` while the targets below zero sum to more than -1 and no cell's count
binds in the split (ADR 0929); a binding cell passes its units to the others, and its carry and
theirs can then part by more (D5). In emulation deaths alone
bring Malta to 7.954 and, with D2 and D3, 7.977 against 8.002 (finding 5). A world total would
move deaths across countries. The emulation shared the total by largest remainder of the cells'
expectation plus carry, with the cell carries held to [-1, 1] and the total's carry kept apart;
the total follows the same rule there and here, and the split decided here is ADR 0929's so that
each cell's carry is its own exact remainder (D5).

Decision: D, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0934

### D2. How are a month's births rounded?

Options:

- A. As now (ADR 0915): per (province, sex), `max(0, round(B_p r_s + k))`, the carry held to
  [-0.5, 0.5] and zero at the start. A province expecting under one half a birth of a sex in a
  year records none.
- B. A with an equidistributed start, as D1 B.
- C. A carried total per (country, sex): `U_s = max(0, round(E_s + R_s))`,
  `E_s = sum_p B_p r_s` over the country's provinces and `R_s` the sum of their birth carries
  of sex s, shared over the provinces by the carried split with weights `B_p r_s / E_s`, no cap.
  Newborns enter age 0, education 0, as now. A country with `E_s = 0` takes none and keeps its
  carries.

Recommendation: C, for the reasons of D1. The emulation ran it (DB in finding 5): Malta's 2000
CDR as with deaths alone, 7.954. Births were not compared with `f64`, as the `f64` copy does not
sum them; the code PR's bound test covers them.

Decision: C, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0935

### D3. How are a month's exits to the next age group rounded?

Options:

- A. As now (ADR 0918): per cell, `min(N - D, max(0, round(N x / 12 + g)))`, the carry held to
  [-0.5, 0.5] and zero at the start.
- B. A with an equidistributed start, as D1 B.
- C. A carried total per (country, age group, sex) below the open group: `E = sum N_i x / 12`
  over its (province, education) cells on the month-start stock, `L` their persons less the
  month's deaths, `R` the sum of their age carries, `U = min(L, max(0, round(E + R)))`, shared
  over the cells by the carried split with weights `N_i x / (12 E)`, each capped at its count
  less its deaths. Band 10-14's movers at education 0 still enter 15-19 split across levels by
  largest remainder (ADR 0731). A group with `E = 0` moves nobody and keeps its carries.
- D. A carried total per country: exits of one group could be taken from another, so persons
  would age at the wrong rates.

Recommendation: C. Exits fix the age structure the death rates act on. In emulation they move
Malta/36 from 5.740 with deaths alone to 6.013 against 6.154, and Malta from 7.954 to 7.977
(finding 5). The bound of D1 holds for a group only while its expected exits have not exceeded
its persons less its deaths in any month since the start of the run. A month where they do
leaves the carry above one half, and a later month need not bring it back: 100 persons
expecting 5 exits with 99 deaths take 1 exit and keep a carry of 4; an age-0 group of 120
expecting 10 exits with 120 deaths keeps 10, and the next month, one newborn and no deaths,
takes 1 and keeps 9 + 1/12. Deaths and departures have no such history, as their expectation
never exceeds their cap.

Decision: C, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0936

### D4. How are a month's departures from an origin rounded?

Options:

- A. As now (ADR 0928): per (origin province, cell), the carry held to [-0.5, 0.5] and zero at
  the start. At a leave share of 0.002, 490 departures against 507.4 (-3.433%); on the full
  pack Micronesia -1.9558% and Greenland to Greenland -2.0389% (finding 6).
- B. A with an equidistributed start: +0.508% in the same case.
- C. A carried total per origin province: with `e = sum_c mu_move N_c (1 - s_oo)`, `S` the
  province's pre-tick persons and `R` the sum of its cells' departure carries, the origin
  departs `U = min(S, max(0, round(e + R)))`, shared over its cells by the carried split with
  weights `mu_move N_c (1 - s_oo) / e`, each capped at its count. The shares `R_c` are the rows
  of ADR 0930's table; ADR 0929 splits `U` against `e` over the destinations as now. An origin
  whose stay share is one departs nobody and keeps its carries, as now. In the emulation
  +0.035% (finding 6).
- D. A carried total per origin country, shared over its provinces and then their cells. Each
  country within one half person, but the provinces of a country share one total, so the split
  over provinces must run before the loop over origins; not measured.

Recommendation: C. Each origin's step stays independent of every other's: its totals, its
cells' shares and its stream of ADR 0930 (per tick and origin) need only its own state, so the
loop over origins can run in any order or in parallel with the same result. The bias falls from
up to one half person per cell (88 for a province of 176 cells) to one half per province. ADR
0929's `R`, the sum of the destination carries, is then the origin's departure gap, within one
half person, so each destination's cumulative flow is within `1 + 0.5 w_d` of its exact flow
while the targets below zero sum to more than -1.

A country of P provinces is still held only to P / 2 persons. Where 0.05% of a country's exact
departures over a run is under one half person (under 1,000 departures), RFC 0562's limit for
countries of at least 100,000 persons can fail on this rounding alone. Whether such a country
takes D or the limit is stated in persons is open (Follow-ups); this RFC changes no limit.

Decision: C, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0937

### D5. How are the carries held?

Options:

- A. Each member's carry (a cell's death, age and departure carry, a (province, sex)'s birth
  carry) is its exact cumulative flow less its integer cumulative flow, as ADR 0929's, not
  clamped. A total's carry is the sum of its members' and is not stored. `f64`, zero at the
  start of a run, in the snapshot where ADRs 0916 and 0933 put them, same layout; a decode
  refuses a carry that is not finite.
- B. As emulated: a stored carry per total, and member carries held to [-1, 1]. Two records of
  one remainder, which part whenever a clamp binds.
- C. Fixed-point carries: rejected in RFC 0555 (D3) and RFC 0562 (D6); a quantum a month of
  bias.

Recommendation: A. With the total's carry the sum of its members', no second record can
disagree with the first. RFC 0555 clamped each carry so that a refilled cell would not die for
persons it no longer held (its study, finding 7). Here the total's carry stays within
[-0.5, 0.5] even when a cell's count binds, while the total's expected flow has never exceeded
its cap (finding 7; D3 for exits). A cell's own carry orders which cell takes the next unit and
is not bounded where its cap binds: two cells of 100 persons expecting 10 exits each, with
deaths of 100 and 0, have caps 0 and 100, take 0 and 20, and keep carries of 10 and -10, the
total's 0. A decode range on each total's sum waits on #1729's bound for the
members.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0938

### D6. What must the code meet?

Options:

- A. The criteria below, fixed before the code is written, from the emulation and the
  existing limits.
- B. Existing limits only (ADR 0898, RFC 0562): they would not catch a split that meets
  WPP in Malta and misses `f64` elsewhere.

Recommendation: A. No existing limit is loosened.

1. ADR 0898 on the CI pack, limits unchanged (CDR within 0.5 per 1000 of WPP, e0 within 0.5
   years, bands 45-49 and 85-89 within 15 percent of mx): every country inside, Malta included
   (7.977 in emulation against 7.87).
2. Each CI country's 2000 CDR within 0.05 per 1000 of the same year in `f64` (emulation: Malta
   -0.025 the worst; the kernel as built -1.201). Years 2 and 3 are reported, not held
   (emulation: Malta -0.106 and -0.076, cause not traced).
3. The copies of Malta, Slovenia, Latvia, Cyprus and Luxembourg with every cell divided by 36
   and by 100 (3,569 to 65,469 persons): 2000 CDR within 0.5 per 1000 of `f64` (emulation:
   0.141 the worst; the kernel as built 6.154 short at Malta/36). Copies by 300 are reported.
4. Bounds, from a zero start, in unit tests on synthetic cells: each country's cumulative
   deaths, each (country, sex)'s births and each origin province's departures within one half
   person of their cumulative expectation, every month for 120 months, with 1,000 cells each
   expecting 0.001 a month among them; the same for each (country, age group, sex)'s exits
   whose expected exits never exceeded their persons less their deaths since the start, the
   largest carry reported for the others (D3's two cases among them); each member's
   `|k - R w| < 1` while the targets below zero sum to more than -1 and no member's cap binds,
   the largest value reported otherwise (#1729) and where a member's cap bound (D5's case).
5. The departure emulation of finding 6 at a leave share of 0.002: within one half person of
   the exact flow per province, so within 2 persons of its 4 provinces' total (emulation: 493
   against 492.8).
6. RFC 0562's CI-pack limits over 10 years at stand-ins, unchanged
   (`migration_rounding_meets_its_limits_on_the_ci_pack`): world departures within 0.001%,
   every country of at least 100,000 persons within 0.05%, every country pair of at least 1,000
   exact persons within 0.1%, world cross-border flows by sex and education within 0.05%.
7. Every flow conserved by cell; carries round-trip through the snapshot; state and journal
   hashes bit-identical across runs and at 1, 3 and all threads.
8. The full pack, owner-side after the code PR: ADR 0898 and RFC 0562's limits are measured
   and the result reported against them whatever it is; a country outside is named with its
   figures and an issue (ADR 0921). The Holy See is held by D7's nearest count.
9. Goldens: none move. A golden that moves is Antonio's to bless, never a side effect.

System 220's and 227's time a tick on the CI pack (release, one thread) are recorded before and
after, with no limit: speed is a later stage, and `carried_split` is quadratic in a country's
cells as built (finding 9).

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0939

### D7. How is the Holy See held to ADR 0898's CDR?

Options:

- A. As now (ADR 0921): held to 12.23 +/- 0.5 and reported outside by name. Its band, 8.16 to
  8.86 deaths on about 696 persons, holds no integer count, and its `f64` year is 12.74 (finding
  8, #1703), so no integer kernel meets it.
- B. Where a country's band holds no integer count of the year's deaths, it passes at the
  integer count next to the band on either side (the Holy See at 8 or 9); the limit unchanged
  elsewhere.
- C. The Holy See is left out of the CDR criterion, its e0 and band rates still held.

Recommendation: B, which keeps the limit at the resolution a count allows and changes nothing
for any country whose band holds an integer.

Decision: B as Antonio worded it, "Nearest whole number" (Antonio, 2026-12-23, 16:29Z, his
words as relayed by the coordinator): his decision under law 9, not the standing rule. Only the
one count nearest the band passes, not either side. With `W` WPP's CDR and `P` the year's mean
persons as ADR 0912 measures them, the band is `lo = (W - 0.5) P / 1000` to
`hi = (W + 0.5) P / 1000` deaths. If an integer lies in `[lo, hi]` the limit is unchanged.
Otherwise the integers `floor(lo)` and `ceil(hi)` bracket it, and the one nearer the band passes:
`floor(lo)` when `lo - floor(lo) < ceil(hi) - hi`, `ceil(hi)` when greater, both on an exact tie.
The Holy See: `lo` 8.16 and `hi` 8.86 at about 696 persons, so 9 passes (0.14 away against 0.16
for 8), and the 10 deaths of #1708's run still fail. Every other limit of ADR 0898 is unchanged,
and no golden is blessed by this.
Row: ADR 0940

## Spec changes

- `specs/pop/SPEC.md`, State components: the age, death, birth and departure carries are exact
  cumulative flow less integer, unclamped, their totals' sums in [-0.5, 0.5], an exit total's
  only while its expected exits never exceeded its cap since the start of the run (ADRs 0934 to
  0938).
- `specs/pop/SPEC.md`, Equations: ageing (ADR 0936), mortality (ADR 0934), fertility
  (ADR 0935), Migration's departures (ADR 0937).
- `specs/pop/SPEC.md`, System order: steps of systems 220 and 227 (ADRs 0934 to 0937).
- `specs/pop/SPEC.md`, RNG: the carried totals (ADRs 0934 to 0937).
- `specs/pop/SPEC.md`, Invariants: carried rounding by total (ADRs 0934 to 0938).
- `specs/pop/SPEC.md`, Open questions: question 1 records the small-cell bias and its closure.
- `specs/pop/SPEC.md`, Invariants: the nearest count for a band that holds no integer (ADR 0940).
- `spec/rows.toml`: ADRs 0934 to 0940; ADRs 0914, 0915 and 0928 superseded by D1, D2 and D4;
  ADR 0918 `status_by` D3; ADR 0916 `status_by` D5; ADR 0933 `status_by` D5; ADRs 0898 and 0921
  `status_by` D7.

## Tests

The code PR (to be filed: "pop: carried totals one level up for deaths, births, exits and
departures (RFC 0563)") lands D6's criteria 1 to 7 as tests, among them:

- `a_country_of_small_cells_records_its_expected_deaths`: 1,000 cells each expecting 0.001
  deaths a month record their expectation within one half person in every month.
- `a_country_of_small_provinces_has_its_expected_births_of_each_sex`.
- `each_age_group_exits_at_its_expectation`.
- `a_province_of_small_cells_records_its_expected_departures` and the emulation of finding 6.
- `the_carries_survive_a_snapshot` (a decode refuses a carry that is not finite) and
  `migration_hashes_agree_at_one_three_and_all_threads`, extended to system 220.
- `cdr_integer_against_float` (ignored, release, CI pack) for criteria 2 and 3.

The deaths, births and exits code goes on the life-table kernel of PR #1708 (ADRs 0917 to 0921
are not on main at 4b33d6a2); the departures change `migration.rs` on main.

Goldens: none move. Population, migration and settlement are off in every golden run: the world
builders start with no population (`pop: None`), only `with_population` and the
`section.population` switch (default off, `specs/SWITCHES.md`) set it, and neither the P2
fixture (`tests/golden.rs`), the P3 workbench nor the CI pack's golden calls them (read in the
code at 4b33d6a2).

## Follow-ups

- The code, before #1708 merges (to be filed).
- Departures of a country with few: an origin-country total (D4 D) or a limit in persons for
  countries whose 0.05% is under one half person (to be filed).
- #1729: the bound of the carried split where the targets below zero sum to -1 or less, now
  also for cells.
- #1726: under D1 a cell that dies out leaves no bound of its own on its country's deaths
  (finding 7); the measurement it asks for is D6's criterion 8.
- #1703: the Holy See's `f64` year above WPP; its cause stays open there.
