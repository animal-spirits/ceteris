# How ADR 0898's e0 and band rates are measured under RFC 0556

Date: 2026-12-23. Issue #1707 (found under #1695). Feeds RFC 0558 (ADR 0923).

## Question

RFC 0556 (ADRs 0917 to 0921) changed the population kernel: each age group dies at its Brass
hazard times the national table's `m / h`, leaves every month at `l_{x+n} / L_x`, and age 0 is
a group of its own. ADR 0898's criterion holds the model to WPP 2000 on three measures: CDR
within 0.5 per 1000, e0 by sex within 0.5 years, bands 45-49 and 85-89 by sex within 15 percent
of mx. Do the criterion test's three figures measure the kernel that runs?

## Sources

- The kernel and the test on branch `claude/1695-life-table-kernel` at 0f7609d7 (draft PR
  #1708): `crates/ceteris-econ/src/pop.rs` (`Brass::monthly_q`, `Brass::annual_rate`, `Ageing`,
  `Cohorts::die_and_age`) and `crates/ceteris-calibrate/tests/mortality_wpp.rs` (`figures`,
  `year_cdr`), read on 2026-12-23.
- RFC 0554 (ADRs 0912, 0913) and RFC 0556 with its study
  ([pop-life-table-flows-2026-12-23.md](pop-life-table-flows-2026-12-23.md)).
- A synthetic life table built as the kernel's own stationary test builds one (Gompertz-Makeham
  survival, `q0` 0.14 and 0.12, `q14` 0.09 and 0.085, `e100` 1.6 and 1.9 by sex). No figure here
  comes from the full pack.

## Findings

1. **e0 and the band rates measure the model before RFC 0556.** `figures` takes each pack
   band's Brass monthly risk `q` (education mixed by the cohorts), holds the hazard
   `-12 ln(1 - q)` constant over the five years of the band, treats ages 0 and 1 to 4 as one
   band, and reports the band rate as `12 q`. The kernel that runs dies at
   `Brass::annual_rate`, that hazard times the rate factor `m / h`, and moves persons on at the
   exit rates of `Ageing`, with age 0 apart. Neither the factor, the exits nor the age-0 group
   enters e0 or the band rates. Only the CDR runs the kernel (ADR 0912).

2. **The stationary population of the kernel's flows is its life table.** Let group `a` die at
   `m_a` and leave at `x_a` a year, and let `l_a` persons enter it a year. In a stationary
   population inflow equals outflow, `l_a = L_a (m_a + x_a)`, so the group holds
   `L_a = l_a / (m_a + x_a)` persons and passes on `l_{a+1} = L_a x_a = l_a x_a / (m_a + x_a)`;
   the open group, with no exit, holds `l / m`. From one birth a year (`l_0 = 1`), e0 is
   `sum L_a`, the person-years lived per birth. The kernel's monthly step does not change this:
   a cell of `N` on the month-start stock loses `N (m + x) / 12` and gains `l / 12`, whose fixed
   point is the same `N = l / (m + x)`.

3. **It is exact for a kernel built from a life table.** Where `m = d / L` and
   `x = l_{x+n} / L`, `m + x = (d + l_{x+n}) / L = l_x / L`, so the stationary `L_a` is the
   table's `L_a`, each `l_{a+1}` the table's, and e0 the table's. This is the table that
   `the_kernel_keeps_a_stationary_life_table` reproduces with the kernel's integer flows
   (RFC 0556, within 1e-6 of the CDR). On the synthetic table the measure gives e0 55.532101819081
   and 59.580240477171 by sex, the table's to the twelfth decimal.

4. **The old measure misses that table.** On the same synthetic table `figures` as it stood
   gives e0 55.6375 against 55.5321 (male, 0.105 years high) and 59.6469 against 59.5802 (female,
   0.067 high): it spreads band 0-4's deaths evenly over five years where the table puts most in
   the first. Its band rate `12 q` is 1.083 and 1.046 times the table's `m` at 85-89 and within
   2e-4 at 45-49. These are the synthetic table's gaps, not a full-pack measurement.

5. **A group with neither deaths nor exits has no stationary population.** `m_a + x_a = 0`
   needs both zero. The builder's exit `l_{x+n} / L_x` is positive wherever anyone survives a
   group, and where `m` is zero it is `1 / n` (ADR 0918); the open group dies at
   `factor / e100 > 0`. So a built pack does not give it, and if it arises the group keeps
   everyone it receives, e0 has no finite value, and the measure stops with an error naming the
   group rather than returning an infinity or a zero.

6. **The education mix is the kernel's.** A cell's expected deaths are `N_e m_e / 12`, so the
   group's rate is the count-weighted mean of `m_e` over its education levels, exactly; a group
   takes the counts of its pack band (ages 0 and 1 to 4 both band 0-4's, where every level dies
   at the national level), and an empty band the builder's shares, as before. The exit rates do
   not depend on education.

## Alternatives rejected

- (a) Keep the Brass measure (`monthly_q` compounded over five-year bands, band rate `12 q`).
  It checks a rate the model no longer uses: on the synthetic table it is 0.1 years and 8
  percent off the kernel's own life table, so a country could pass or fail on the old model's
  arithmetic.
- (b) Simulate a cohort through the kernel month by month. It converges to the same e0, being
  the stationary population of the same flows, but needs a cohort followed to extinction (the
  open group alone keeps `exp(-1 / e100)` of its persons a year) or a truncated tail, and with the kernel's
  integer cells it adds rounding that the closed form does not have. It is slower and no more
  exact.

## Timing

Written on 2026-12-23, before any full-pack figure under RFC 0556 has been read: the kernel's
code PR (#1708) has not run owner-side on the full pack. The limits and the comparator do not
change; only the measure of e0 and the band rates does.

## Recommendation

Measure e0 by sex as the stationary population of the kernel's annual death and exit rates by
age group, education mixed by the run's counts, and the band rate held to WPP's mx as the
kernel's annual death rate of the groups making up the band; stop with an error where a
group's death and exit rates sum to zero.
