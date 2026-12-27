# RFC 0564. A split country's table is the life table of its parts' combined rates

Status: accepted
Date: 2026-12-23
Design sections: 6.2; `specs/pop/SPEC.md` (Inputs: `econ_mortality.arrow`; Equations: ageing; Tests); amends ADRs 0913 and 0920
Release: 1.0, P4 (#1735; found under #1708)
Research: none; the evidence is in this RFC (the Mac diagnostic of #1735 and the sources cited)

## Summary

A pack country of 1 January 2000 that WPP splits (`PARTS`: YUG from SRB and MNE, SDN from SDN
and SSD, ANT from CUW and SXM) takes a table built from its parts' WPP 2000 tables
(`country_tables`; ADR 0913 for the comparator, ADR 0920 for the rows of ages 0 and 1). l and e
are averaged by each part's persons of the sex, m by its persons of the sex and band, and the
rows of ages 0 and 1 by the persons of the sex. The result is not one life table. Its e0 is not
the e0 its own l and m imply, `sum_b (l_b - l_{b+1}) / m_b + l_100 e_100`. The kernel's e0
follows from l and m (ADR 0923), so the criterion of ADR 0898 compares the kernel with an e0 it
cannot reach.

The Mac diagnostic `parts_e0_of_the_combined_tables` (full pack, 2026-12-23, branch
`claude/1708-cdr-diag` at 658fbeca, #1735) measured the gap, table e0 against implied e0:

| Country | Sex 0 | Sex 1 |
| --- | --- | --- |
| SDN (SDN and SSD) | 54.901 against 54.389, -0.511 | 59.086 against 57.820, -1.266 |
| YUG (SRB and MNE) | -0.024 | -0.070 |
| ANT (CUW and SXM) | +0.088 | -0.077 |
| SDN, SSD, DEU, NER, MLT, AIA, NRU on their own | within 0.001 | within 0.001 |

This RFC builds the combined table the way demographers aggregate period life tables: pool the
occurrences and the exposure of each age band over the parts, then derive the life table from
the pooled rates. Its e0 is then the e0 of its own rates and the kernel's. A country with one
part is unchanged bit for bit.

Sources:

- UN DESA Population Division, World Population Prospects 2024: Methodology of the United
  Nations population estimates and projections, section I.A: for groups of countries,
  "aggregate age-specific mortality rates by single year of age were computed by dividing
  aggregated deaths" by aggregated person-years of exposure, and "complete life tables and
  related indicators were then derived from those mortality rates".
- Human Mortality Database, Methods Protocol, version 6 (Wilmoth et al.): raw data of the sexes
  "are always pooled prior to making Total calculations" (section 2.4); `q_x = m_x / (1 + (1 -
  a_x) m_x)` (equation 74); the total `a_0` is the deaths-weighted mean of the sexes' `a_0`,
  `a_0^T = (a_0^F D_0^F + a_0^M D_0^M) / (D_0^F + D_0^M)` (section 7.2, equation 77).
- Preston, Heuveline and Guillot (2001), Demography: Measuring and Modeling Population
  Processes, Blackwell, chapter 3: `nqx = n nmx / (1 + (n - nax) nmx)`, `nLx = n l_{x+n} + nax
  ndx`, `nmx = ndx / nLx`, `e_x = T_x / l_x`; a population's life table comes from its own
  rates, and a mean of life expectancies is not the life expectancy of the pooled population.

## Decisions

### D1. How are a split country's bands 5-9 to 100 and over combined?

Options:

- A. As now (ADR 0913): l and e averaged by each part's persons of the sex, m by its persons of
  the sex and band. Not a life table; SDN's e0 sits 0.511 and 1.266 years off its own l and m.
- B. Pool each band's two outflows over the parts, then build the table from the pooled rates.
  With `P_k` part k's WPP 2000 persons of the sex in the band (its persons of the sex where no
  part has any in the band, as now), the band's death rate is `m = sum_k P_k m_k / sum_k P_k`,
  the aggregate deaths over the aggregate exposure (today's m, unchanged), and its exit rate to
  the next band is `x = sum_k P_k x_k / sum_k P_k`, `x_k = l_{k,b+1} m_k / (l_{k,b} -
  l_{k,b+1})` the part's own exit rate as ADR 0918 takes it (`1 / 5` where `m_k` is zero, an
  error where `m_k` is positive and the part's survivorship does not fall). From `l_5` (D2):
  `l_{b+1} = l_b x / (m + x)`, `L_b = l_b / (m + x)`; the open band `L_100 = l_100 / m_100`,
  `e_100 = 1 / m_100`, an error where `m_100` is zero; `e_x = T_x / l_x`. This is Preston et
  al.'s construction with each part's `nax` from its own table and the combined `nax` the
  deaths-weighted mean of the parts' (HMD's rule for `a_0`): with `x_k = (1 - a_k m_k) / n`,
  `sum_k P_k x_k / sum_k P_k = (1 - sum_k D_k a_k / sum_k P_k) / n`, which is the same `q`. The
  table's flows are then exactly the kernel's (ADR 0918's exits recover `x`, ADR 0923's e0 is
  `e_0`).
- C. Pooled m with a fixed `nax` (n / 2) or a constant hazard in the band, `q = 1 - exp(-n m)`.
  A life table, but it drops WPP's own distribution of deaths within the band, so even one part
  would not give back its own table.
- D. Keep A and accept SDN outside the e0 limit as a builder artefact.

Recommendation: B, because it is how WPP builds its own aggregates and how the HMD pools
populations (sources above), it keeps each part's WPP separation factors, it reproduces a single
part's table, and its e0 is the e0 the kernel runs at. A and D compare the kernel with a figure
no set of its rates reaches; C throws away WPP's within-band information.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0941

### D2. How are a split country's ages 0 and 1 to 4 and its band 0-4 combined?

The kernel's groups 0 and 1 die at the rows of ages 0 and 1 (`m_0`, `l_1`, `L_0`, `m_{1-4}`,
`L_{1-4}`, ADRs 0919, 0920) and group 1 leaves at `l_5 / L_{1-4}`, so these rows and the table's
`l_5` have to be one life table too. The pinned WPP population file is by five-year band only.

Options:

- A. As now (ADR 0920): each value averaged by the part's persons of the sex.
- B. Split each part's band 0-4 persons of the sex into an age-0 exposure `E_{0,k} = P_k L_{0,k}
  / (L_{0,k} + L_{1-4,k})` and an age 1 to 4 exposure `E_{1,k} = P_k L_{1-4,k} / (L_{0,k} +
  L_{1-4,k})`, the stationary age structure within the band; pool as in D1: `m_0 = sum E_0 m_0 /
  sum E_0`, `x_0 = sum E_0 (l_1 / L_0) / sum E_0`, `L_0 = 1 / (m_0 + x_0)`, `l_1 = x_0 L_0`;
  `m_{1-4} = sum E_1 m_{1-4} / sum E_1`, `x_1 = sum E_1 (l_5 / L_{1-4}) / sum E_1`, `L_{1-4} =
  l_1 / (m_{1-4} + x_1)`, `l_5 = x_1 L_{1-4}`. The table takes that `l_5` and its band-0 rate
  `m_0-4 = (1 - l_5) / (L_0 + L_{1-4})`, as ADR 0897 defines it for one table. Each part's
  deaths in band 0-4 are kept: `E_0 m_0 + E_1 m_{1-4} = P (1 - l_5) / (L_0 + L_{1-4})` for a
  life table. Births stay summed over the parts (ADR 0920).
- C. Fetch and pin WPP's single-age population for the age-0 exposure: another source for one
  split, the same answer to within the stationary approximation.
- D. The parts' births times `L_0` as the age-0 exposure: mixes the indicators file into the
  table, and the band's two exposures would not add up to its persons.

Recommendation: B, because it is D1's construction on the two infant rows, needs no new source,
keeps each part's band 0-4 deaths, and makes the rows of ages 0 and 1 and the table one life
table.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0942

### D3. What does a country with one part take?

Every pack country goes through `country_tables`, a country with its own WPP rows as a single
part, and so does a split country of which only one part has a table, rows and persons.

Options:

- A. WPP's table exactly as read. Today's m is `P m / P`, which differs from m by one unit in
  the last place for about 9 percent of draws (an estimate from 200,000 random pairs, not
  measured on WPP), so a rebuilt pack would move most countries by an ulp.
- B. As built today, bit for bit: the part's l, e and rows of ages 0 and 1, and m through D1's
  expression, which is today's.
- C. D1's construction for every country: e would move by WPP's rounding (within 0.001 years on
  the seven countries of the diagnostic) in every country.

Recommendation: B, because the issue is the split countries, a one-ulp or rounding-level move of
every other country is no correction, and a golden move is never a side effect.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0943

### D4. What is the change held to?

Fixed before the code is written or any figure under it is read:

1. On a synthetic two-part country, the combined table's e0 equals the e0 its own l and m imply,
   `sum_b (l_b - l_{b+1}) / m_b + l_100 e_100`, and the stationary e0 of its `life` flows
   (ADR 0923), within 1e-9 years by sex; the same test fails under ADR 0913's averaging.
2. Its m of bands 5-9 to 100 and over is today's bit for bit; each band's `q` equals Preston et
   al.'s `n m / (1 + (n - a) m)` with the deaths-weighted `a` within 1e-12 relative.
3. Its band 0-4 deaths over persons equal the parts' within 1e-12 relative.
4. A country with one part keeps its table and rows bit for bit.
5. The builder refuses a split country whose table misses item 1's identity by more than 1e-9
   years, naming it.
6. ADR 0898's limits unchanged. The full pack is rebuilt and measured owner-side; YUG, SDN and
   ANT are reported against the limits with their figures, a country outside named with an
   issue.
7. No golden moves: the committed CI pack has no split country and is not rebuilt by this
   change. Its rest of world is built from its members' tables, so the next cut of the CI pack
   moves it; that cut is reviewed as a golden move.

Options:

- A. Items 1 to 7.
- B. Items 1 to 5 only, the full pack not measured.

Recommendation: A, because the full-pack figures are what the issue is about and the criterion
is measured there.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0944

## Spec changes

- `specs/pop/SPEC.md`, Inputs, `econ_mortality.arrow`: a `PARTS` country's tables and rows of
  ages 0 and 1 are the life table of its parts' pooled rates; ADRs 0941 to 0943.
- `specs/pop/SPEC.md`, Equations, ageing: the `PARTS` sentence names ADRs 0941 and 0942.
- `specs/pop/SPEC.md`, Tests, "Mortality reproduces WPP 2000": the comparator of a split
  country, the identity and its tests; ADRs 0941 to 0944.
- `spec/rows.toml`: four rows; ADR 0913 and ADR 0920 `status_by` this RFC.

## Tests

- `a_split_country_table_is_the_life_table_of_its_pooled_rates` (D4 items 1 to 3).
- `a_split_country_combines_its_parts_infant_rows` (D2).
- `an_unsplit_country_keeps_its_table_bit_for_bit` (D4 item 4).
- `a_split_country_is_held_to_its_parts_combined` (ADR 0913's comparator through D1 and D2).
- `every_country_with_its_own_wpp_rows_meets_the_criterion`, owner-side on the full pack (item 6).
