# RFC 0492. UN Demographic Yearbook tables from UNdata: adopt with attribution

Status: accepted
Date: 2026-12-14
Design sections: 2.3, 15.4; ADRs 0005, 0050, 0182
Release: 1.0, P4 (#949)

## Summary

The headship table of #949 (`econ_headship`, h by country, age band, sex and education) needs
households by the age and sex of the reference person and by household size. The only source that
carries it by country is the UN Demographic Yearbook, table 50, published through UNdata
(data.un.org, datamart POP: "Households by age and sex of reference person and by size of
household"). The manifest has no entry for it, and its licence is the open question: the manifest
already rejects another source taken from the same service, `unsd-nama` (UNSD GDP per capita), on
the ground that UN copyright is free for non-commercial use with attribution and the UNdata terms
do not address commercial use.

The UNdata Terms and Conditions of Use (https://data.un.org/Host.aspx?Content=UNdataUse, read
2026-12-14) say: "All data and metadata provided on UN data's website are available free of charge
and may be copied freely, duplicated and further distributed provided that UN data is cited as the
reference." They add that the data are supplied as contained in the source database, without
amendment by the United Nations Statistics Division, and give no guarantee of accuracy.

## Decisions

### D1. How is a Demographic Yearbook table taken from UNdata classified?

Options:

- A. Adopt with attribution: `use = "primary"`, `policy = "bundle"`, `commercial_use = true`,
  citing UNdata and the Demographic Yearbook table as the reference, confidence medium.
- B. Research profile only: the table is read for research packs and excluded from the release
  pack, as for a non-commercial source.
- C. Park: no table is taken from UNdata until a licence statement that names commercial use
  exists.

Recommendation: A, because the terms that apply to the data on data.un.org grant free copying and
distribution on citation alone and impose no non-commercial condition; no other source gives
households by the age and sex of the head by country; and `unsd-nama` was rejected on the
general un.org copyright page for a table that had alternatives (ADB KIDB and Maddison replaced
it), which does not hold here.

Decision: A, Antonio, 2026-12-14. Row: ADR 0741.

## Spec changes

- Manifest: `sources.toml` gains `un-dyb` (UN Demographic Yearbook via UNdata) with the licence
  statement, the attribution string and the confidence as above. Row ADR 0741.
- The entry is not in `fetch.toml` yet: the official CSV of table 50 is not obtained (the
  UNdata download handler now answers with the UN Data Commons app, not the file). The pin, with
  its sha256 and URL, goes in with the builder that reads it.
- Attribution in a released pack and in the credits (`ceteris pack credits`): "United Nations
  Statistics Division, Demographic Yearbook, via UNdata (data.un.org)", with the table named.
- Recheck: the licence is re-read at each fetch; a change to the terms reopens this decision.
