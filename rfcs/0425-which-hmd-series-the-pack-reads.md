# RFC 0425. Which Human Mortality Database series the pack reads

Status: accepted
Date: 2026-12-04
Design sections: 6.1, 6.2 (pops by age band and sex; Brass mortality); 16 (dataset table, fetch policy)
Release: 1.0, P4 (#502); 1.x for D1's deferred series
Research: [data-sources-research-2026-11-11.md](../reports/data-sources-research-2026-11-11.md)
(#495); HMD pages read 2026-12-04 (user agreement, zipped data files, data availability,
explanatory notes, STMF, HCD)

## Summary

The pack reads one HMD file, `lt_both.zip` (period life tables, both sexes, 1x1), as a held-out
P4 mortality check (#502, PR #956). HMD offers more: by-statistic zips of births, deaths,
population on 1 January, exposures, death rates, age-standardised death rates, life tables by sex,
e0, the cohort versions, and two separate series, weekly deaths (STMF, 38 countries) and causes of
death (HCD, 18 countries). The owner asked whether the others should enrich the pack. This RFC
takes each one against the input or the check it would improve, keeps HMD held out of calibration,
and settles what a pack or a published release may carry under HMD's user agreement.

Coverage (data availability page, read 2026-12-04): 41 countries or areas, 50 series counting
subnational and population sub-series; 39 of the 50 cover every year 1990 to 2020 and 46 run to
2015 or later. Release in force: 11 November 2026 (DOI 10.4054/HMD.Countries.20261111).

## Decisions

### D1. Which series join the pack

| Series (file) | What it would improve | Verdict |
| --- | --- | --- |
| Life tables by sex (`lt_male.zip`, `lt_female.zip`) | Pops carry size by age band and sex (6.1); the check of the both-sex table cannot see the sex gap in l(x) and e0, the largest single feature of mortality by sex in 2000 to 2024 | Adopt, 1.0, P4 check |
| Population on 1 January by single age and sex (`population.zip`) | The aging path: the pop-on run's age-sex structure 2000 to 2024 against counts from registers and censuses for about 40 countries, where WPP's 2000 to 2023 targets (6.2) are model estimates; aging feeds labour supply and pensions | Adopt, 1.0, P4 check |
| Births by sex (`births.zip`) | Fertility: births a year against the run's, with population giving the crude birth rate, and the sex ratio at birth | Adopt, 1.0, P4 check |
| Deaths, exposures, death rates, age-standardised rates, e0 (`deaths.zip`, `exposures.zip`, `death_rates.zip`, `sdr.zip`, `e0_per.zip`) | Nothing the life tables and population do not already give: m(x) and e0 are columns of the life tables, exposures are population averaged over the year | Not adopted |
| Cohort tables and rates (`c_*.zip`, `e0_coh.zip`) | Nothing in a 2000 to 2024 run: complete cohorts end decades before | Not adopted |
| Weekly deaths (STMF, `stmf.csv`) | The excess-mortality channel of epidemics and heat (6.2, 13): COVID 2020 to 2022 and heat waves against the run's monthly deaths | Defer to 1.x: the COVID case is 1.x (15, ADR 0169) and 1.0 has no epidemic replay to check |
| Causes of death (HCD) | Cause-specific mortality (RFC 0033), not in 1.0's Brass schedule | Defer to the release that builds causes |

Options:

- A. The table's verdicts: three files join `lt_both.zip` as held-out P4 checks; STMF and HCD are
  filed for the releases that need them; the rest are not read.
- B. Every by-statistic file: five of them repeat the life tables and population, cohort data has
  nothing to check in the run's span, and each file is a pinned fetch the owner downloads by hand.
- C. `lt_both.zip` alone (as built): the sex gap, the aging path and births stay unchecked against
  observed data for the 40 countries where it is best.

Recommendation: A, because each adopted file checks a quantity the run produces in 1.0 that no
file in the pack checks against observed data, and no file is read whose content another one
already holds.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-04.
Row: ADR 0559

### D2. HMD's role

Options:

- A. Validation only, held out (as #502): read by tests and reports, never by the pack build or
  calibration, with the held-out test extended to every HMD file.
- B. An input: the Brass standard schedule l(x)^std, or 2000 levels, from HMD tables.

Recommendation: A. WPP, the calibration source for mortality and fertility, already draws on the
same vital registration and on HMD; an HMD input would leave the check measuring the data against
itself. Kept out, HMD is the one observed series the run's demography is scored on without having
seen it.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-04.
Row: ADR 0560

### D3. What a pack or a published release may carry

The user agreement (read 2026-12-04) licenses the series the HMD team constructs under CC BY 4.0;
input data (the "Input Data" on country pages) stay under each provider's licence and "should not
be used for commercial gain or re-published in any form without the explicit permission of the
data owners". For the constructed series it asks, as a request rather than a licence term, that
users not pass copies on but send others to the website, so that outdated versions do not
circulate, that published work acknowledge HMD with its citation, and that the download date be
noted.

Options:

- A. Files are fetched into the cache and never bundled in a pack, a Zenodo deposit or any other
  release; input data are never read. What a release may carry is what the run computes from them:
  scores, residuals, figures and summary statistics, each with HMD's citation, the series name and
  the release (download date and, where HMD gives one, the version DOI). Every file is pinned in
  `validation.toml` by the owner's download.
- B. Bundle the constructed files, which CC BY 4.0 allows with attribution: against HMD's stated
  request, and it would ship versions HMD later revises.

Recommendation: A, because it meets both the licence and the request, and a release that carries
derived checks rather than copies stays correct when HMD revises a country. Publishing anything,
Zenodo included, stays the owner's decision.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-04.
Row: ADR 0561

## Spec changes

- `sources.toml`, `hmd`: name, version and role cover the four files; notes name each.
- spec 16, the dataset table: an HMD row, held-out validation, fetched, never bundled (D2, D3).

## Follow-up issues

- P4: readers and held-out checks for `lt_male.zip`, `lt_female.zip`, `population.zip` and
  `births.zip`, pinned in `validation.toml` after the owner's download (D1, D2).
- 1.x: STMF weekly deaths as the check of the epidemic and heat mortality channel (D1).
- Causes of death (HCD) with the release that builds RFC 0033's causes (D1).

## As built

The by-statistic files named above are folders of the all-statistics zip
`hmd_statistics_20261111.zip` (PR #980, pinned in `validation.toml`), each a combined table keyed
by population: `lt_both/bltper_1x1`, `lt_male/mltper_1x1`, `lt_female/fltper_1x1`,
`population/Population` and `births/Births`. The one pinned file carries every adopted series, so
no further download is needed; the decisions are unchanged. The readers and the checks of each
table's own definitions are in `crates/ceteris-pack/tests/hmd_life_tables.rs`, the only reader of
that entry (#982); the scored comparison with the run waits for its pass criteria (D2).
