# RFC 0547. Mortality on each country's own 2000 life table, education levels that keep its deaths

Status: accepted
Date: 2026-12-22
Design sections: 6.2, 16; specs/pop/SPEC.md (State components, Pack tables, Run switch, Mortality); supersedes ADR 0718, amends ADR 0716
Release: 1.0, P4 (#1669, found closing #1653)
Research: [The Brass fit against WPP 2000: low-mortality countries, the standard and the education levels](../docs/research/brass-fit-low-mortality-2026-12-22.md)

## Summary

ADR 0718 fits each country's Brass slope and level by least squares on logit(1 - l_x) at ages 5
to 85 against WPP 2024's World 2000 table, and solves a level per education so the e15 gaps are
0, 1, 3 and 5 years with the population-weighted e15 equal to WPP's. On the CI pack the result
puts the 2000 crude death rate above WPP's in all 31 named countries, by 0.48 (CHN) to 5.24
(SWE) per 1000; band 45-49 dies at 0.39 to 1.03 of WPP's rate and band 85-89 at 1.06 to 2.12
times, while e0 lands within 2 years because the two errors offset (study, finding 1). Refits on
the World standard (death-weighted likelihood, log rates) pass no country on the criterion
fixed before the comparison: CDR within 0.5 per 1000, e0 within 0.5 years, bands 45-49 and
85-89 within 15 percent of WPP. The country's own WPP table as its standard does, once the
education levels are anchored on the 2000 deaths of each band rather than on the
population-weighted e15, which alone adds 0.16 to 0.94 per 1000 (study, finding 4). This RFC
decides the standard, the anchoring, the pack tables and the checks.

## Decisions

### D1. Which standard does a country's mortality use?

Options:

- A. WPP's World 2000 table by sex (ADR 0718), alpha and beta refitted by the Poisson
  likelihood of the country's WPP 2000 deaths by band: CDR RMSE 1.22 per 1000 on the 31
  countries, e0 off by up to 2.98 years, band 45-49 at 0.63 to 1.25 of WPP; 0 of 31 pass.
- B. A regional WPP standard: not measured (no regional tables in the pack); the Brass system's
  bias grows with the distance from the standard (Murray et al. 2003), so a region of mixed
  mortality keeps part of A's error.
- C. The country's own WPP 2024 abridged table for 2000 by sex on the 21 edges 0 to 100, radix 1,
  so beta is 1 and the national alpha 0 in 2000 and alpha keeps its role for change after 2000;
  a country without its own tables takes those of the WPP rows its cohorts use (ADRs 0734,
  0742), and a row without either is the World table at alpha 0 and beta 1 (ADR 0735's line).
- D. A model life table system (Murray et al.'s modified logit, Wilmoth et al.'s
  log-quadratic) from 5q0 and 45q15: built to estimate a table where none exists; WPP has one for
  every country with its own rows, so it adds error in 2000. Not measured.

Recommendation: C, because it reproduces WPP's 2000 schedule for every country and sex by
construction, keeps the relational form the SPEC moves alpha in, and needs no fit; A fails on
the shape, which two parameters cannot carry this far from the standard (study, finding 3).

Decision: C, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0895

### D2. How are the levels by education anchored?

Options:

- A. ADR 0718: e15 gaps of 0, 1, 3 and 5 years with the e15 averaged over persons aged 15 and
  over equal to WPP's. With D1's standard, 16 of 31 pass; the levels add 0.16 to 0.94 per 1000,
  since the average weights the young, most educated adults and deaths fall on the old, least
  educated ones.
- B. The same gaps and one common shift so the 2000 deaths at 15 and over equal the national
  table's: CDR within 0.05, 29 of 31 pass; band 45-49 at 0.82 (SWE) and 0.83 (CYP).
- C. A reference table per country and sex from age 15: alpha of education 0 is 0, the levels
  of education 1 to 3 give e15 (sexes weighted by the country's 2000 persons aged 15 and over)
  of education 0's plus 1, 3 and 5 years, and the reference's logit at each edge from 20 to 100
  is solved, band by band, so that on the country's 2000 cohorts the education mix's monthly
  risk in each band from 15-19 to 95-99 equals the national table's; reference and levels are
  iterated to a fixed point (levels within 1e-10). Below 15 the reference is the national table
  and bands 0 to 2 die at alpha 0 (as ADR 0718). 31 of 31 pass; band rates equal WPP's at every
  age and sex in 2000, and the population-weighted e15 ends 0.16 to 1.20 years above WPP's.

Recommendation: C, because the 2000 deaths by age and sex are what WPP observes and what the
run's first years must reproduce, the five-year gap between none and tertiary (KC et al. 2010;
Lutz et al. 2007) is kept exactly, and the population-weighted e15 is a period measure of no
cohort; B keeps the total but not the age profile.

Decision: C, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0896

### D3. What do the pack tables hold, and how does the CI pack's rest of world combine?

Options:

- A. `econ_mortality_standard` keyed (country, sex, age x = 0, 5, ..., 100) with `l`, D2's
  reference table (the national table to 15), and `e`, WPP's national life expectancy at x
  (reference only), one block per `econ_countries` row; `econ_mortality` keeps `beta` (1),
  `alpha` (0), `alpha_edu0` (0) to `alpha_edu3` and `e100_male`, `e100_female`, and `residual`
  becomes `rate_gap`, the largest relative gap between the 2000 band rates of D4 and WPP's. The
  CI subset builds the rest of world's rows with the builder's own functions from its members'
  summed cohorts and, per band and sex, the members' national hazards weighted by their persons,
  so its 2000 national deaths equal the sum of its members'.
- B. The same tables, the rest of world's `l` by the GDP-weighted mean of its members' (the
  subset's `mean` rule): its deaths are not its members', since l is not linear in deaths.

Recommendation: A, because a combined row should keep the quantity the decision keeps (deaths),
as ADR 0893 keeps interest over debt.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0897

### D4. What checks hold the tables to WPP?

Options:

- A. Build: for every country with its own tables, the kernel's 2000 monthly risk of each band
  and sex, education mix on its cohorts, equals the national table's within 1e-9 relative, the
  e15 gaps equal 0, 1, 3 and 5 years within 1e-9, or the build stops naming the country; the
  build logs `rate_gap` against WPP's mx and the largest country. Tests (fixture and owner-side
  full pack), with the study's criterion fixed before its comparison: CDR within 0.5 per 1000 of
  WPP's 2000 CDR, e0 by sex within 0.5 years of WPP's, and band rates at 45-49 and 85-89 by sex
  within 15 percent of WPP's mx, for every country with its own WPP rows.
- B. Build identities only.

Recommendation: A, because the identities hold the construction and the criterion holds it to
the data, which is the check that ADR 0718's residual test lacked.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0898

## Earlier decisions this touches

- ADR 0718: superseded by D1 and D2 (standard, fit and anchoring); its gaps (0, 1, 3, 5 years
  of e15) and national level below 15 carry into D2.
- ADR 0716: `econ_mortality_standard` gains the country key (D3).
- ADRs 0734, 0735, 0742: unchanged; the row a country takes now includes its standard.
- ADR 0723: unchanged (the open band at 1 / e100, flat across education).
- RFC 0483's test "each country's fitted Brass table reproduces its WPP 2000 l_x within the fit's
  reported residual" and its e15 test are replaced by D4.

## Follow-ups

- Implementation (one issue): the builder in `crates/ceteris-pack/src/econ/mortality.rs`, the
  reader in `crates/ceteris-econ-io/src/population.rs`, `Brass::std_l` per country in
  `crates/ceteris-econ/src/pop.rs`, the subset rule in `crates/ceteris-pack/src/subset.rs` and
  `config/subset_ci.toml`, the CI fixture rebuilt, D4's checks; goldens move as a reviewed event.
- Not decided here: what moves beta or the reference after 2000 (#1293 ties alpha to income).

## Spec changes

- 6.2: each country's standard is its own 2000 life table (ADR 0895).
- `specs/pop/SPEC.md` State components: Brass level and slope (ADRs 0895, 0896); Pack
  tables: `econ_mortality_standard` and `econ_mortality` (ADR 0897); Mortality: the country's
  standard, with the World table until the implementation lands (ADR 0895); Invariants: the 2000
  rates (ADR 0898). The Run switch paragraph describes the built section and changes with the
  implementation.
