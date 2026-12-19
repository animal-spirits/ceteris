# RFC 0533. Origins 2019 and 2022 give the sealed window its macro scores

Status: accepted
Date: 2026-12-19
Design sections: 15.4
Release: 1.0 (P9, the scorecard; Branch D packs)
Research: none beyond the pre-registration; issue #1567

## Summary

PREREGISTRATION.md section 4 scores GDP growth, CPI inflation and unemployment at horizons 1 to 3
years, on S (2011 to 2018) at every gate and on Z (2019 to 2024) once per gate, with "the same
metrics and rules" on Z. The rolling origins are 2000, 2005, 2010 and 2015 (spec 15.4), so the
latest forecast reaches 2017 and Z has no macro score at those horizons (#1567). This RFC adds two
origins, 2019 and 2022, each reading only what was released by 1 January of its year, so Z's six
years are each scored at horizons 1 to 3 by the registered rules. No Z value has been read; this
is decided before any score Z governs.

## Decisions

### D1. How does Z get the macro row's scores?

Options:

- A. Origin packs inside Z, at the registered horizons and rules: Z is scored as S is, which is
  what section 4 says Z is for. Costs two more origin packs (their configs, fetches and owner-side
  builds, as #226 does for 2005 and 2010).
- B. Score Z at the horizons the 2010 and 2015 origins reach (4 to 9 and 9 to 14 years) with new
  pass rules: the rules would be invented now without evidence for those horizons, where the AR(1)
  benchmark has decayed to its mean and a relative CRPS below 1 says little.
- C. Report Z for the macro row only: the row loses its sealed test, the one check of the
  structure that selection on S cannot have tuned.

Recommendation: A, because it is the only option that scores Z by the registered metrics and
pass rules, keeps one rule set across S and Z, and needs no new pass criterion.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-19.
Row: ADR 0845

### D2. Which origins?

Options:

- A. 2019 alone: horizons 1 to 3 reach 2019 to 2021; 2022 to 2024 stay unscored.
- B. 2019 and 2022: horizons 1 to 3 reach 2019 to 2021 and 2022 to 2024, each Z year once per
  horizon band, as S's years are reached by the 2010 and 2015 origins.
- C. Every year from 2019 to 2024: six packs, and overlapping horizons that score the same year
  up to three times.

Recommendation: B, because it covers every Z year at horizons 1 to 3 with the fewest packs and
the same spacing pattern as the S origins. Each origin's vintage is `Vintages::as_of` its 1
January, so the 2022 origin reads 2019 to 2021 releases, which are Z values: they are read under
the sealed-gate flag only, by the scorer and the pack build of that origin, never for selection.
The 2020 pandemic falls at horizon 2 of the 2019 origin; the benchmarks face it too, so the
relative CRPS stays a like-for-like comparison.

Decision: B, recommended, under the same rule, 2026-12-19.
Row: ADR 0846

## Remaining gap

The 2019 and 2022 origin packs, `ceteris_score::external::ORIGINS` and the pack build's gate on
reading Z data for an origin pack are #1573. Until they land Z has
no macro score, and the scorecard prints none.

## Spec changes

- Section 15.4, rolling origins: 2000, 2005, 2010 and 2015, and 2019 and 2022 for the sealed
  window, built under the sealed-gate flag. ADRs 0845, 0846.
- score SPEC, Scorecard: the origins that reach Z.
- PREREGISTRATION.md section 4: the origins of Z (before any score it governs, an ordinary change
  of that file).
