# RFC 0494. Sources for HIV, TB, the skill premium and fuel wedges in 2000

Status: accepted
Date: 2026-12-14
Design sections: 2.3, 15.4, 16; specs/pop/SPEC.md State components; ADRs 0005, 0050, 0182, 0278, 0521
Release: 1.0, P4 (#949)
Research: [Licences of the four sources #949 lists without a manifest entry](../docs/research/disease-fuel-skill-source-licences-2026-12-14.md)

## Summary

Issue #949 lists four pack inputs with no manifest entry: HIV estimates from UNAIDS and TB
estimates from WHO for `econ_prevalence` and `econ_disease_coverage` (ADR 0182), a per-unit fuel
excise or subsidy for `econ_energy_wedges` (ADR 0278), and the World Bank Comparable Returns to
Education database for `econ_skill_premium` (ADR 0521). ADR 0182 recorded UNAIDS as "to check"
and WHO TB as CC BY-NC-SA 3.0 IGO. This RFC classifies each from its licence text, read
2026-12-14, and adds the entries. It decides no builder method; each table's builder pins its
files and rows.

## Decisions

### D1. How is UNAIDS classified?

The UNAIDS terms allow extracts "for research or private study but not for sale or for use in
conjunction with commercial purposes"; anything else needs written authorization.

Options:

- A. Fallback, user-fetch only, excluded from the paid build: research packs read it; the paid
  build's HIV prevalence and coverage stay absent until an open source exists or UNAIDS grants
  written permission.
- B. Take UNAIDS figures through WHO's data portal: WHO's CC BY 4.0 excludes third-party
  materials, so the licence is still UNAIDS's.
- C. Bundle with attribution: breaks the terms.

Recommendation: A, because only it respects the terms; a request to UNAIDS is a message in the
owner's name and stays his to send.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR 0743

### D2. Where do the WHO TB series come from?

Options:

- A. data.who.int indicators published by the Global TB Programme, CC BY 4.0, adopted with
  attribution as each item's metadata states, bundled; ADR 0182's CC BY-NC-SA reading and its
  rule keeping WHO TB in its own share-alike table no longer apply to these series.
- B. The Global TB Programme CSVs, under WHO's dataset terms (no commercial use): user-fetch
  only.

Recommendation: A, because the same estimates are published under CC BY 4.0, from 2000.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR 0744

### D3. How is the Comparable Returns to Education database classified before its licence is read?

Its licence is on its World Bank Data Catalog page, which was not readable here; no other page
states it.

Options:

- A. Primary source, fetch-only at low confidence: the builder may read it, nothing derived ships,
  and reading a CC BY 4.0 statement on the catalog page moves it to bundle at high confidence; any
  other licence reopens this decision.
- B. Park: no entry until the licence is read.

Recommendation: A, because ADR 0521 already names it, the builder can be written and tested now,
and the manifest check already refuses to ship a low-confidence reading.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR 0745

### D4. Which source gives the 2000 fuel excise or subsidy?

Only GIZ International Fuel Prices reaches 2000 (retail gasoline and diesel by country, survey
years 1991 to 2016). GIZ bars commercial use; the World Bank republishes the series in WDI.

Options:

- A. The WDI pump-price series EP.PMP.SGAS.CD and EP.PMP.DESL.CD under the `wdi` entry, added to
  its allowlist once their API metadata shows License_Type CC BY-4.0 with no third-party
  restriction (the rule `wdi` already applies); GIZ itself a fallback, user-fetch only.
- B. The IEA fossil fuel subsidies database (CC BY 4.0): starts in 2010.
- C. IMF fossil fuel subsidies: no commercial reuse without permission, and does not reach 2000.

Recommendation: A, because it is the only route to 2000 that can be bundled, and the allowlist
rule already guards the third-party case.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR 0746

## Spec changes

- Manifest: `sources.toml` gains `unaids` (fallback, fetch), `who-gtb` (primary, bundle),
  `wb-returns-education` (primary, fetch, low) and `giz-fuel-prices` (fallback, fetch); the `wdi`
  notes record the two pump-price series as not yet allowlisted. Rows ADRs 0743 to 0746.
- Section 16 table: HIV, TB, fuel prices and returns to education rows. Rows ADRs 0743 to 0746.
- specs/pop/SPEC.md, prevalence row: TB from data.who.int; HIV user-fetch only, absent from the
  paid build. Rows ADRs 0743, 0744.
- No fetch.toml pins: each builder adds its own with the files it reads.
