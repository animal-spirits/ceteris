# RFC 0554. ADR 0898's crude death rate is the kernel's year, and a split country is held to its parts

Status: accepted
Date: 2026-12-22
Design sections: 6.2; `specs/pop/SPEC.md` (Tests); amends ADR 0898
Release: 1.0, P4 (#1695; found under #1673)
Research: [How ADR 0898's crude death rate is measured](../docs/research/mortality-wpp-measure-2026-12-22.md)

## Summary

ADR 0898 holds every country with its own WPP rows to WPP 2000: CDR within 0.5 per 1000, e0 by
sex within 0.5 years, bands 45-49 and 85-89 by sex within 15 percent of mx. It does not say how
the model's CDR is measured, and the test took a year of monthly risk on the 1 January stock,
without ageing or births, over that stock. WPP's CDR is the year's deaths, newborns' included,
over the 1 July population. On the full pack rebuilt for #1673 that difference leaves 28
high-fertility countries 0.5 to 1.4 per 1000 below WPP, explained by the newborns' deaths to
within -0.11 to 0.32 per 1000 (study, finding 2), and Montserrat 0.74 below by the January
denominator of a very old population (finding 4); Sudan of 2000 is held to post-2011 Sudan's
rows (finding 3). This RFC fixes the measurement and the comparator. The limits do not change.

## Decisions

### D1. How is the model's 2000 CDR measured?

Options:

- A. As now: a year of each cell's monthly risk on the 1 January stock, no ageing, no births,
  over the January stock. Leaves out the newborns' deaths WPP counts and lets the old bands
  deplete; 29 countries outside the limit on the full pack, all below.
- B. The kernel's year as a run steps it: ticks 0 to 11, education and ageing on the ageing
  tick, then mortality and fertility each month, province by province at the country's tables
  (tempo drift and the progression elasticities zero, as a run's sections set them); the year's
  deaths per 1000 of the year's mean persons (the trapezoid of the thirteen month-boundary
  stocks), as WPP's is deaths over the 1 July population. The kernel's own rounding is in it.
- C. A with an analytic correction for the newborns' deaths and the denominator: an
  approximation of B that still is not the kernel.

Recommendation: B, because the criterion is about the kernel as it runs, and B measures what
WPP measures with the kernel's own steps; C approximates and A compares unlike quantities.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0912

### D2. What is a country of 1 January 2000 that WPP splits held to?

Options:

- A. As now: WPP's rows of the same ISO code. For Sudan that is post-2011 Sudan, while the
  pack's Sudan includes South Sudan and the builder's table is both parts'.
- B. Its parts (`PARTS`) combined as the builder combines them: the tables weighted by each
  part's WPP 2000 persons of that sex (`country_tables`), and the CDR as the parts' deaths over
  their 1 July persons.
- C. Leave it out of the criterion.

Recommendation: B, because it is the same entity the pack and the builder model, from WPP's own
figures; C drops countries the criterion covers.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0913

## Pass criterion

Unchanged from ADR 0898: CDR within 0.5 per 1000, e0 by sex within 0.5 years, bands 45-49 and
85-89 by sex within 15 percent of mx. This RFC is written before the test reruns on the full
pack under D1 and D2; the rerun's result, whatever it is, is reported against these limits.
Since RFC 0558 D1 (ADR 0923, 2026-12-23), e0 by sex and the band rates are measured on the
kernel's own flows: e0 of the stationary population of its death and exit rates, and the band
rate its annual death rate.

## Spec changes

- `specs/pop/SPEC.md`, Tests: the "Mortality reproduces WPP 2000" row names the measurement and
  the comparator.
- `spec/rows.toml`: the new row; ADR 0898 `status_by` it.

## Tests

- `the_kernel_year_counts_the_newborns_deaths`: on a synthetic high child-mortality country a TFR
  of 6 adds the births times band 0's monthly risk times 5.5 months to the year's deaths, within
  5 percent.
- `a_split_country_is_held_to_its_parts_combined`: the comparator of a `PARTS` country is the
  builder's combined table and the parts' deaths over their persons.
- `every_country_with_its_own_wpp_rows_meets_the_criterion` measures by D1 and D2, owner-side on
  the full pack (the WPP files are in the fetch cache there).
- `cdr_decomposition` (ignored, a diagnostic): prints the CDR over the January stock, over the
  year's mean persons and as the kernel's year, beside WPP's, for every country held.

## Follow-ups

- #1696: the kernel's monthly deaths and births round each cell with no residue, which biases
  small cells; a country can miss under D1 for that reason, and a fix moves the goldens.

## Correction

2026-12-22, after the full pack's rerun under D1 and D2: the newborns' deaths do not explain the
high-fertility gaps (the study's finding 2); 113 of 224 countries stayed outside the CDR limit.
D1 and D2 stand: they measure what WPP measures and compare the same entity. The study's
correction section gives the measured causes so far: the January ageing step (#1671), the
monthly rounding (#1696, RFC 0555), and an open gap in Afghanistan and 20 high-fertility
countries in Africa (#1695).
