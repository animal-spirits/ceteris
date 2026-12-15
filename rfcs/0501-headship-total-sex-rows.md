# RFC 0501. Headship from a record with only both-sex rows

Status: accepted
Date: 2026-12-15
Design sections: 6.1, 8.7, 16; specs/pop/SPEC.md State components and Pack tables; ADRs 0721, 0754, 0755
Release: 1.0, P4 (#949 table 5, for #729)
Research: [Reading UN Demographic Yearbook table 50 into headship rates by five-year band](../docs/research/headship-table-2026-12-14.md)

## Summary

ADR 0754 uses only records with rows for both male and female reference persons. On the pinned
table (ADR 0741) the owner-side check finds 64 names with a record in 1995 to 2005 and 44 usable,
below RFC 0497's data test floor of 50: 17 have only "Total" sex rows (among them Georgia, India,
South Africa and Uganda) and 7 have no age groups from 15 up (among them Belgium, Chile and
Singapore). Those 17 fall back to their subregion's rates, which replaces their own measured
households by age with their neighbours'. This RFC reads a record with only both-sex rows, so
the country keeps its own households by age, and keeps the floor of 50. It amends ADR 0754's
rule that such a record is not used; the rest of RFC 0497 holds. Numbers are placeholders until
the PR that writes the rows.

## Decisions

### D1. What does a record with only both-sex rows give?

Options:

- A. Its both-sex rate by band (households over WPP persons of both sexes, read as RFC 0497 D1
  and D2 read one sex), the same rate for men and women.
- B. Its both-sex rate by band, split by sex in the pattern of the group its fallback would
  take, the nearest group above it in WPP's tree that holds a record by sex (ADR 0755's
  walk, over records by sex only): in each band `h_s = h * p_s * (P_m + P_f) / (p_m P_m +
  p_f P_f)` with `p` the group's persons-weighted rates by sex and `P` the country's WPP
  persons of the census year, so the band keeps the record's households; `h` for both sexes
  where the group has no heads in the band; clamped to [0, 1] and counted.
- C. Not used, as now: the country takes its group's rates (ADR 0755) and the build stays
  below the floor.

Recommendation: B. Antonio chose to use the Total rows (C out). Between A and B: the table's
unit is the household with its reference person's sex (study finding 3), and every record by
sex is expected to give women rates well below men's, so A puts women's headship at men's and
moves households between the sexes. B keeps the country's own households in every band and
borrows only the split by sex, from the same group the fallback would borrow everything from;
it takes strictly more of the country's own measurement than C. Its cost, one group's sex
pattern for the country, is named in the build log for each such country.

Decision: use the Total rows, Antonio, 2026-12-15 ("Use Total rows"); B among the ways to use
them, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-15.
Row: ADR 0767

### D2. Which record is used when a country has both kinds?

Options:

- A. A record by sex before one without, then ADR 0754's order within each kind.
- B. ADR 0754's order over both kinds: a both-sex census nearer 2000 beats a census by sex.

Recommendation: A. A record by sex measures what the rates are (headship by sex); a both-sex
record needs a borrowed split. Only the countries ADR 0754 left without a usable record change.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-15.
Row: ADR 0768

## Spec changes

- specs/pop/SPEC.md State components, Headship rate h: a record with only both-sex rows is
  split in its group's sex pattern (ADR 0767), after any record by sex (ADR 0768).
- specs/pop/SPEC.md Pack tables, `econ_headship.arrow`: such a country's rows are its own
  (`fallback` false, its census `year`); the build log names each with the level of the group
  that gave its split. No column changes.

## Build notes

- A split country can serve another country's fallback (ADR 0755) like any record; it does not
  give another country's split, which uses records by sex only.
- The 7 names without age groups from 15 up stay unusable and named in the log.
- Check on the first rebuild: at least 50 economies with a record; the log's list of split
  countries matches the Total-only names above.

## Tests

- On the synthetic table: a both-sex record split in its subregion's pattern, each band's
  households kept; a nearer both-sex census loses to a census by sex; a record with one sex
  only stays unusable.
- The split: households kept per band, a band with no heads in the pattern, a clamped band.
- Data test (owner side): unchanged, at least 50 economies with a record.
