# RFC 0505. Headship groups whose size rows leave out sizes

Status: accepted
Date: 2026-12-16
Design sections: 6.1, 8.7, 16; specs/pop/SPEC.md State components and Pack tables; ADRs 0753, 0754, 0767, 0771
Release: 1.0, P4 (#949 table 5, for #729)
Research: [Reading UN Demographic Yearbook table 50 into headship rates by five-year band](../docs/research/headship-table-2026-12-14.md)

## Summary

The owner-side check after RFC 0503 failed the bound on men's rate at 40 to 44 for Belarus:
0.0665, about a tenth of the usual level. A dump of the pinned table on the owner's machine
(2026-12-16) shows why. Belarus's 1999 record (census, de jure, final, source year 2009) is a
full census: its all-ages households by size sum to its "All households" row, 3,854,373. But
its groups by age and sex carry only the "1 person" row and no "All households" row (men 40 to
44: 26,430 one-person households; both sexes 40 to 44: 43,510). ADR 0753 takes a group's
households as the "All households" row, else the best partition of its size rows, so it read
one-person households as all households. This RFC counts a group's size rows only when they
cover every size, so such a group gives no households, and says what the record then gives.
Numbers are placeholders until the PR that writes the rows.

## Decisions

### D1. When do a group's size rows give its households?

Options:

- A. As now (ADR 0753): the best partition of whatever size rows the group has.
- B. Only when that partition covers every size: it starts at one person, has no gap between
  sizes and ends in an open group ("6 persons and over"). A group without an "All households"
  row whose size rows do not cover every size gives no households and is dropped. A sex whose
  every group is dropped reads as a sex with no rows, so the record is read from its both-sex
  rows (RFC 0501), and where those too give only all-ages households, from them (RFC 0503). A
  sex with a dropped age group beside an age group with every size is unusable and named, so a
  dropped group never leaves a gap or a missing top that the rates would hide. The build log
  lists each record with dropped groups and how many.
- C. Scale a group's partial size rows up by the share those sizes hold in the record's
  all-ages households.

Recommendation: B. A group's households equal the sum over sizes only when the classification
by size is complete; that is the identity ADR 0753 relies on, and the size rows of Belarus's
groups by age break it (one-person households are 26 percent of its all-ages total). A cannot
tell a partial tabulation from a complete one and gives Belarus rates a tenth of the usual
level. C assumes the size mix is the same at every age, which it is not: one-person households
are concentrated among the young and the old (UN DESA, Living Arrangements of Older Persons: A
Report on an Expanded International Dataset, 2017), so C would bias the age pattern in the
direction the table cannot show. B uses only what the record measures completely, falls back
by the rules already accepted for missing rows (RFC 0501, RFC 0503), and fails loud (a record
mixing dropped and complete age groups is named). For Belarus, B keeps its own 3,854,373 households
and takes its group's age and sex pattern, the treatment RFC 0503 gives the 17 economies with
only all-ages households.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-16; Antonio
asked for this RFC ("Write the RFC", 2026-12-16).
Row: ADR 0775

## Spec changes

- specs/pop/SPEC.md State components, Headship rate h: a group's size rows count only when
  they cover every size; a sex whose groups all leave out sizes reads as one with no rows (D1).
- specs/pop/SPEC.md Pack tables, `econ_headship.arrow`: the build log lists the records with
  groups that leave out sizes (D1). No column changes.

## Build notes

- Only the reading of a group changes; the choice among records (ADRs 0754, 0768, 0773), the
  split (ADR 0767), the scaling (ADR 0771) and the floor (ADR 0772) are unchanged.
- A group of households only of unknown size stays as it was: it gives no households, and a
  sex with only such groups is unusable (ADR 0754, #1431).
- Check on the first rebuild: Belarus is scaled from all-ages households and its men's rate at
  40 to 44 passes the bound; the log's list of records with groups that leave out sizes is
  read, and each other record on it is checked against the dump before the pack is accepted;
  at least 50 economies with a record (ADR 0772). Belgium (0.1866, scaled, 2001) is rechecked
  on the same build; this RFC does not change it.

## Tests

- On a synthetic record shaped as Belarus 1999 (groups by age and sex with only one-person
  rows, a both-sex all-ages group with every size): the record gives its all-ages households
  for both sexes, is not unusable and is listed with 8 of 9 groups.
- A gap between sizes or no open top group leaves out sizes; such groups beside a complete one
  make the record unusable and named.
- Groups by sex that all leave out sizes, beside complete both-sex groups by age, give the
  both-sex record by age.
