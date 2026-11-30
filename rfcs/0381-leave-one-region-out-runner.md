# RFC 0381. Leave-one-region-out: every country's region in the pack, and the runner

Status: accepted
Date: 2026-11-30
Design sections: 15, 16; ADRs 0098, 0107; PREREGISTRATION.md section 5; inference SPEC
Release: 1.0 (P9 gate G3, #247)

## Summary

#247 asks for the leave-one-region-out validation of spec 15.7, whose protocol and tolerances were
registered on 2026-11-30 (PREREGISTRATION.md section 5): re-estimate every free parameter without
each of the seven World Bank regions "the pack assigns", score the region under the leave-out
parameters, and count stability, transfer and skill over the seven. Building the runner found
that the pack does not assign a region to every country: `econ_countries.region` holds the region
an imputed country's donor was looked up in and is empty for every ICIO economy, so the ICIO
economies, which hold most of world GDP, have none. On the CI pack every kept country is an ICIO
economy and the rest of world is labelled `ROW`. This RFC fixes the column and specifies the
runner. No parameter, metric or tolerance of the pre-registration changes.

## Decisions

### D1. Where does a country's region come from?

Options:

- A. The pack: `econ_countries.region` holds every country's World Bank region by the rule the
  imputation already uses (the override table, else the region WDI gives its first economy, else
  its sovereign's), ICIO economies included; empty only for a code WDI does not classify, which in
  practice is an aggregate. The CI subset's rest of world takes an empty region
  (`subset_ci.toml`), since it spans every region. Imputed countries keep the same value, so no
  donor and no level moves; the column changes for ICIO economies at the next pack build.
- B. A region table in the runner or the calibration config: a second record of a fact the pack
  already reads from WDI, which can part from the donors' regions.
- C. The column as it is: the protocol cannot run, since most countries have no region.

Recommendation: A, because the protocol says the pack assigns the regions and one record of each
country's region serves both the donor search and the validation.

Decision: A, recommended, under Antonio's standing go-ahead of 2026-11-30 (accepts every
recommended option); Antonio may override.
Row: ADR 0430

### D2. How does the runner count, and what does it accept?

Options:

- A. `ceteris-calibrate::inference::loro::run` with a fit closure (kept countries to estimates,
  with a held flag per parameter for a moment observed only in the left-out region) and a score
  closure (parameters and one region's countries to each moment's pass and the CRPS), so the
  block calibrations of Branch E and the posterior of #224 plug in as they land. Each rule is
  counted over exactly seven scored regions, at least six to pass; with fewer regions the verdict
  is Incomplete, never Pass. A held parameter is stable by construction and reported as held.
  Flags list every parameter unstable anywhere and every region that loses transfer or skill.
  Refused: a held full-sample parameter, a full-sample estimate of 0 (the factor band is
  undefined), a non-finite estimate, a CRPS that is not positive, a moment missing under the
  leave-out fit.
- B. Count "all regions but one" for any number of regions: the CI pack's three regions could
  then pass at two of three, a weaker rule than the registered six of seven.
- C. Wait for the block calibrations and write one runner per block: three copies of the
  counting, and no test of the protocol until Branch E ends.

Recommendation: A, because it implements the registered rule as written, fails loud on inputs
the rule cannot judge, and can be tested now on planted fits whose outcome is known.

Decision: A, recommended, under the same go-ahead, 2026-11-30.
Row: ADR 0431

## Spec changes

- Section 15, Guardrails, leave-one-region-out: the regions the pack records (D1) and the count
  over exactly seven, with fewer reported incomplete (D2); ADRs 0430, 0431.
- econ SPEC, `econ_countries.arrow` row and the donor paragraph: every country's region (D1);
  ADR 0430.
- inference SPEC: Purpose, the Leave-one-region-out runner section and the built tests (D2);
  ADR 0431.
- PREREGISTRATION.md section 5: where the regions are read and which runner applies them; no
  metric or tolerance changes.

## Build

`icio::impute` sets the region of ICIO economies (`ceteris-pack`, test
`every_classified_country_carries_its_region`); `subset_ci.toml` gives the rest of world an empty
region. `benchmark::regions` reads the column. `inference::loro` and
`tests/leave_one_region_out.rs` (eight tests: a parameter fitted on one region flagged while the
count passes, two such regions failing, the register range, fewer than seven regions incomplete,
a held parameter, transfer and skill, refused inputs, and the CI pack's countries each covered
once when `CETERIS_PACK` is set).

The installed 2000 pack and the CI pack fixture gain the regions at the next owner-side build
(the full pack needs the fetch cache, the fixture is cut from it). Until then the CI pack shows
every kept country as never left out and the verdict is Incomplete. The results of G3 need the
block calibrations, the posterior and the full pack, all owner-side.
