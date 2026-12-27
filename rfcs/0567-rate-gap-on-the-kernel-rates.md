# RFC 0567. The builder's rate gap compares the rates the kernel dies at

Status: accepted
Date: 2026-12-24
Design sections: 6.2; `specs/pop/SPEC.md` (Pack tables, `econ_mortality.arrow`); amends ADR 0897
Release: 1.0, P4 (#1710; a follow-up of RFC 0558)
Research: [How ADR 0898's e0 and band rates are measured under RFC 0556](../docs/research/pop-criterion-measure-2026-12-23.md)

## Summary

`econ_mortality` stores and the build logs `rate_gap`, the largest relative gap of a country's
2000 band death rates against WPP's (ADR 0897). It takes a band's rate as twelve times the monthly
Brass risk of the cohorts' education mix. Since RFC 0556 the kernel no longer dies at that rate: each
cell dies at its Brass hazard times the national `m / h` of its age group (ADR 0917). RFC 0558 moved
ADR 0898's criterion to the kernel's own rates and left this figure behind. This RFC moves it too, so
that the log describes the model that runs. No run, criterion or kept row reads the figure.

## Decisions

### D1. What does `rate_gap` compare with WPP?

Options:

- A. As now: `12 q` per band. It measures how far twelve months of risk lie from a central death rate,
  which the kernel corrects by `m / h`; the largest gap is in the old bands, where the two differ
  most, whatever the fit.
- B. The kernel's death rate by age group and sex: the mean, by the 2000 cohorts' persons, of each
  education level's hazard `h_e` times the group's `m / h`, against WPP's `m` of the group. Groups 0
  and 1 take band 0-4's cohorts and WPP's rows of ages 0 and 1; the open group `1 / e_100`. Groups
  without persons are left out. The World line's is at its one level. The rest of world's stays the
  largest of its members'.
- C. Drop the column: the gap is then small by construction, as `m / h` is the national table's own
  ratio and ADR 0898 holds the mix to the national risk. The build would lose its one check of the
  finished rows against WPP's `m`, across factor, levels and cohorts together.

Recommendation: B. What remains is the spread of the education levels' hazards about the mix (the
mean of `-12 ln(1 - q_e)` against that of the mean risk) and any fault in the factors, which A hides
under a difference the model does not have.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0958

## Spec changes

- `specs/pop/SPEC.md`, Pack tables: `rate_gap` of `econ_mortality.arrow` (ADR 0958).
- `spec/rows.toml`: ADR 0958; ADR 0897 `status_by` D1.

## Tests

- `the_kernel_reproduces_the_built_national_risks` (`ceteris-calibrate`): the stored figure is the
  largest gap of the kernel's own `Brass::annual_rate` on the same cohorts, within 1e-12.
- `a_country_on_its_own_table_reproduces_its_band_risks_and_gaps`: below 0.01 on the synthetic
  country, where A gives up to 0.15, and about 1 once one group's factor is doubled.
- The World line's is zero within 1e-9.

The code goes on the kernel branch of #1708, whose `mortality_wpp` no longer reads the old rate, so
that one rebuild of the full pack carries it. `econ_mortality`'s digests move at that rebuild, which
RFC 0564 moves anyway; the pack goldens are Antonio's to bless.
