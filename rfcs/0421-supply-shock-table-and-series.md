# RFC 0421. The supply-shock table and the series behind each stored good's sigma

Status: accepted
Date: 2026-12-03
Design sections: 16.1 (pack tables, fetch pins); 17 (P189); econ SPEC Pack additions; trade SPEC Storage loop
Release: 1.0, P9 (Branch A, A2; #227, #960)
Research: [re-storage-switch-2026-12-03.md](../docs/research/re-storage-switch-2026-12-03.md), section 3

## Summary

ADR 0536 fixes the size of the rational-expectations switch's supply shock: per stored good,
sqrt(12) times the standard deviation of log world production about a linear trend, annual 1980
to 1999, computed at pack build from FAOSTAT (good 0), EIA International Energy Statistics (goods
1 and 2) and USGS DS140 (good 5). It leaves open where the value is written, which series stand
for each good, and which DS140 files the pack fetches. This RFC settles the three. The study's own
fetches of EIA and USGS were refused, so no value is known yet; the first owner-side pack build
writes them, and agriculture's 0.021 a year (Gouel and Legrand 2017, Table 2) is the check.

## Decisions

### D1. Where the pack keeps sigma_g

Options:

- A. A new table `econ_supply_shocks.arrow`, one row per stored good: `good` (u8), `sigma` (per
  tick), `sd_annual`, `source` (the `sources.toml` id), `series` (what was measured, in words),
  `first_year`, `last_year`. Written by every econ build; its sources are required, so a build
  without them stops with the missing file named. Copied unchanged by `pack subset`.
- B. A `sigma` column on `econ_goods.arrow`, NaN for goods that are not stored: no new table, but
  every pack's goods hash moves, the inputs digest covers that table where it differs from P2's,
  and the series and window have nowhere to go.
- C. Table A, written only where every source is in the fetch cache, as SEA and AAMNE are: no
  build stops, but a pack can lack the values the switch refuses to start without, and nothing
  says so until a switch-on run.

Recommendation: A, because the values are data with a provenance that belongs beside them (the
series and window are read by whoever checks P189), a separate table leaves every existing hash
and digest where it is, and a required source fails at build, where the cause is plain, rather
than at a switch-on run months later (law 13 of the development laws, fail loud).

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-03.
Row: ADR 0546

### D2. The series of goods 0, 1 and 2

Options:

- A. Good 0: FAOSTAT QCL world (area 5000) production (element 5510, tonnes) of "Cereals,
  primary" (item 1717). Good 1: EIA world crude oil including lease condensate (product 57) plus
  dry natural gas (26), production, summed in million tonnes of oil equivalent. Good 2: EIA world
  coal production (7) in MTOE.
- B. Good 0 from FAOSTAT's gross production value index (QI domain, all agriculture); goods 1
  and 2 as A.
- C. Good 1 from crude oil alone.

Recommendation: A. Cereals in tonnes is the series closest to the literature check (Gouel and
Legrand use maize, rice, soybeans and wheat), and FAOSTAT QCL is already pinned in `fetch.toml`;
the QI index is a separate download and mixes livestock, whose supply is not shocked by weather
in the same year. Oil and gas are summed by energy content because good 1 holds both and its
refined fuels are made from them; MTOE is the unit the pack's energy rows already read from the
same file (ADR 0357). Coal is good 2's measured world output; its other mining has no world
series in the pack. Crude alone (C) would leave gas, about a third of good 1's primary energy in
2000, out of the shock.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-03.
Row: ADR 0547

### D3. Good 5's series and the DS140 files the pack fetches

Options:

- A. USGS DS140 world production of aluminum, copper, iron and steel, lead, nickel and zinc,
  one workbook each, summed at 2000 unit values in current dollars per metric ton (a Laspeyres
  quantity index, the weighting of production indexes in the UN manual on industrial
  production). The six files are `manual = true` entries in `fetch.toml`, saved from the
  USGS historical-statistics page and pinned by the first `pack fetch --record`.
- B. Copper alone: one file, but one metal's mine strikes and the business cycle of one market
  stand for the whole good.
- C. Tonnes summed without weights: steel would be about 95% of the total.

Recommendation: A. These are the base metals DS140 carries with a world production column and a
unit value back past 1980; the value weights keep steel from swamping the index while counting
it, and 2000 is the pack's year, before nothing in the window is weighted by later prices.
Chemicals have no world quantity series in the pack and are left out of the measure, not of
the good. The reader takes the one column labelled world production and the one current-dollar
unit value, and stops on a workbook with none or two, so a change in a workbook's layout is
seen at build.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-03.
Row: ADR 0548

## Detrending as built

ADR 0536's trend is a least-squares line in the year on the log series; the residual standard
deviation has n - 2 degrees of freedom; every year 1980 to 1999 must hold a positive value, or
the build stops naming the series and the years.

## Spec changes

- econ SPEC, Pack additions: the `econ_supply_shocks.arrow` row (ADRs 0546, 0547, 0548).
- spec 17, P189: the table that holds the value and the series of each good (ADRs 0546, 0547, 0548).
- trade SPEC, Storage loop: sigma_g is written into `econ_supply_shocks.arrow` (ADR 0546).

## Tests

- `ceteris-pack` `tests/read_shocks.rs`: the FAOSTAT, EIA and DS140 readers on hand-made files;
  the shock of each good on a synthetic cache with known deviations; a missing year named.
- `ceteris-pack` `econ::shocks` unit tests: a trend alone has no spread; alternating deviations
  give their size; a missing year is an error.
- `ceteris-pack` `tests/econ_build.rs` and `tests/build.rs` (owner-side, full cache): the table
  is written in order; the P2 pack golden gains its hash, a reviewed move with no other change.

## Consequences

- The next full pack build needs the six DS140 workbooks in the fetch cache; `pack fetch`
  names each one and the page it comes from. Until then the build stops at the shock table.
- The switch's read path from the pack (sigma into `ReStorage`) is a follow-up under #227.
