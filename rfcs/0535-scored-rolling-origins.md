# RFC 0535. The scored rolling origins are the pre-registered ones

Status: accepted
Date: 2026-12-19
Design sections: 15.4
Release: 1.0 (P9, #1250)
Research: none; the documents read for this RFC are cited below

## Summary

Spec 15.4 says packs built for 2000, 2005, 2010 and 2015 each run forward and are scored on years
outside the calibration window. The P9 pre-registration (`specs/inference/PREREGISTRATION.md`
section 4, fixed before any score) and the inference spec (`specs/inference/SPEC.md`, Origins)
name 2005 and 2010 as the rolling origins and 2000 as the calibration origin, and the P9 plan
builds packs for those two years only (Branch D, RFC 0396, #226). The documents disagree on the
origin set the S scorecard reads (spec audit of 2026-12-11, #1250).

## Decisions

### D1. Which origins does the S scorecard score?

Options:

- A. The pre-registered set: 2005 and 2010 on S, from packs built by the same code as the 2000
  calibration pack (ADR 0241), and 2019 and 2022 on Z (ADR 0845). 2000 is the calibration origin
  and is not scored as a forecast. Spec 15.4 is corrected to say so.
- B. Add 2015 to the pre-registration and the P9 plan: one more origin for the cross-section test
  per origin (ADR 0829) and one more block for the time-block test (ADR 0830), at the cost of a
  pack build. Its horizons 4 and later fall in Z (2019 to 2024), so only horizons 1 to 3 would
  score on S.

Recommendation: A. The pre-registration is the record fixed before results, and adding an origin
to it is a change of pass-rule inputs that needs its own evidence of value; no study weighs a
2015 origin's power against its build. The spec had the one outlying statement. `ceteris_score`
keeps accepting forecasts from 2000 and 2015 files (`ORIGINS`), which no P9 pass rule reads; a
later RFC can add 2015 to the scorecard before its first score.

- Decision: A, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-19.
- Row: ADR 0849

## Spec changes

- Section 15.4, rolling origins: packs for 2005 and 2010 run forward from the code that builds the
  2000 calibration pack and are scored on S, as pre-registered; 2019 and 2022 give Z its
  forecasts.
