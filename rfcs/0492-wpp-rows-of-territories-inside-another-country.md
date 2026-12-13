# RFC 0492. WPP rows of pack territories that WPP counts inside another country

Status: accepted
Date: 2026-12-13
Design sections: 6.1, 6.3; specs/pop/SPEC.md State components; ADRs 0728, 0734
Release: 1.0, P4 (#949)

## Summary

ADR 0728 gives a pack country without WPP 2000 rows its sovereign's rows, shared by pack persons.
Northern Cyprus (CYN) and Somaliland (SOL) are their own sovereigns in Natural Earth, have no WPP
rows and have pack persons, so the full econ build stops: "no WPP 2000 population for CYN, SOL".
RFC 0487 named both as inhabited economies a zero would leave empty, but its rule never reaches
them. The pack already records where they belong: `econ::icio::INSIDE` lists the territories whose
people and product the World Bank counts in another country's totals (SOL in SOM, ALD in FIN, CYN
in CYP). WPP 2024 has rows for Cyprus and Somalia and none for either territory, so on the
evidence in the file it counts them the same way (inferred from the file; the UN's own location
notes could not be read from this host).

## Decisions

### D1. Which WPP rows does a pack country without its own or its sovereign's take?

Options:

- A. Its host's: the country `INSIDE` places it in, shared by pack persons exactly as a
  sovereign's rows are under ADR 0728 (largest remainder, the host's total kept). A country with
  a sovereign that has rows still takes the sovereign's.
- B. A donor's age and sex structure scaled to the territory's own pack persons. Counts the
  territory's people twice: once in the host's WPP total and once on its own.
- C. Zero persons. Leaves inhabited economies with no cohorts while the econ pops give them
  people, the outcome RFC 0487 rejected.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13. It keeps
WPP's world total exact, uses the same territory to host mapping the ICIO and WDI tables already
use, and needs no new source. Mortality (ADR 0734) and fertility then take the host's rows too,
since both follow the WPP rows the cohorts use.
Row: ADR 0741

## Spec changes

`specs/pop/SPEC.md` State components, cohort count N and Brass slope beta: a country without its
own or its sovereign's WPP rows shares its host's (ADR 0741).

## Code changes

`econ::cohorts::wpp_totals` takes the `(territory, host)` pairs and falls back from the sovereign's
rows to the host's; the build passes `icio::INSIDE`, and the build report says "sovereign's or
host's WPP rows". The WIC reconstruction reader takes the file's own sex codes, `m` and `f`; it
read `male` and `female`, which the file does not use, so the full build stopped on its first row
("unknown sex f").

## Tests

`tests/cohorts.rs`: a country with no rows and no sovereign's shares its host's by persons, a
sovereign with rows comes before the host, and without the host pair the build stops naming the
country; the WIC fixture uses `m` and `f` and rejects `Male`. A data test runs the cohort reader
and `wpp_totals` on the fetched reconstruction, WPP population and the built pack's countries:
both sexes are read in a plausible ratio and every pack country with people gets WPP persons. It
skips without the cache, as the other data tests do; the full release build test in
`tests/econ_build.rs` covers the rest of the builders on real inputs.
