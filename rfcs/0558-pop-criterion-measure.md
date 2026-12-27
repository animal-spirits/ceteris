# RFC 0558. ADR 0898's e0 and band rates are measured on the kernel's own flows

Status: accepted
Date: 2026-12-23
Design sections: 6.2; `specs/pop/SPEC.md` (Tests); amends ADR 0898
Release: 1.0, P4 (#1707; found under #1695)
Research: [How ADR 0898's e0 and band rates are measured under RFC 0556](../docs/research/pop-criterion-measure-2026-12-23.md)

## Summary

RFC 0556 (ADRs 0917 to 0921) made the population kernel die at each group's Brass hazard times
the national table's `m / h` and leave every month at `l_{x+n} / L_x`, with age 0 apart. ADR
0898's criterion test still computes e0 and the band rates from the Brass monthly risk spread
over five-year bands (band rate `12 q`), which is the model before RFC 0556; only the CDR runs
the kernel (ADR 0912). On a synthetic life table the old measure is 0.105 years high on e0 and
8 percent high at 85-89 against the table the kernel reproduces (study, finding 4). This RFC
measures e0 and the band rates on the kernel's own rates. The limits and the comparator do not
change.

## Decisions

### D1. How are the model's 2000 e0 and band rates measured?

Options:

- A. As now: each pack band's Brass monthly risk, education mixed by the cohorts, compounded at
  a constant hazard over the band's five years, ages 0 and 1 to 4 one band, the open band at its
  rate; the band rate `12 q`. Checks a rate the model no longer uses.
- B. The stationary population of the kernel's flows. For each sex, each kernel group `a` dies
  at `m_a`, its `Brass::annual_rate` (rate factor times Brass hazard) mixed over education by
  the run's counts of its pack band (the builder's shares for an empty band, as now), and
  leaves at `x_a`, its exit rate. From `l_0 = 1`, `L_a = l_a / (m_a + x_a)` and
  `l_{a+1} = l_a x_a / (m_a + x_a)`; the open group holds `l / m`; e0 is `sum L_a`. Where
  `m_a + x_a = 0`, which arises only with no exit, the measure is an error naming the group.
  The band rate held to WPP's mx is `m_a` of the kernel groups making up 45-49 and 85-89.
- C. A cohort simulated monthly through the kernel to extinction: the same e0 as B, slower, and
  with the kernel's integer rounding in it.

Recommendation: B, because it is exact for the kernel: its stationary population is the life
table that the kernel's stationary test reproduces (study, findings 2 and 3), it reads the
kernel's own `annual_rate` and exit rates rather than a second formula, and it fails loud where
no stationary population exists. A measures the old model, and C approximates B.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0923

## Pass criterion

Unchanged from ADR 0898: CDR within 0.5 per 1000, e0 by sex within 0.5 years, bands 45-49 and
85-89 by sex within 15 percent of mx, measured for the CDR as ADRs 0912 and 0913 say. D1 changes
how a fixed criterion is measured, not its limits. It is decided on 2026-12-23, before any
full-pack figure under RFC 0556 has been read (the kernel's code, #1708, has not run owner-side
on the full pack), so it is not a change made after seeing results. The full pack's figures,
whatever they are, are reported against these limits.

## Spec changes

- `specs/pop/SPEC.md`, Tests: the "Mortality reproduces WPP 2000" row names the measure of e0
  and the band rates and the new tests (ADR 0923).
- `rfcs/0554-mortality-wpp-measure.md`, Pass criterion: a note that e0 and the band rates are
  measured by D1 here.
- `spec/rows.toml`: the new row; ADR 0898 `status_by` adds RFC 0558 D1.

## Tests

- `a_stationary_population_of_a_known_table_gives_its_e0`: a kernel dying at a known life
  table's `m` and leaving at its `l_{x+n} / L_x` gives the table's e0 within 1e-9 years by sex
  and its band rates `m` within 1e-12 relative; under A it is 0.105 years off.
- `a_group_with_neither_deaths_nor_exits_is_an_error`: a group below the open one with no
  deaths or exits, and the open group at no deaths, each stop the measure naming the group.
- `a_built_pack_meets_the_criterion_and_a_spoilt_one_does_not` measures by D1.
- Owner-side: `every_country_with_its_own_wpp_rows_meets_the_criterion` on the full pack.

## Follow-ups

- ADR 0897's `rate_gap`, a figure the builder logs, still compares `12 q` with WPP's mx. It is
  not ADR 0898's criterion and is not changed here.
