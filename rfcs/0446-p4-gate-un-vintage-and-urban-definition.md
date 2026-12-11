# RFC 0446. P4 gate item 1: WPP 2024 and WUP 2025's degree of urbanisation

Status: accepted
Date: 2026-12-11
Design sections: 16, 21.1
Release: 1.0, P4 gate item 1 (#1096)
Research: [P4 gate item 1: which UN vintage and which urban definition](../docs/research/p4-gate-un-targets-2026-12-11.md)

## Summary

ADR 0335 fixed P4 gate item 1's tolerances against "UN WPP 2022 and UN DESA urbanization". The
pack reads WPP 2024, and no urbanization source or urban definition is named. This RFC fixes both
before any P4 gate run: the targets are WPP 2024, and the urbanization share is WUP 2025's share
of population in cities plus towns and semi-dense areas under the Degree of Urbanisation, the
definition the model's settlement classes (ADR 0074) take from GHSL. The tolerances of ADR 0335
are unchanged. No P4 gate run has been made, so no pass criterion moves after a result.

## Decisions

### D1. Which WPP revision are fertility, life expectancy and population graded against?

Options:

- A. WPP 2022, as ADR 0335 wrote: the 2000 start (WPP 2024) and the targets come from different
  revisions, so revision differences count as model error.
- B. WPP 2024, the registered revision: the revision nearest the start's population (WDI's,
  built mostly from WPP, and WPP 2024's where WDI has none, ADR 0098), and the base WUP 2025 is
  consistent with.

Recommendation: B, because a revision re-estimates the past from new censuses, and a target from
another revision than the start puts that re-estimate inside the 3% population band; WUP 2025's
figures are consistent with WPP 2024's totals, so B also gives item 1 one population base for its targets.

Decision: B, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0610

### D2. Which urbanization series and urban definition is the share graded against?

Options:

- A. WUP 2025's national-definition urban share: definitions differ by country, the model's
  classes do not follow them.
- B. WUP 2025's Degree of Urbanisation: share of population in cities plus towns and semi-dense
  areas, 2000 to 2010; the national-definition share reported beside it with no criterion.
- C. WUP 2018 (national definitions, WPP 2017 base): older revision, and the same definition
  mismatch as A.

Recommendation: B, because the model's rural, town and city classes come from GHSL's degree of
urbanisation (ADR 0074, #949), the definition WUP 2025 grids from the same GHSL inputs; a 3-point
band against national definitions would measure the gap between definitions, not the model's 2000
to 2010 urbanization.

Decision: B, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0611

## Spec changes

- 21.1, P4 gate: the UN targets are WPP 2024 and WUP 2025's degree of urbanisation (cities plus
  towns and semi-dense areas), the national-definition share reported (ADRs 0610, 0611; ADR
  0335's tolerances unchanged).
- 16: the source table lists UN DESA World Urbanization Prospects 2025 as validation data for
  urbanization.
- `sources.toml`: entry `un-wup`, use validation, CC BY 3.0 IGO.

## Consequences

- The gate needs the settlement section wired (#732) to read the model's urban share; until then
  item 1's urbanization row cannot be graded.
- Both rest on GHSL, but the pack pins GHSL R2023A and WUP 2025's grid is not pinned, so the gate
  checks 2000 too; the main check is the change to 2005 and 2010.
- RFC 0335 keeps its text; ADR 0335's tolerances stand.
