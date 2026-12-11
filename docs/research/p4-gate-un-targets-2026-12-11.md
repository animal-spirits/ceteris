# P4 gate item 1: which UN vintage and which urban definition

Date: 2026-12-11. Issue #1096. Feeds RFC 0446. Written before any P4 gate run, so no result has
been seen.

## Question

ADR 0335 (RFC 0335 D2) fixed P4 gate item 1's tolerances against "UN WPP 2022 and UN DESA
urbanization": total fertility within 0.3 births per woman and life expectancy at birth within 1.5
years for 90% of population-weighted countries, urbanization share within 3 percentage points,
total population within 3% in 2010. Two things are open (#1096):

1. The pack registers WPP 2024 (`sources.toml` id `un-wpp`, version 2024), not 2022.
2. No UN DESA urbanization source is registered, and the urban definition the share is read in is
   not named.

## Evidence

**WPP vintage.**

- The pack reads WPP 2024 for the 2000 population of economies WDI does not list (ADR 0098), and
  the population tables of #949 (1 to 3) take their totals and fertility from `un-wpp`, the 2024
  revision. The gate's 2000 to 2010 targets then come from the same estimates as the 2000 start.
- Each revision re-estimates the past from new census rounds and surveys. Targets from 2022 against
  a start from 2024 put the revision difference in the measured error. For a 3% population band
  that is not negligible in countries where a census moved the estimate between revisions.
- WPP 2024 is the latest revision and is under the same licence (CC BY 3.0 IGO, `downloads.json`,
  rechecked 2026-11-01 in the `un-wpp` entry).
- WUP 2025 states that its figures are consistent with the total country populations of the WPP
  2024 medium variant (WUP 2025 FAQ, UN DESA Population Division). A 2022 population target paired
  with WUP 2025 urban shares would mix two population bases.

**Urbanization: WUP 2025 and its definitions.**

- WUP 2025 (UN DESA Population Division, 2025) publishes, annually from 1950, population by the
  Degree of Urbanisation (DEGURBA): cities (contiguous 1 km cells of at least 1,500 inhabitants per
  km2 and 50,000 in total), towns and semi-dense areas (at least 300 per km2 and 5,000 in total) and
  rural areas. The grid inputs are the Global Human Settlement Layer (GHS-WUP-POP, GHS-WUP-BUILT-S,
  GHS-WUP-DEGURBA); gridded estimates 1975 to 2020, so 2000, 2005 and 2010 are on the grid.
- It keeps the national-definition urban share alongside, from each country's latest census or
  official estimate. National definitions differ by country (population thresholds from a few
  hundred to tens of thousands, or administrative status), so the same settlement pattern reads as
  different urban shares in different countries.
- The model's settlement classes (ADR 0074, #732) are rural, town and city from GHSL's degree of
  urbanisation for the 2000 epoch (#949 table 10). The model's urban share is therefore a DEGURBA
  share. Against national definitions a 3-point band would test the gap between definitions, not
  the 2000 to 2010 dynamics.
- WUP 2025's data are published under CC BY 3.0 IGO (WUP 2025 FAQ: share and adapt, including
  commercially, with attribution, a licence link and a note of changes; no implied UN
  endorsement). The download page itself names no licence; the FAQ does.
- Shared upstream: the pack's 2000 settlement table and WUP's DEGURBA both rest on GHSL, but the
  pack pins GHSL R2023A's 2000 epoch and nothing pins WUP 2025's grid products or population
  weights, so agreement in 2000 is checked by the gate, not assumed. The main test is the change
  to 2005 and 2010, which the model produces from its migration and settlement dynamics.
- The pack's national 2000 population is WDI's where WDI has one and WPP 2024's only where it has
  none (ADR 0098). WDI's series is built mostly from WPP, but not for every country, so WPP 2024
  targets are the revision nearest the start, not the start's own estimates everywhere.

## Options considered

1. WPP 2022 as ADR 0335 wrote, WUP 2018 (national definitions): the only vintage pair that existed
   at the RFC; inconsistent with the pack's 2024 start and with the model's DEGURBA classes.
2. WPP 2024 and WUP 2025 national-definition shares: one population base, definitions mismatched.
3. WPP 2024 and WUP 2025 DEGURBA shares (cities plus towns and semi-dense areas): one population
   base and one definition with the model.

## Proposal

Option 3, with the tolerances of ADR 0335 unchanged. The national-definition share is reported
beside the graded one, with no criterion. Register WUP 2025 in `sources.toml` as a validation
source.

## Sources

- UN DESA Population Division (2025). World Urbanization Prospects 2025, Online Data, and its FAQ
  (`undesa_pd_2025_faq_wup25.pdf`): definitions, GHSL inputs, consistency with WPP 2024, licence.
- UN DESA Population Division (2024). World Population Prospects 2024, Online Edition.
- Dijkstra, L. et al. (2021). Applying the Degree of Urbanisation to the globe: a new harmonised
  definition reveals a different picture of global urbanisation. Journal of Urban Economics 125.
