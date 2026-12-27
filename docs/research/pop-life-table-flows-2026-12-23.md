# The population kernel's band rates, ageing and infants against WPP 2000

Date: 2026-12-23
Issues: #1695, #1671

## Question

On the full pack rebuilt for #1673, ADR 0898's CDR criterion (within 0.5 per 1000 of WPP 2000,
measured as RFC 0554 says) put 113 of 224 countries outside. Which parts of the population
kernel cause the gap, measured rather than inferred, and which design closes it?

## Sources

- WPP 2024 abridged life tables, five-year population, demographic indicators (Deaths,
  Under5Deaths, InfantDeaths, Births, CDR, IMR), read owner-side from the fetch cache.
- WPP 2024 Methodology report, section I.A: since the 2022 revision WPP is "a framework defined
  by single years of age and one-year periods of time (1x1)"; inputs and outputs refer to
  1 January, vital rates to calendar years, published 1 July figures are the mean of the
  1 January values.
- Owner-side diagnostics on branch `claude/1695-kernel-effects`: `kernel_effects` (commits
  6e5e53f7, 479335b8, 7c73efd8, 81a97415) and `deaths_by_age` (f9305ea7, e28d11da), float
  copies of the kernel's 2000 year on the full pack's cohorts, no rounding, deaths over the
  year's mean persons.

## Findings

1. **January ageing moves the CDR most, in both directions (#1671).** Without rounding, the year
   with no ageing at all leaves 2 countries outside; with a fifth of each band moved on the
   January tick, 115; with a sixtieth moved every month, 26.
2. **The monthly rounding is a separate bias, fixed by RFC 0555** (40 countries moved by more
   than 0.5 per 1000).
3. **The kernel's band rate is not WPP's.** The kernel spreads the life table's five-year
   survival as a constant hazard, `h = -ln(l_{x+5} / l_x) / 5`. WPP's band rate is deaths over
   person-years, `m = d / L`. Under 5 they differ most: in Niger `m` is 5.9% above `h` for males
   (0.055872 against 0.052780) and 5.1% for females, in Sierra Leone 8.1% and 7.4%, in Germany
   0.3%. From 5 to 89 the two agree within a fraction of a percent; in the oldest bands they
   differ by up to 8%. On WPP's own population, `h` gives Niger a CDR 0.54 per 1000 below `m`.
4. **Five-year rates on a five-year population miss WPP's deaths, which are single-age.**
   WPP's own `m` on WPP's own 1 July population falls short of WPP's CDR by more than 0.1 per
   1000 in 53 of 222 countries (Afghanistan -0.59, Niger -0.45, Mali -0.37; above: Bhutan
   +0.20). Split by age, the shortfall is almost all under 5: Niger 5,320 deaths short under 5
   and 96 over above 5; Nigeria 32,794 short under 5 and 1,178 over above. A growing
   population has more infants among its under-5s than the life table's stationary `L` gives,
   and infants die at many times the rate of ages 1 to 4; a shrinking one has fewer. Only
   Afghanistan misses above 5 by more than 0.1 (2,685 deaths, 0.13 per 1000, inferred to be the
   same composition effect within older bands).
5. **The infant split with the old rates was a small part.** Splitting band 0 at WPP's IMR
   under the hazard rates cleared 2 of the 21 low countries (7c73efd8), because the rates were
   still `h`.
6. **Life-table rates, life-table exits and an age-0 group close it.** Run 4 (81a97415), each
   band dying at `m` and leaving at the life table's exit rate `l_{x+5} / L_x` a year (a twelfth
   a month on the month-start stock, deaths and exits together), with ages 0 and 1 to 4 apart
   (WPP's rows 0 and 1, age 0 leaving at `l_1 / L_0`), and January's age-0 stock the year's
   births times `L_0` per sex, capped at the band-0 persons: 0 countries too low, 1 too high
   (the Holy See, 697 persons, 12.74 against 12.23), 3 without a score. With age 0 started
   at the stationary share `L_0 : L_{1-4}` instead: 1 low, 1 high. Without the age-0 group: 2
   low, 1 high. The model's January under-5 deaths at twelve times the first month are
   132,283 in Niger against WPP's 134,131, 131,902 in Afghanistan against 133,112, 43,984 in
   Sierra Leone against 43,998 and 4,108 in Germany against 4,112.
7. **A stationary life table is reproduced exactly.** On a synthetic stationary table the
   float year with these rates, exits and starts gives the table's CDR within 2.2e-15; with
   exits at a fixed fifth it misses by 5.5e-3 (`the_life_table_year_keeps_a_stationary_population`).
   Deaths equal `m` times the stock only when deaths and exits are a twelfth of the annual
   rate on the month-start stock; an exponential conversion `1 - exp(-m/12)` misses the
   stationary CDR by 3e-3.
8. **Three countries have no score under the age-0 group:** the Netherlands Antilles, Sudan and
   Yugoslavia of 1 January 2000 (`PARTS`), whose infant rows WPP gives only for the parts.
   They take the parts' rows combined as `country_tables` combines the tables (ADR 0913),
   weighted by each part's persons of that sex, and their births summed.
9. **The Holy See is outside by 0.51 per 1000** in every variant with exits, and inside with
   no ageing at all (12.22). Its population is sustained by adult arrivals, not births; with
   697 persons, 0.51 per 1000 is 0.36 deaths. Inferred, not measured; the criterion's limit is
   not changed for it.

## Recommendation

Each age group dies at its life-table rate `m` (the kernel's Brass hazard times the national
table's `m / h` by band and sex, so the education gaps stay) and leaves for the next at the life
table's exit rate `l_{x+5} / L_x`, both a twelfth a month on the month-start stock, every month;
age 0 is its own group of the kernel's cells (22 groups: 0, 1 to 4, 5 to 9, ..., 100 and over),
started each run from the year's births times `L_0`, its rate `m_0` and its exit `l_1 / L_0`;
each cell's ageing remainder is carried as RFC 0555 carries deaths; a `PARTS` country takes its
parts' infant rows combined. Report the Holy See as outside, with its cause open.
