# RFC 0594. The cohorts are those of 1 January 2000

Status: accepted
Date: 2026-12-24
Design sections: 6.1; `specs/pop/SPEC.md` (State, cohort count); amends ADR 0717
Release: 1.0, P4 (#1695, #1703)
Research: [The population kernel's band rates, ageing and infants against WPP 2000](../docs/research/pop-life-table-flows-2026-12-23.md)

## Summary

A run starts on 1 January 2000, and `econ_cohorts` starts it on WPP's population of 1 July 2000. The first year then runs half a year late on an ageing population, and its deaths are held against WPP's calendar
year 2000. Montserrat (15.74 deaths per 1000 against 16.27) and the Holy See (12.97 against 12.23) miss ADR 0898's limit. This RFC starts the cohorts on 1 January.

## Evidence

`cdr_gap_sources` on the full pack (05fb6408, 2026-12-24) compares WPP's 2000 crude death rate with the kernel's float year from the pack's cohorts, and with WPP's own death rates on WPP's 1 July
2000 population, the middle of the year that WPP reports.

| Gap to WPP, per 1000 | kernel's year | on 1 July 2000 |
| --- | --- | --- |
| 31 countries of the CI pack, mean | +0.114 | +0.036 |
| their largest | +0.226 (Japan) | +0.078 (Malta) |
| Holy See | +0.51 | +0.13 |
| Montserrat | -0.48 | -0.08 |

- Every one of the 31 countries is above WPP, as a population half a year too old would be. About two thirds of the mean gap goes at the right date.
- Adding the year's net migrants does not explain it: the 31 countries' mean gap stays +0.100, and Montserrat moves to +0.38.
- The figures give the direction and the size, not the result on the new cohorts: the next full-pack build measures that against the unchanged limits.

## Decisions

### D1. Which date do the 2000 cohorts have?

Options:

- A. 1 January 2000, from WPP's own file of 1 January counts by five-year age group and sex (`WPP2024_Population1JanuaryByAge5GroupSex_Medium.csv.gz`, the licence of the 1 July file).
- B. 1 January 2000 as the mean of the 1 July counts of 1999 and 2000, at WPP's total of 1 January. It needs no new file, and smooths each band over two years, since WPP's 1 July counts are themselves
  means of two 1 January counts.
- C. As now, 1 July, with the criterion read half a year later, against the mean of WPP's 2000 and 2001. The run's dates, births and later comparisons with data would stay half a year off.

Recommendation: A, the exact counts. No parameter and no limit changes.

Persons that a calendar year's rates are per stay those of 1 July: the parts' weights in a split country's life table and fertility (ADRs 0738, 0941), and WPP's rates in ADR 0913. A country's share
of its WPP rows' births (ADR 0919) divides persons under 5 of the same date, now 1 January.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1036

## Spec changes

- `specs/pop/SPEC.md`, State: the cohort count's source.
- `spec/rows.toml`: ADR 1036; ADR 0717 `status_by` D1.
- `crates/ceteris-pack/config/fetch.toml`: the file's entry, pinned at the owner's next fetch together with the pack build that reads it. Until then a full build stops at the missing file.

## Tests

- `the_real_inputs_cover_every_pack_country` (`ceteris-pack`, on the fetch cache and a built pack): the pack's cohorts sum to the 1 January counts by country, sex and band.
- `every_country_with_its_own_wpp_rows_meets_the_criterion` on the full pack, owner-side, limits unchanged (ADRs 0898, 0940).

`econ_cohorts` and the tables solved on it move at the next full build. The goldens are Antonio's to bless.
