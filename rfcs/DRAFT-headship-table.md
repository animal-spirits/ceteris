# RFC XXXX. Reading the Demographic Yearbook table into `econ_headship`

Status: draft
Date: 2026-12-14
Design sections: 6.1, 8.7, 16; specs/pop/SPEC.md State components and Pack tables; ADRs 0716, 0721, 0741
Release: 1.0, P4 (#949 table 5, for #729)
Research: [Reading UN Demographic Yearbook table 50 into headship rates by five-year band](../docs/research/DRAFT-headship-table-2026-12-14.md)

## Summary

ADR 0721 builds headship rates from UN Demographic Yearbook table 50 over WPP population, from
the census nearest 2000 within 1995 to 2005, with a subregion then region fallback. The pinned
file (ADR 0741) has age groups that differ by country and year and overlap inside one record,
several record types and reliabilities for a country, households of unknown age and size, sizes
with and without an "All households" row, and country names without codes; the pack has no M49
table to name a subregion. This RFC fixes how the builder reads each. It changes no decision of
ADR 0721. Numbers are placeholders until the PR that writes the rows.

## Decisions

### D1. How do the table's age groups become rates on the 21 bands?

Options:

- A. Per record and sex, take the disjoint age groups that cover the most ages, the finer set
  on a tie; merge groups from 100 into one. A group that starts below 15 counts from 15 (its
  households are heads of 15 and over); a group wholly below 15 is dropped. The group's rate is
  its households over WPP persons of its ages in the census year, persons spread evenly inside
  a WPP band where a group cuts one. Every five-year band takes the rates of the groups it lies
  in, by the share of its ages in each; the last group's rate holds to the open band; rates
  above 1 are clamped and counted. The build log counts the records with a group below 65 that is
  wider than five years or open.
- B. Graduate wide groups to five-year rates (a spline or Sprague multipliers on cumulated
  households), then as A.
- C. Split a wide group by the five-year profile of the subregion's countries that have one.

Recommendation: A. The headship-rate method's identity, households equal the sum of rate times
persons, then returns each census group's households on the census-year population; B needs
counts outside the table's range and can leave [0, 1] where headship rises fastest; C replaces a
country's measurement with its neighbours'. A's known error, one rate across a ten-year group,
is counted in the log.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR XXXX

### D2. What are the households of an age group, and where do unknown ages go?

Options:

- A. The "All households" row of the age group and sex; without one, the sum over the disjoint
  size groups that cover the most sizes (so "4 persons and over" is not added to "6 persons and
  over") plus the households of unknown size. Households of unknown age are spread over the
  age groups in proportion to their households. The "Total" age row is not used.
- B. As A, unknown ages dropped.
- C. Age groups scaled so they sum to the "Total" age row.

Recommendation: A. Proration is the standard treatment of unknown ages and keeps the record's
household count; B lowers every rate by the unknown share; C would also spread heads under 15
and any group the cover left out, which are not unknown ages.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR XXXX

### D3. Which record is a country's when the window holds several?

Options:

- A. Only records with rows for both male and female reference persons and contiguous age
  groups are usable; the others are named in the build log. Among the usable, in order: a
  census before an estimate before a sample survey; the year nearest 2000, the earlier on a tie
  (as `read::nearest_year`); a final figure before a provisional one; a de facto count before a
  de jure one; the later source year. Two rows for one cell of a record stop the build.
- B. The nearest year first, whatever the record type.
- C. De jure before de facto.

Recommendation: A. ADR 0721 says census; an estimate or survey is used only where the window has
no census. WPP's population is de facto, so a de facto numerator matches it where both exist. A
record with only "Total" sex cannot give rates by sex without importing another country's sex
ratio of heads.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR XXXX

### D4. What are the fallback groups, and how do merged and hosted countries get rates?

Options:

- A. The groups are WPP's own location tree (`ParentID` of the pinned population file): a pack
  country without a usable record takes the rates of the nearest group above it that holds an
  economy with one (its subregion, then its region), else of every economy with a record. A
  group's rate is the mean over its economies with a record, weighted by WPP 2000 persons of
  the sex and band; every economy in the table counts, in the pack or not. A country uses the
  WPP rows its cohorts use (its sovereign's or host's, ADRs 0728, 0742). A merged country
  takes its parts with a record, weighted the same way, and the census year of the most
  populous. `fallback` is true on every group row and `year` is 0.
- B. P2's donor (same World Bank region, closest log GDP per person), as the cohorts do
  (ADR 0724).
- C. A new M49 table in the pack.

Recommendation: A. ADR 0721 names subregion then region, and WPP's tree is the UN's geographic
grouping in a file the pack already pins, so the ADR holds as written with no new source; the
step to every record covers a region with none. B would amend ADR 0721 and rest a country's
rates on one donor's census where A pools several.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR XXXX

### D5. How are the table's country names placed?

Options:

- A. Names compare in lower case with single spaces. A name is placed by
  `crates/ceteris-pack/config/dyb_names.toml` (`[alias]`, name to ISO code), else by WPP's
  `Location`; a name on that file's `skip` list (an area WPP has no rows for) is left out and
  named in the log; any other name stops the build with the list of names to add. Age, sex and
  size labels the reader does not know stop it the same way. Rows of other years are not read,
  so a label outside the window cannot stop the build.
- B. Fuzzy matching of names.
- C. Unplaced names dropped with a count.

Recommendation: A. The table has no codes; a wrong match gives a country another's households
without a trace, and a silent drop turns a spelling difference into a fallback row.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR XXXX

## Spec changes

- specs/pop/SPEC.md State components, Headship rate h: the reading of D1 to D4.
- specs/pop/SPEC.md Pack tables, `econ_headship.arrow`: columns `country, band, sex, h, year,
  fallback` (`year` uint32, 0 on a fallback row; `fallback` Boolean, as ADR 0740 does for
  fertility) and what the build log counts.

## Build notes

- Written without the pinned file. The first owner-side build may stop on a country name or a
  label; each stop names what to add (D5).
- The build checks the cached file against its `fetch.toml` pin before any long step.
- That WPP's population file has `ParentID` and `Location` is unverified; the reader names a
  missing column.
- De jure households over de facto persons, and a census date that is not 1 July, are left as
  they are (study finding 4).
- ADR 0721's flat education index needs its issue; none exists yet.

## Tests

- Label parsers on every scheme named on #949; the finest cover on overlapping groups.
- On a synthetic table in the file's layout: five-year, ten-year and open groups, a group from
  under 15, a closed last group, unknown ages and sizes, sizes without a total row, a tie of
  years, provisional and survey records, a record without sexes, a skipped area and an alias,
  each against rates computed by hand.
- Fallback to subregion, region and every record; merged parts.
- The pin check on a missing and on a different file.
- Proptests: the cover is disjoint; rates stay in [0, 1] and are zero below 15.
- Data test (owner side): every name placed, at least 50 economies with a record, every pack
  country's rates in [0, 1].
