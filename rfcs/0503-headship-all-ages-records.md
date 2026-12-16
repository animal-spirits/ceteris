# RFC 0503. Headship from a record with only all-ages households

Status: accepted
Date: 2026-12-16
Design sections: 6.1, 8.7, 16; specs/pop/SPEC.md State components and Pack tables; ADRs 0721, 0754, 0755, 0767, 0768
Release: 1.0, P4 (#949 table 5, for #729)
Research: [Reading UN Demographic Yearbook table 50 into headship rates by five-year band](../docs/research/headship-table-2026-12-14.md)

## Summary

After RFC 0501 the owner-side check on the pinned table (ADR 0741) finds 46 economies with a
usable record, below RFC 0497's data test floor of 50. Seventeen names are unusable with "no age
groups from 15 up": their records hold households of all ages and no age groups (Azerbaijan,
Belgium, Benin, Bhutan, Chile, Cook Islands, Georgia, India, Malaysia, Nepal, New Caledonia,
Palau, Moldova, Seychelles, Singapore, South Africa and Uganda). Today they take their group's
rates whole (ADR 0755), which drops their own count of households. This RFC gives such a record
its group's age and sex pattern scaled to its own households, and says how the floor counts it.
These 17 economies rest on regional averages for the shape of headship by age and sex; only
their level is their own. Numbers are placeholders until the PR that writes the rows.

## Decisions

### D1. What does a record with only all-ages households give?

Options:

- A. Nothing, as now: the country takes its group's rates (ADR 0755) and its own households are
  not used.
- B. Indirect standardisation: the pattern of the group its fallback would take (ADR 0755's
  walk over records by sex, as ADR 0767's split) scaled so that the country's heads over its
  own WPP persons of the census year equal its households. By sex where the record has
  all-ages rows by sex, `h_{s,a} = p_{s,a} H_s / sum_a p_{s,a} P_{s,a}`; else one factor for
  both sexes, `H / sum_{s,a} p_{s,a} P_{s,a}`. Zero for a sex the pattern gives no heads;
  clamped to [0, 1] and counted. The row is the country's own (`fallback` false, its census
  `year`); the build log names each such country with the level of the group.
- C. The group's rates for the shape, the country's households by sex for the level, and a new
  `econ_headship.arrow` column marking the rows as scaled.

Recommendation: B. Antonio chose the regional fallback for these 17 with the floor kept at 50
("Do both", 2026-12-16), which A cannot meet. Scaling a standard schedule to a known total is
the indirect standardisation of Preston, Heuveline and Guillot (2001, Demography, ch. 2), used
where a population's total is measured and its age-specific rates are not; UN Manual VII (1973)
builds household projections from headship rates in the same way. B keeps every household the
census counted (the factor carries the country's own level) and borrows only what the record
lacks, from the same group A would borrow everything from. C carries the same rates
as B and adds a column no reader uses; the build log already names the scaled countries, so C
is rejected as a file format change with no reader (ADR 0353's spirit).

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-16; the
regional fallback and the floor of 50 are Antonio's, 2026-12-16.
Row: ADR 0771

### D2. How does the floor of 50 count these economies?

Options:

- A. An economy counts when its own households enter its rates: a record by age (ADR 0754), a
  record split by sex (ADR 0767) or a record scaled from all ages (D1). The log also prints how
  many have their own households by age.
- B. Only economies with their own households by age count; the 17 do not.
- C. Every pack country counts, fallback rows included.

Recommendation: A. The floor guards against a table read so badly that few countries' own
measurements reach the pack (RFC 0497 D5); a scaled record carries its own census count, as a
split record carries its own count by age. B would hold the floor at 46 and leave it unmet
with the rule Antonio chose; C makes the floor always true. The log line keeps the narrower
count in view, so a reader can see how many rates rest on a borrowed shape.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-16.
Row: ADR 0772

### D3. Which record is used when a country has both kinds?

Options:

- A. A record with households by age before one with only all-ages households; by sex before
  both sexes within each; then ADR 0754's order.
- B. ADR 0754's order over every kind: an all-ages census nearer 2000 beats one by age.

Recommendation: A, ADR 0768's rule extended: a record by age measures the shape, which an
all-ages record has to borrow. Only countries with no record by age change.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-16.
Row: ADR 0773

## Spec changes

- specs/pop/SPEC.md State components, Headship rate h: a record with only all-ages households
  takes its group's pattern scaled to them, after any record by age (D1, D3).
- specs/pop/SPEC.md Pack tables, `econ_headship.arrow`: such a country's rows are its own
  (`fallback` false, its census `year`); the build log names each with its group's level and
  counts them (D1, D2). No column changes.

## Build notes

- Pattern donors are records by sex only, as for a split (ADR 0767). A scaled country can serve
  another country's fallback (ADR 0755) like any record.
- A record with age groups for one sex and only all ages for the other is unusable and named.
- A record whose age groups have a gap or start above 15 stays unusable: it has age groups,
  and they cannot give rates (ADR 0754).
- Check on the first rebuild: at least 50 economies with a record; the log's list of scaled
  countries matches the 17 names above, less any whose record has no all-ages row.

## Tests

- On the synthetic table: an all-ages record by sex and one for both sexes take the region's
  pattern, keep their households (per sex, or in total), and are named in the report; a record
  by age beats a nearer all-ages one; ages for one sex and all ages for the other are unusable.
- The scaling: households kept, zero for a sex with no heads in the pattern, a clamped band.
- Data test (owner side): unchanged, at least 50 economies with a record.
