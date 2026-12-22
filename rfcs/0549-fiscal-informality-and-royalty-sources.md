# RFC 0549. Fiscal start values: an informal output share and national-accounts royalties

Status: accepted
Date: 2026-12-22
Design sections: 9.6, 16; `specs/money/SPEC.md` (Pack tables); supersedes ADR 0885, amends ADR 0886
Release: 1.0, P5a (#1665 items 2 and 3; follow-ups of RFC 0545)
Research: [Fiscal start values: informality, royalties and per-instrument capacity](../docs/research/fiscal-start-value-sources-2026-12-22.md)

## Summary

RFC 0545 left three fiscal start values on marked shortcuts until a source under a cleared
licence covers 2000. ADR 0885 takes informality from the ILO modelled self-employment share, an
employment proxy, and RFC 0545 D3 says an output measure replaces it when a cleared source has 2000
coverage. ADR 0886 takes royalties from the regional Revenue Statistics editions' non-tax tables,
else from a donor, so every OECD member rests on a donor. ADR 0884 lets one administrative
efficiency serve every instrument without a statutory rate. The study fixed a criterion before
comparing sources (2000 or ADR 0812's window, a licence the release profile admits, the ADR's
quantity). Schneider, Buehn and Montenegro (2010), World Bank Policy Research Working Paper 5356,
passes for informality: shadow-economy output over official GDP for 162 countries from 1999, under
CC BY 3.0 IGO on the Bank's Open Knowledge Repository. General government rent revenue (SNA D.45)
in Eurostat's and the OECD's government accounts passes for royalties of the EU, EFTA and OECD
members. No source gives per-instrument collection efficiency for 2000 (negative result; ADR 0884
stays). Capacity spending and P22 (#1665 item 1) wait for P9. This RFC decides the two sources.
No code or pack data change here.

## Decisions

### D1. Where does informality come from?

Options:

- A. Schneider, Buehn and Montenegro (2010) (`wb-shadow-2010`, a new manifest entry, CC BY 3.0
  IGO): the 2000 shadow economy in percent of official GDP over 100, 1999 where 2000 is missing
  (the only earlier year it has, inside ADR 0892's window), for instruments 0, 1, 2, 3 and 5 as
  ADR 0885 applies it; zero for 4, 6 and 7. The share applies to the run's base as it stands,
  since official accounts are meant to be exhaustive. A country the paper misses takes its donor's
  share among countries with one (P2's rule, `econ::people::donor`), `informality_imputed`. The
  builder parses the paper's revised tables (3.3.1 to 3.3.4) from the pinned file and checks each
  row against the average printed beside it.
- B. Keep the ILO modelled self-employment share (ADR 0885): an employment share, which exceeds
  the output share where informal work is less productive and counts taxed self-employment in
  high-income economies.
- C. A, with the ILO self-employment share for countries the paper misses: each such country keeps
  data of its own, but the column mixes two measures whose levels differ systematically.
- D. The World Bank Informal Economy Database's DGE series (158 economies to 2018): its licence
  is not stated by the provider and two World Bank readings conflict (study, item 2); it stays
  `closed_source_only` until cleared, which is Antonio's question.
- E. `s / (1 + s)` in place of `s` under A: treats the shadow economy as outside official GDP, in
  which case it is not in the run's base and should not shrink it.

Recommendation: A, because it is the output measure RFC 0545 D3 named as the replacement, it
covers every named country of the CI fixture and 162 in all for 2000 under a licence the manifest
already admits for release (`ocha-cod-ab`), it is the root of the output levels in the Informal
Economy Database too (whose DGE series is benchmarked to it), and its definition (market
production concealed from the authorities to avoid taxes, contributions and regulation) is the
untaxed share of the base. One measure in the column keeps the countries comparable; the donor
rule matches on income and region.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0902

### D2. Where do royalties outside the regional editions come from?

Options:

- A. One step before the donor in ADR 0886's royalty chain: after the regional editions' non-tax
  tables, general government (S13) rent revenue, SNA D.45 (GFSM 1415's counterpart), over GDP,
  from Eurostat `gov_10a_main` item D45REC for EU and EFTA rows and from OECD National Accounts
  Table 12 (DSD_NASEC10@DF_TABLE12) transaction D45 for other areas that report it, read under
  ADR 0892's window, `year` recorded; else the donor's ratio to section B value added,
  `revenue_imputed`. The builder counts and logs the countries on each path (ADR 0862).
- B. Keep the donor for every country outside the regional editions (ADR 0886).
- C. WDI natural resource rents (CC BY-4.0) times a donor's government share of rent: the rent is
  the producers', and the share is the unknown, so the donor would still set the value.
- D. ICTD/UNU-WIDER GRD, IMF GFS, EITI: rejected or barred licences, or no 2000 coverage (study,
  item 3).

Recommendation: A, because D.45 is the quantity ADR 0886 names (GFSM 1415 rent), both sources are
already admitted (`oecd-stats` CC BY 4.0; Eurostat reuse for EU and EFTA rows, ADR 0891), and they
replace a donor with the country's own 2000 receipts for the OECD and EU members, the largest
royalty earners among them included.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0903

## Earlier decisions this touches

- ADR 0885: superseded by D1, which keeps its instruments, its zeros and its donor and changes the
  source.
- ADR 0886 (with ADR 0892's window): the royalty chain gains D2's step before the donor.
- ADR 0884 and ADR 0894: kept; no 2000 source gives per-instrument collection efficiency (study,
  item 4).
- ADR 0890: kept; capacity spending and P22 wait for the P9 fit (#1665 item 1).

## Shortcuts that stay

- One administrative efficiency serves the instruments without a statutory rate (ADR 0884).
- Royalties of countries outside the regional editions and the national-accounts tables (the Gulf,
  North African and Caspian producers among them) rest on a donor.

## Question reserved to Antonio

Whether to ask the World Bank in his name to confirm the Informal Economy Database's licence
(study, "Question reserved to Antonio"). Nothing here depends on the answer.

## Follow-ups

- Builder (#949): D1's manifest entry and parse; D2's role lines on `oecd-stats` and the Eurostat
  entry, and the new step; CI fixture rows.

## Spec changes

- 9.6: informality's source (ADR 0902); the royalty step (ADR 0903).
- 16: a row for Schneider, Buehn and Montenegro (2010) (ADR 0902); a row for the general
  government accounts' rent revenue (ADR 0903).
- `specs/money/SPEC.md`, Pack tables: the source list, the `informality` column and the revenue
  paragraph (ADRs 0902, 0903).
