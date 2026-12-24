# RFC 0579. The migrants table: who lives abroad and who moves, by country pair

Status: accepted
Date: 2026-12-24
Design sections: 6.5, 16; pop SPEC (state, Migration)
Release: 1.0, P4 (#1778, #949 tables 6 and 7)
Research: sources and layouts under D1

## Summary

ADR 0109 needs two things from the pack: the share of each origin among a destination's migrants,
which weighs admissions, and `Q_d`, the persons a country admits in a year. It names UN DESA's
International Migrant Stock for both. That source publishes stocks, not flows, and ADR 0109 predates
the rule that a run reads nothing from after its origin (ADR 0812).

## Decisions

### D1. Where do the yearly admissions come from?

Options:

- A. Abel and Cohen's bilateral flow estimates (CC BY 4.0, updated on the UN's 2020 stocks and 2022
  population prospects), the pseudo-Bayesian closed demographic accounting: persons who lived in
  the origin at the start of a five-year period and in the destination at its end, a fifth of them a
  year. The authors compare six methods with reported flows and find this one correlates best for
  bilateral flows, and it was again the best in their 2022 paper by sex.
- B. Differences of the UN's stocks (ADR 0109). They are net of deaths and returns, and negative for
  a country whose migrants age, so a cap on them would be zero for places that admit thousands.
- C. National immigration statistics. Definitions differ and most countries publish none; the
  authors' validation set covers under 15% of flows.

Recommendation: A, because it is a flow, covers 197 countries for 1995 to 2000 on one definition,
and is the series ADR 0109 already fits the bilateral costs to.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0986

### D2. Which years?

Options:

- A. The stock at the last fifth year up to the origin (mid-2000 for 2000) and the flow of the five
  years before that (mid-1995 to mid-2000).
- B. The 2000 to 2005 mean, as ADR 0109 says. A hindcast from 2000 would be given what it has to
  predict.

Recommendation: A, because every other table follows ADR 0812, and it leaves the flows of 2000 to
2005 and after unseen, as the test ADR 0109 asks for.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0987

### D3. What does the pack hold?

Options:

- A. One table, `econ_migrants`, by origin and destination: `stock` (persons), `flow` (persons a
  year) and `flow_imputed`. `Q_d` is the sum of a destination's flows. A pack country takes every
  area it holds and pairs inside one country are dropped, so a merged country's cap is what comes
  from outside it, and the CI subset's rest of world follows by the same rule. A destination the
  estimates leave out, all under 100,000 persons, admits at the rate per resident of its donor (same
  World Bank region, closest income), spread over its own migrants' origins. Migrants of unknown
  origin are left out and counted in the build's report. The table is written where both files are
  cached.
- B. Two tables, stocks by pair and a cap by country. The cap could not be combined for merged
  countries without the pairs, and would be a second record of the same flows.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0988

## Tests, fixed before the code

1. The two files, written in the sources' layouts, read back as pairs at the origin year and never
   after it.
2. A country of two source areas sums them and loses the pair between them; a destination without
   flows gets its donor's rate by hand.
3. In the CI subset, pairs between two members of the rest of world are gone and the others add up.

## Not covered

The files' hosts were not tried from this session; `scripts/fetch_table_sources.py` fetches and
pins them on the Mac. The moving costs, the weight P17 and the share P170 are fitted next, on the
flows of 1995 to 2000, with the switch `section.migration` (#730).

## Spec changes

- Pop SPEC: the admission account's and the diaspora's source.
- ADR 0109 is amended by D1 and D2.

## Sources read

- Abel and Cohen (2019), Scientific Data 6: https://pmc.ncbi.nlm.nih.gov/articles/PMC6572777
- Abel and Cohen (2022), Scientific Data 9: https://pmc.ncbi.nlm.nih.gov/articles/PMC9010437
- The estimates: https://figshare.com/articles/dataset/7731233
- UN DESA, International Migrant Stock 2024, as described at https://datahub.io/core/international-migrant-stock; the
  workbook's layout from https://gist.github.com/guyabel/827fd512e6f6b52e366ded46e9c02fd3
