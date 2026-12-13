# The population pack tables for 2000: cohorts, mortality, fertility, progression, headship

Date: 2026-12-13. Issue #949 (tables 1 to 5), for #729 (`section.population`). Read only the
sources named here; "unverified" marks what was not read on a page this session.

## Question

`specs/pop/SPEC.md` (state table) names the 2000 sources of the five population tables. Two of
them cannot serve: `wic-2023` (WCDE v3) starts in 2020 and is a validation source, and
`ipums-international` is excluded from the pack (no redistribution). Which open sources give each
table for 1 January 2000, how is each table built, and what has to be a marked shortcut?

## Findings

### 1. What the existing readers and sources give

1. `read_wic` (`crates/ceteris-pack/src/read/people.rs`) reads `BPJresult_AGE_V01.csv`
   (`wic-reconstruction`, CC BY 4.0, pinned in `fetch.toml`) on columns `Time`, `agest`,
   `region` (`reg<M49>`), `edu`, `pop`, and maps e1-e3, e4-e5, e6 to three adult levels. It sums
   every row of a region, so it does not show whether the file has a sex column.
2. `read_wpp` reads `WPP2024_TotalPopulationBySex.csv.gz` (`un-wpp`, CC BY 3.0 IGO) for 2000
   totals.
3. The reconstruction behind BPJresult (Speringer, Goujon, KC et al. 2019, VID WP 2019/02,
   https://www.oeaw.ac.at/fileadmin/subsites/Institute/VID/PDF/Publications/Working_Papers/WP2019_02.pdf):
   by sex, five-year ages 0 to 100+, 1950 to 2015 in five-year steps, no education split below
   age 15 (p. 8 fn. 13), codes e1 no education, e2 incomplete primary, e3 primary, e4 lower
   secondary, e5 upper secondary, e6 post-secondary (p. 14). The sex column, the under-15 code
   and the units of V01 are unverified; `sources.toml` records 147 countries for V01 and about 50
   small states to impute.

### 2. UN WPP 2024 files for 2000 (`un-wpp`)

From https://population.un.org/wpp/assets/downloads.json, same base URL as the pinned file and
the same CC BY 3.0 IGO notice:

- `WPP2024_Life_Table_Abridged_Medium_1950-2023.csv.gz`: abridged life tables to age 100 by sex
  and both sexes, lx on a radix of 100,000.
- `WPP2024_Demographic_Indicators_Medium.csv.gz`: TFR (births per woman) and mean age at
  childbearing (years), 1950 to 2100.
- `WPP2024_PopulationByAge5GroupSex_Medium.csv.gz`: population on 1 July by five-year age and sex.
- Columns read on the page: `ISO3_code`, `Variant`, `Time`, `MidPeriod`, `AgeGrpStart`,
  `AgeGrpSpan`. Unverified: `SexID`/`Sex`, `lx`, `TFR`, `MAC`. The abridged life table may pass
  the reader's 256 MiB expanded bound (estimate): stream and keep `Time == 2000`.
- A 19 January 2026 update revised Togo's counts, not its rates.

### 3. The mortality standard

- The Brass general standard (Brass 1971; UN Manual X, 1983, Table 2 p. 19) is a single
  schedule; its values were not read. Later practice uses sex-specific standards: Murray et al.
  (2003, Population Studies 57(2), doi:10.1080/0032472032000097083) average 1,802 sex-specific
  tables, to age 85 only.
- WPP's World table for 2000 by sex is sex-specific, runs to 100+ on the model's 22 bands and has
  the pack's licence. Each country's level and slope then fit to its own WPP 2000 table.
- Convention: Brass writes Y = 0.5 ln((1 - l)/l) (Rodriguez,
  https://grodri.github.io/demography/relationallogit); the SPEC writes logit(1 - l_x) without
  the half. The slope is unaffected; alpha in the SPEC's units is twice Brass's.

### 4. Education mortality differentials

Three Wittgenstein sources agree on five years of life expectancy at age 15 (e15) from no
education to tertiary:

- KC et al. (2010), Demographic Research 22(15), section 4.3: relative to secondary, none -3,
  primary -2, tertiary +2 years of e15; no differential below 15; the population-weighted mean
  e15 equals the UN's.
- Lutz, Goujon, KC and Sanderson (2007), Vienna Yearbook, pp. 211-212: +1 none to primary, +2
  primary to secondary, +2 secondary to tertiary, from about age 15, anchored to the UN e15.
- Speringer et al. (2019), p. 29: 6 years for men and 4 for women between e1 and e6 (mean 5),
  converging to zero by 1950.

On the model's levels (none, below secondary, secondary, tertiary) that is +0, +1, +3, +5 years
of e15 relative to none.

### 5. Progression ratios

The reconstruction carries attainment along cohort lines with transitions only between ages 15
and 34 (Speringer et al. 2019, pp. 29-33; Lutz et al. 2007, pp. 214-218, attainment progression
ratios). From its 1995 and 2000 rows, with S_k the share of a cohort at level k or above,

    rho_k = (S_{k+1}(2000, a+1) - S_{k+1}(1995, a)) / (S_k(1995, a) - S_{k+1}(1995, a))

for start bands 15-19 to 30-34. Caveats: the reconstruction built 1995 from 2000-era
cross-sections, so the ratios repeat its own assumptions; education-specific survival biases
them upward unless removed (finding 4 gives the survival); the step into 15-19 starts from the
unclassified under-15 group, so it is a distribution, the 2000 15-19 shares, not a ratio.

### 6. Headship

- The UN Database on Household Size and Composition (2022 report CC BY 3.0 IGO; data licence on
  the 2026 page unverified) gives the sex of the head and its age only as 0-19, 20-64, 60+, 65+.
- UN Demographic Yearbook census table 50 (households by age and sex of head, 1995 onward) with
  WPP population by age and sex gives h(age, sex) directly
  (https://unstats.un.org/unsd/demographic-social/products/dyb/dybcensusdata.cshtml); UNdata's
  terms allow copying and redistribution with citation (https://data.un.org/Host.aspx?Content=UNdataUse).
  Country coverage near 2000 is unverified.
- No openly licensed table of headship by education was found. The one candidate, the Global
  Living Arrangements Database (Galeano and Esteve 2025, Scientific Data 12:1483), is built from
  IPUMS microdata, its data licence is not stated, and whether it identifies the head is
  unverified.

### 7. Fertility by education

- KC et al. (2010), section 4.2: fixed TFR ratios between education groups from DHS, WFS,
  censuses and IPUMS for about 100 countries, no table printed; the gap between the highest and
  lowest group is 10 percent or less in some Nordic countries and 50 percent or more in many
  developing ones; the secondary group is anchored so births match the UN. Lutz et al. (2007)
  reconstruct backwards and use no fertility differentials.
- Bongaarts (2003), Population Studies 57(3), 57 DHS surveys
  (https://knowledgecommons.popcouncil.org/departments_sbsr-pgy/1727): TFR for no schooling,
  primary and secondary or more of 7.68, 6.38, 4.33 before the transition and 3.99, 3.13, 2.09
  late in it, so about 1.8 to 1.9 for none and 1.5 for primary relative to secondary or more.
  Read from a partly garbled copy.
- No open country table of TFR by education for 2000 was reachable: the DHS indicator API and
  terms page refused, so its licence is unverified; the WCDE explorer's `etfr` and `emacb` have
  a custom licence and an unconfirmed range before 2015 (https://iiasa.ac.at/models-tools-data/wcde).
- Timing: in DHS surveys of 1990 to 2002 the median age at first birth of women with no
  education and with secondary or more differs by 2.4 to 4.0 years by region (Westoff 2003, DHS
  CR5, Table 7.2, https://www.dhsprogram.com/pubs/pdf/CR5/CR5.pdf; regional means approximate);
  in Europe (EU-SILC 2003 to 2011) the mean age at first birth is 27.0, 29.5 and 31.0 years for
  low, middle and high education. No source of mean age over all births by education was found;
  the gap over all births is smaller than the first-birth gap where fertility is high.

## Conclusions

1. Cohorts: BPJresult 2000 by country, sex, age and level, scaled to WPP 2000 by country, sex
   and age by largest remainder, then to provinces by the econ pack's pop shares. Countries
   outside the reconstruction take their M49 subregion's population-weighted shares.
2. Mortality: l_std(sex, band) from WPP World 2000; beta and the national alpha per country by
   least squares on the logits of its WPP 2000 tables, both sexes; alpha per adult level solved
   so the e15 gaps of finding 4 hold and the population-weighted e15 equals WPP's.
3. Fertility: ratios relative to secondary from Bongaarts (2003) at high national TFR,
   narrowed toward KC et al.'s low-fertility bound below it, tertiary pooled with secondary as
   the source pools them; scaled so the weighted TFR equals WPP's; mean ages shifted by the
   first-birth gaps and recentred on WPP's mean age.
4. Progression: the ratio of finding 5 from BPJresult 1995 and 2000, survival removed with the
   finding 4 tables, clamped to [0, 1] with the count clamped reported.
5. Headship: h(country, age, sex) from DYB table 50 over WPP population; the education index
   carries the same value at every level, a marked shortcut with an issue, until an open source
   exists.
6. `wic-2023` stays a validation source; `ipums-international` stays out.
