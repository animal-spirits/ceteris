# RFC 0483. The population pack tables for 2000

Status: accepted
Date: 2026-12-13
Design sections: 6.1, 6.2, 6.3, 16; specs/pop/SPEC.md State components and Pack tables; ADRs 0031, 0032, 0033, 0050
Release: 1.0, P4 (#949 tables 1 to 5, for #729)
Research: [The population pack tables for 2000: cohorts, mortality, fertility, progression, headship](../docs/research/population-pack-tables-2026-12-13.md)

## Summary

`section.population` (#729) needs five 2000 tables in the pack: cohort counts, the Brass
mortality model, fertility quantum and tempo by education, education progression ratios and
headship rates. The pop SPEC names WCDE life tables and schedules (`wic-2023`) and IPUMS
microdata for them. Neither can serve: `wic-2023` starts in 2020 and is a validation source,
and `ipums-international` is excluded from the pack. This RFC fixes the table names and keys
and builds each table from sources the pack may bundle: the Wittgenstein reconstruction
(`wic-reconstruction`, already used for P2's education shares), UN WPP 2024 (`un-wpp`), the
Wittgenstein education differentials as published, and the UN Demographic Yearbook. Headship
by education has no open source; its education index carries one value, a marked shortcut.

## Decisions

### D1. What are the tables and their keys?

Options:

- A. Six tables, each at its natural key: `econ_cohorts` (province, age band 0..21, sex,
  education 0..3) persons `u64`; `econ_mortality_standard` (sex, band) l_std; `econ_mortality`
  per country beta, the national level and one level per education; `econ_fertility` (country,
  education) TFR and mean age at childbearing; `econ_progression` (country, sex, start band
  2..6) the ratios into education 1, 2 and 3; `econ_headship` (country, band, sex) h.
- B. #949's five names, with the mortality standard as rows of `econ_mortality`.
- C. Province-keyed fertility and mortality rows, as the SPEC's state table indexes them.

Recommendation: A. Each table holds one fact at one key, so no column repeats and no reader
splits rows by kind. Province fertility and mortality start at their country's values (the
SPEC's per-province offset is zero), so province rows would repeat each country's row about
twenty times on average.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0716

### D2. How are the 2000 cohort counts built?

Options:

- A. BPJresult (`wic-reconstruction`) 2000 by country, sex, age and code; under-15 and e1 to
  education 0 (none or in school), e2 and e3 to 1 (below secondary), e4 and e5 to 2
  (secondary), e6 to 3 (tertiary). Countries outside the reconstruction take their UN M49
  subregion's population-weighted shares by sex, band and education. Counts scale to WPP 2000
  population by country, sex and band, largest remainder. Each country's cells go to its
  provinces by largest remainder on the econ pack's pop shares: an adult level by the
  province's share of the country's `econ_pops` persons at the matching econ level (education 0
  and 1 both at econ level 0), the under-15 bands by the province's share of persons.
- B. The same, with a country's provinces taking the country's age and education mix at their
  population share.
- C. Education from Barro-Lee by country and five-year age, both sexes.

Recommendation: A. The reconstruction is the SPEC's source and is by sex, age and the six
codes; WPP fixes the totals as the SPEC requires; the econ pops already carry each province's
education mix (P2), so A keeps provinces' tertiary shares where P2 put them and B would flatten
them. Barro-Lee is by both sexes and older than 25 in its five-year groups. If V01 has no sex
column (unverified), the build fails with an error that names the missing column, and the
sex split becomes a new decision.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0717

### D3. How are the mortality standard, slope and levels built?

Options:

- A. l_std(sex, band) is WPP 2024's World abridged life table for 2000 by sex on the model's
  22 band edges, radix 1. logit(p) = ln(p / (1 - p)), as the SPEC writes it, without Brass's
  half. Per country, beta and the national alpha by ordinary least squares of
  logit(1 - l_x) on logit(1 - l_x^std) over ages 5 to 85 in five-year steps, both sexes pooled,
  from its WPP 2000 table. Per education, alpha is solved by bisection so that life expectancy
  at 15, averaged over sexes by the country's 2000 population at 15 and over, is E0 + g_e with
  g = (0, 1, 3, 5) years for education 0 to 3, and E0 such that the population-weighted mean
  over education equals the national e15 of WPP 2000 (KC et al. 2010; Lutz et al. 2007).
  Bands below 15 (0 to 2) use the national alpha at every education.
- B. The Brass general standard (unisex) with the same fits.
- C. Speringer et al.'s sex-specific gaps (men 6, women 4 years) with a sex index on alpha.

Recommendation: A. WPP's World table is sex-specific, covers 100 and over, and carries the
pack's licence, where the Brass general standard is unisex and its values were not readable
here. The three Wittgenstein sources agree on five years from none to tertiary (study finding
4); C would add a sex index the SPEC's alpha does not have, for a split that rests on one
working paper's sentence. Differentials start at 15, as in all three sources.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0718

### D4. How are fertility quantum and tempo by education built?

Options:

- A. Ratios to secondary: TFR_e = k R_e(T) with R = (1 + 0.85 w, 1 + 0.5 w, 1, 1) for education
  0 to 3, T the country's WPP 2000 TFR and w = min(1, max(0.12, (T - 1.5) / 1.5)); k so that the
  mean of TFR_e over education, weighted by the country's 2000 women aged 15 to 49 (D2), equals
  T. Mean age mu_e = m + d_e with d = (-2.0, -1.0, 0, +1.5) years and m so that the same
  weights, times TFR_e, give WPP's 2000 mean age at childbearing. Provinces take their country's
  values (the SPEC's offset is zero).
- B. Country ratios from DHS surveys of 1995 to 2005 where they exist, A elsewhere.
- C. No education differential: TFR_e = T, mu_e = WPP's mean age.

Recommendation: A. At w = 1 the ratios are Bongaarts's 57-survey values (none about 1.85,
primary 1.5 relative to secondary or more); w narrows them at low fertility to about 10 percent
for none, the lower bound KC et al. (2010) report for the Nordic countries; tertiary takes the
secondary ratio because the only source pools them. The mean-age offsets are the first-birth
gaps (2.4 to 4.0 years none to secondary or more in DHS; 1.5 years middle to high in EU-SILC),
an upper bound on the gap over all births, recentred so WPP's national mean holds. B needs DHS
tables whose licence could not be read, so they cannot enter the pack (ADR 0050). C drops the
education fertility differential ADR 0032 requires. The tertiary ratio and the mean-age offsets
are estimates and are labelled so in the table's notes.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0719

### D5. How are the progression ratios built?

Options:

- A. From BPJresult's 1995 and 2000 rows on D2's levels, by country and sex: for start band a
  (15-19 to 30-34 in 1995) and level k, with S_k the cohort's share at k or above,
  rho_k = (S_k(2000, a+1) - S_k(1995, a)) / (S_{k-1}(1995, a) - S_k(1995, a)), after dividing
  each 2000 count by its level's five-year survival from D3's tables; for start band 2 (10-14,
  unclassified) rho_k is the 2000 15-19 cohort's progression ratio S_k / S_{k-1}. A ratio is
  clamped to [0, 1]; the build reports how many were clamped. A zero denominator gives 0.
  Countries outside the reconstruction take their subregion's population-weighted ratios.
- B. The same without the survival correction.
- C. WCDE v3 SSP2 schedules for 2020, carried back.

Recommendation: A. It is the reconstruction's own transition model (transitions between 15
and 34, attainment carried after), read off its two rows nearest 2000. Without the correction
higher survival of the educated reads as progression. C dates from 2020 and is the validation
source. The ratios repeat the reconstruction's back-projection assumptions (study finding 5);
that is recorded, not corrected.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0720

### D6. Where do headship rates come from?

Options:

- A. UN Demographic Yearbook census table 50 (households by age and sex of head) from the
  census nearest 2000 within 1995 to 2005, over WPP population by band and sex in that year:
  h(country, band, sex), bands 0 to 2 zero, bands above the table's last open group at its
  value, clamped to [0, 1]. A country without such a census takes its M49 subregion's
  population-weighted h, else its region's. The education index carries the same h at every
  level: a marked shortcut, with an issue, until an open source by education exists. A new
  manifest entry `un-dyb` (UNdata terms: free copying and redistribution with citation).
- B. The UN household size and composition database: sex of head and four broad age groups.
- C. The Global Living Arrangements Database, by education.

Recommendation: A. It is the only open table by age and sex of the head; B's age groups (0-19,
20-64, 60+, 65+) overlap and cannot give five-year rates; C is built from IPUMS microdata and
its licence is not stated, so it cannot enter the pack under ADR 0050. No open source gives
headship by education, so the education index is flat and says so.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0721

## Spec changes

- specs/pop/SPEC.md State components: the Initialized from column of cohort count, Brass level
  and slope, fertility, progression and headship (D2 to D6).
- specs/pop/SPEC.md Pack tables (new): the six tables of D1 with keys, columns and sources.

## Build notes

- The WPP files and the DYB table are fetched owner-side; `fetch.toml` entries take their
  hashes then. The CI pack fixture needs the six tables (`subset.rs`).
- Unverified headers (study findings 1 and 2) are checked on the first build: the builder
  fails on a missing column rather than guessing.
- Headship by education is flat: a marked shortcut with its own issue.

## Tests

- Cohort counts sum to WPP 2000 by country, sex and band exactly, and over provinces to each
  country's cell exactly.
- Each country's fitted Brass table reproduces its WPP 2000 l_x at ages 5 to 85 within the
  fit's reported residual; the population-weighted e15 over education equals WPP's within 1e-9
  years; e15 gaps between levels equal g within 1e-9.
- Fertility: the education-weighted TFR and mean age equal WPP's within 1e-12 relative.
- Progression ratios lie in [0, 1].
- Every table's countries match `econ_countries` and every province `econ_provinces`.
