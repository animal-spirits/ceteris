# The Brass fit against WPP 2000: low-mortality countries, the standard and the education levels

Date: 2026-12-22. Issue #1669 (found closing #1653). Feeds RFC 0547.

## Question

With per-country mortality on (#1653), the CI pack's first-year crude death rate (CDR) in
low-mortality countries is well above 2000 rates: USA 12.1, DEU 14.5, JPN 11.3, ITA 14.5 per
1000 in the kernel's first year, against values of about 8.5, 10.2, 7.7 and 9.8 the issue
recalled without reading them. The issue names the ADR 0718 fit (least squares on
logit(1 - l_x) at ages 5 to 85, both sexes pooled, against WPP 2024's World 2000 table) as the
likely cause, through slopes of 1.4 to 1.7. Is the claim right, by how much, and which way of
building the 2000 mortality tables meets WPP 2024's own 2000 figures?

## Data

- WPP 2024, 2000, both sexes, read through Our World in Data's grapher exports (OWID cites "UN,
  World Population Prospects (2024)", with the January 2026 interim update for Togo; CC BY 3.0
  IGO, the `un-wpp` source of `crates/ceteris-pack/config/sources.toml`, already registered,
  `policy = "bundle"`):
  - deaths by five-year age group 0-4 to 100+:
    `https://ourworldindata.org/grapher/annual-deaths-by-age.csv?v=1&csvType=filtered&useColumnShortNames=true&time=2000&country=...`
    (columns `deaths__sex_all__age_<band>__variant_estimates`; metadata
    `https://ourworldindata.org/grapher/annual-deaths-by-age.metadata.json`, citation WPP 2024);
  - CDR: `https://ourworldindata.org/grapher/crude-death-rate.csv?...&time=2000`
    (`death_rate__sex_all__age_all__variant_estimates`);
  - e0: `https://ourworldindata.org/grapher/life-expectancy-unwpp.csv?...&time=2000`
    (`life_expectancy__sex_all__age_0__variant_estimates`).
- OWID's `annual-death-rate-by-age-group` chart is the Human Mortality Database, not WPP
  (its metadata), and was not used.
- The pinned WPP files (`fetch.toml`: `WPP2024_Life_Table_Abridged_Medium_1950-2023.csv.gz`,
  `WPP2024_Demographic_Indicators_Medium.csv.gz`, `WPP2024_PopulationByAge5GroupSex_Medium.csv.gz`
  at `https://population.un.org/wpp/assets/Excel%20Files/1_Indicator%20(Standard)/CSV_FILES/`)
  were not reachable from this session (population.un.org and api.worldbank.org refused by the
  network policy), so WPP's national life tables by sex were not read.
- The CI pack fixture (`tests/fixtures/pack-ci`, main 4f34c1e5): `econ_mortality` (the built
  alpha, beta, levels by education, e100 and fit residual), `econ_mortality_standard` (WPP World
  2000 by sex) and `econ_cohorts` (persons by province, band, sex and education, WPP 2000 by
  ADR 0717).

Denominators are the pack's persons. The check that the transcription and the denominators
agree: WPP deaths over the pack's persons reproduce WPP's CDR within 0.3 percent in 30 of 31
countries; Cyprus is 15.2 percent high because the pack's northern Cyprus takes part of CYP's
WPP rows (ADR 0742), so CYP's deaths are scaled by its ratio. A both-sex life table from those
rates (constant hazard per band, open band at 1 / m) reproduces WPP's e0 within 0.14 years in
every country (method floor).

## Pass criterion

Fixed before any option was fitted or compared (written 2026-12-22 05:22 UTC; only the issue's
figures had been read):

- C1: CDR within 0.5 per 1000 of WPP 2024's 2000 CDR;
- C2: e0, both sexes, within 0.5 years of WPP's;
- C3: the both-sex death rate of bands 45-49 and 85-89 within 15 percent of WPP's (2000 deaths
  over the pack's persons in the band);

for each of the 31 named countries of the CI pack, on the pack's 2000 cohorts, with the table as
the kernel applies it (national level below 15, the level by education from 15, monthly risk
`1 - (l_{a+1} / l_a)^(1/60)`, open band at 1 / e100). An option passes when every country meets
all three. RMSE is reported and does not decide.

## Findings

### 1. The claim holds: the fit is too steep, and the CDR is 0.5 to 5.2 per 1000 high

On the CI pack's own `econ_mortality` rows (option A in the table), the CDR is above WPP's in
every country, by +0.48 (CHN) to +5.24 (SWE) per 1000, RMSE 3.34. The fitted slopes are 1.44 to
1.74 in the 30 European, US and Japanese rows and 1.16 in China; the logit residuals are 0.16 to
0.44 (0.05 in China). Band 45-49 dies at 0.39 to 0.92 of WPP's rate (CHN 1.03), band 85-89 at
1.22 to 2.12 times. e0 lands within -2.04 (JPN) and +0.40 years because the two errors offset,
which is why the fit looked right on e0. Only CHN meets C1; no country meets all three.

The education levels add their own share: the kernel CDR (levels by education) less the CDR at
the national level for all ages is -1.20 (JPN) to +1.46 (EST) per 1000.

USA, for the issue's figures: 11.59 per 1000 on the 2000 cohorts (the kernel's first year reads
12.1 with month-0 ageing, #1653), WPP 8.61; band 45-49 at 2.00 per 1000 against 3.52; band
85-89 at 228 against 126 (both sexes). The issue's recalled 2000 CDRs were close: WPP has 8.61,
10.30, 7.83 and 9.75.

### 2. Why: a World standard is far from these populations

The World 2000 standard has l_5 of 0.922 (male) and 0.927 (female). For a low-mortality country
logit(1 - l_x) is not linear in the World's: Murray et al. (2003, Population Studies 57(2),
165-182) find that the Brass system "show[s] systematic bias in [its] predictive ability as
mortality levels depart from the standard", the error at each age tied to child and adult
mortality relative to the standard; Rodriguez's notes on the relational logit add that lack of
fit "is noticed at the young and old ages". Ordinary least squares on 34 equally weighted points
fits the many young-adult edges where l_x is near 1 and tilts the line, so the extrapolation
past the middle ages overstates old-age mortality, where deaths concentrate.

### 3. No two-parameter fit on the World standard passes

Refitting alpha and beta per country on the same standard, both sexes:

| Option | Fit | Pass | CDR RMSE | max abs CDR gap | e0 RMSE | max abs e0 gap |
| --- | --- | --- | --- | --- | --- | --- |
| A | ADR 0718 as built (pack rows) | 0/31 | 3.34 | 5.24 | 0.90 | 2.04 |
| B | Poisson likelihood of WPP deaths by band, ages 0 to 99 (death-weighted) | 0/31 | 1.22 | 1.88 | 1.61 | 2.98 |
| C | least squares on log band death rates, ages 5 to 99 | 0/31 | 2.29 | 4.27 | 1.00 | 1.69 |

B brings the CDR at the national level within 0.5 in most countries but cannot hold e0 and band
45-49 at the same time (45-49 at 0.63 to 1.25 of WPP); C sits between A and B. Two parameters on
a standard this far away cannot carry the shape, as finding 2 predicts.

### 4. The country's own WPP table as the standard meets C1 to C3 once the education levels conserve deaths

Option D takes each country's WPP 2000 table by sex as its standard, so alpha 0 and beta 1
reproduce WPP in 2000 and alpha keeps its role for change after 2000 (SPEC: it holds its 2000
level until #1293). The national tables by sex were not read (Data), so for this measurement each
band's both-sex WPP rate is split by sex with the World table's male-to-female hazard ratio,
keeping both-sex deaths on the pack's persons; e0 is then the birth-weighted mean of the two
sexes. That approximation costs up to 0.47 years of e0 (EST, LVA); the build reads WPP's own
tables by sex and does not have it.

How the education levels are anchored decides whether D passes:

| Variant | Education anchoring | Pass | CDR RMSE | max abs CDR gap | 45-49 ratio |
| --- | --- | --- | --- | --- | --- |
| D-E1 | ADR 0718: e15 gaps 0, 1, 3, 5 years, population-weighted e15 equal to WPP's | 16/31 | 0.53 | 0.90 | 0.95 to 1.09 |
| D-E2 | the same gaps, one common shift so 2000 deaths at 15 and over equal the national table's | 29/31 | 0.03 | 0.05 | 0.82 to 0.99 |
| D-E3 | the same gaps against a reference table solved per country and sex so the 2000 education mix reproduces each band's national rate from 15 | 31/31 | 0.03 | 0.05 | 1.000 |

Under D-E1 the national level alone reproduces WPP's CDR within 0.05, and the education levels
add +0.16 to +0.94 per 1000: anchoring on e15 averaged over persons aged 15 and over weights the
young adults, who are the most educated, while deaths fall on the old, who are the least, and the
risk is convex in alpha. The population-weighted e15 is a period life-table measure of no actual
cohort, so matching it does not keep the population's deaths. D-E2 keeps total adult deaths but
not their age profile (SWE 0.82, CYP 0.83 at 45-49). D-E3 keeps both: the 2000 kernel reproduces
WPP's band rates at every age and sex by construction, the gaps between levels are exactly 0, 1,
3 and 5 years of e15, and the population-weighted e15 ends 0.16 to 1.20 years above WPP's (the
quantity that ADR 0718 matched and that is not observed). The remaining CDR gap of -0.03 to
-0.05 is the monthly compounding of the kernel's risk.

Per country (A: the pack's rows; B: Poisson refit; E: D-E3):

| Country | beta (A) | logit residual (A) | WPP CDR | A CDR | B CDR | E CDR | WPP e0 | A e0 | B e0 | E e0 | A 45-49 | A 85-89 | B 45-49 | B 85-89 | E 45-49 | E 85-89 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| AUT | 1.55 | 0.32 | 9.63 | 13.00 | 10.71 | 9.59 | 78.23 | 77.12 | 76.88 | 77.99 | 0.56 | 1.66 | 0.82 | 1.15 | 1.00 | 0.99 |
| BEL | 1.55 | 0.32 | 10.27 | 14.36 | 11.77 | 10.23 | 77.77 | 76.74 | 76.44 | 77.56 | 0.54 | 1.71 | 0.81 | 1.19 | 1.00 | 0.99 |
| BGR | 1.55 | 0.20 | 14.39 | 16.86 | 15.43 | 14.34 | 71.58 | 71.77 | 70.20 | 71.37 | 0.60 | 1.25 | 0.78 | 1.05 | 1.00 | 0.99 |
| CHN | 1.16 | 0.05 | 6.13 | 6.61 | 6.64 | 6.11 | 72.29 | 72.12 | 72.18 | 72.20 | 1.03 | 1.06 | 1.08 | 1.10 | 1.00 | 0.99 |
| CYP | 1.56 | 0.22 | 6.62 | 9.04 | 7.97 | 6.59 | 77.90 | 77.13 | 77.27 | 77.89 | 0.66 | 1.66 | 0.92 | 1.30 | 1.00 | 0.99 |
| CZE | 1.74 | 0.35 | 10.66 | 13.55 | 11.35 | 10.63 | 74.98 | 74.67 | 73.22 | 74.73 | 0.49 | 1.62 | 0.80 | 1.12 | 1.00 | 0.99 |
| DEU | 1.60 | 0.33 | 10.29 | 13.64 | 11.03 | 10.26 | 78.06 | 76.93 | 76.33 | 77.80 | 0.51 | 1.76 | 0.79 | 1.13 | 1.00 | 0.99 |
| DNK | 1.63 | 0.33 | 10.85 | 15.08 | 11.99 | 10.81 | 76.81 | 75.99 | 75.25 | 76.67 | 0.53 | 1.93 | 0.85 | 1.25 | 1.00 | 0.99 |
| ESP | 1.51 | 0.32 | 8.68 | 12.28 | 9.99 | 8.66 | 79.41 | 78.08 | 77.97 | 79.18 | 0.55 | 1.81 | 0.83 | 1.20 | 1.00 | 0.99 |
| EST | 1.63 | 0.44 | 13.18 | 17.75 | 14.87 | 13.14 | 71.01 | 71.24 | 68.08 | 70.60 | 0.41 | 1.73 | 0.64 | 1.20 | 1.00 | 0.99 |
| FIN | 1.63 | 0.41 | 9.54 | 13.65 | 11.01 | 9.50 | 77.67 | 76.62 | 76.22 | 77.41 | 0.47 | 1.77 | 0.75 | 1.19 | 1.00 | 0.99 |
| FRA | 1.51 | 0.38 | 8.97 | 13.06 | 10.38 | 8.94 | 79.04 | 77.58 | 77.63 | 78.82 | 0.44 | 1.92 | 0.70 | 1.20 | 1.00 | 0.99 |
| GBR | 1.56 | 0.27 | 10.45 | 14.03 | 11.47 | 10.41 | 77.85 | 76.84 | 76.46 | 77.67 | 0.63 | 1.80 | 0.94 | 1.21 | 1.00 | 0.99 |
| GRC | 1.53 | 0.27 | 9.73 | 13.27 | 11.15 | 9.70 | 78.44 | 77.48 | 77.16 | 78.29 | 0.62 | 1.67 | 0.91 | 1.20 | 1.00 | 0.99 |
| HRV | 1.67 | 0.28 | 12.16 | 15.05 | 13.31 | 12.12 | 74.00 | 73.90 | 72.48 | 73.78 | 0.55 | 1.45 | 0.79 | 1.13 | 1.00 | 0.99 |
| HUN | 1.67 | 0.38 | 13.23 | 17.48 | 14.61 | 13.19 | 71.76 | 72.06 | 69.28 | 71.53 | 0.39 | 1.63 | 0.63 | 1.15 | 1.00 | 0.99 |
| IRL | 1.58 | 0.27 | 8.20 | 10.81 | 9.56 | 8.17 | 76.53 | 75.91 | 75.77 | 76.41 | 0.72 | 1.55 | 1.01 | 1.22 | 1.00 | 0.99 |
| ITA | 1.52 | 0.28 | 9.75 | 13.64 | 10.98 | 9.71 | 79.61 | 78.19 | 77.97 | 79.35 | 0.64 | 1.81 | 0.96 | 1.19 | 1.00 | 0.99 |
| JPN | 1.51 | 0.32 | 7.83 | 10.46 | 8.44 | 7.81 | 81.18 | 79.14 | 79.22 | 80.97 | 0.53 | 2.12 | 0.83 | 1.17 | 1.00 | 1.00 |
| LTU | 1.56 | 0.44 | 11.15 | 15.12 | 13.03 | 11.12 | 72.14 | 72.10 | 69.88 | 71.78 | 0.44 | 1.70 | 0.64 | 1.21 | 1.00 | 0.99 |
| LUX | 1.44 | 0.28 | 8.88 | 11.28 | 10.03 | 8.85 | 77.26 | 76.30 | 76.12 | 76.96 | 0.71 | 1.52 | 0.93 | 1.18 | 1.00 | 0.99 |
| LVA | 1.60 | 0.44 | 13.74 | 17.73 | 15.22 | 13.70 | 70.17 | 70.57 | 67.19 | 69.71 | 0.47 | 1.57 | 0.74 | 1.10 | 1.00 | 0.99 |
| MLT | 1.57 | 0.16 | 7.87 | 9.74 | 8.91 | 7.84 | 77.90 | 77.19 | 77.04 | 77.76 | 0.92 | 1.49 | 1.25 | 1.23 | 1.00 | 0.99 |
| NLD | 1.57 | 0.24 | 8.76 | 11.43 | 9.73 | 8.72 | 78.13 | 77.14 | 76.99 | 77.91 | 0.59 | 1.68 | 0.83 | 1.22 | 1.00 | 0.99 |
| POL | 1.64 | 0.35 | 9.71 | 12.18 | 10.67 | 9.68 | 73.64 | 73.50 | 71.85 | 73.44 | 0.48 | 1.67 | 0.72 | 1.20 | 1.00 | 0.99 |
| PRT | 1.49 | 0.35 | 10.00 | 13.50 | 11.50 | 9.96 | 76.83 | 76.01 | 75.53 | 76.60 | 0.56 | 1.60 | 0.83 | 1.16 | 1.00 | 0.99 |
| ROU | 1.44 | 0.20 | 11.63 | 13.34 | 12.70 | 11.59 | 71.16 | 71.36 | 70.11 | 71.03 | 0.58 | 1.22 | 0.70 | 1.07 | 1.00 | 0.99 |
| SVK | 1.67 | 0.31 | 9.88 | 11.98 | 10.70 | 9.85 | 73.14 | 73.18 | 71.68 | 72.94 | 0.52 | 1.57 | 0.77 | 1.19 | 1.00 | 0.99 |
| SVN | 1.70 | 0.39 | 9.45 | 12.63 | 10.43 | 9.42 | 75.83 | 75.11 | 73.84 | 75.57 | 0.46 | 1.84 | 0.74 | 1.22 | 1.00 | 0.99 |
| SWE | 1.60 | 0.33 | 10.53 | 15.77 | 12.08 | 10.49 | 79.74 | 78.36 | 78.46 | 79.56 | 0.56 | 1.83 | 0.87 | 1.19 | 1.00 | 0.99 |
| USA | 1.47 | 0.31 | 8.61 | 11.59 | 9.80 | 8.58 | 76.81 | 75.90 | 75.58 | 76.63 | 0.57 | 1.80 | 0.81 | 1.25 | 1.00 | 0.99 |

Band columns are the model's both-sex rate over WPP's. E's 85-89 ratio of 0.99 is the kernel's
monthly compounding against a constant hazard.

### 5. Options not measured

- A regional standard (WPP's regional 2000 tables): not in the pack or in hand. By Murray et
  al. the bias grows with the distance from the standard, so a region with mixed mortality
  (Europe east and west) keeps part of finding 2's error; D is the limit where the distance is
  zero.
- The log-quadratic model (Wilmoth et al. 2012, Population Studies 66(1), 1-28): log m_x from
  5q0 and a second parameter k matched to 45q15, fitted on 719 HMD period tables; its accuracy
  is "indistinguishable from that of the modified Brass logit procedure". Like Murray et al.'s
  modified logit it is a model for estimating a full table from one or two indices where no
  table exists; WPP has a full table for every country with its own rows, so either would add
  error in 2000 that D does not have. Its coefficients were not read.
- WPP's tables with no relational form at all: D is that table in 2000; keeping the relational
  form keeps alpha as the lever the SPEC moves after 2000 (Preston curve, health spending,
  cause groups).

## What the evidence settles

- The issue's claim is confirmed and quantified (finding 1); the cause is the World standard's
  distance from these populations, not the least-squares weights alone (finding 3).
- Each country's own WPP 2000 table by sex as its standard, beta 1, national alpha 0, with the
  existing fallbacks (ADRs 0734, 0735, 0742) for countries without their own tables.
- Education levels keep the e15 gaps 0, 1, 3, 5 years but are anchored on the 2000 deaths of each
  band and sex, through a reference table solved per country (D-E3), not on the
  population-weighted e15.
- The pass criterion above becomes a build and test check against the pinned WPP files.

## Not verified

- WPP's national life tables by sex were not read; D was measured on both-sex rates split by the
  World's sex ratio (finding 4), and the conversion of WPP's mx (deaths over exposure) to the
  kernel's l-based hazard was taken as constant hazard per band. WPP's own lx come from nqx with
  its nax; the build reads lx and mx from the pinned file and reports the gap.
- The WPP figures passed through a page-reading tool that summarises its input; the CDR
  identity and the e0 floor (Data) check totals and the whole schedule's level, not each band.
- Countries outside the CI pack's 31 were not measured. On the CI pack, all 32 rows give a world
  CDR of 6.87 per 1000 against WPP's 8.47, but the rest-of-world row is a GDP-weighted mean of
  its members' parameters (fixture only), so this says nothing about the fit for high-mortality
  countries; D reproduces them by construction as well.
- KC et al. (2010) and Lutz et al. (2007) are cited from the 2026-12-13 study's reading; this
  study did not read whether their projections anchor the levels on e15 or on deaths.
