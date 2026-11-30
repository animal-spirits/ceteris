# RFC 0384. Every V2 fact and 15.7 micro target is a target, a held-out test or not computable

Status: accepted
Date: 2026-11-30
Design sections: 15.3, 15.7; ADRs 0021, 0025, 0177, 0202, 0264, 0415; RFC 0207; PREREGISTRATION.md
Release: 1.0 (P9 validation, #777)
Research: completeness gap audit, `reports/completeness-gaps-2026-11-30.md` row M2

## Summary

Spec 15.3 lists V2, stylized facts, as a validation level, but none of its facts is an
independent test of the model as built. The gravity distance elasticity is fitted per class (ADR
0415); Okun's law and the Phillips curve are the calibration moments of P41 and P39
(PREREGISTRATION.md section 3); Engel curves are the PIGL form with borrowed parameters (ADR
0021); Pareto firm tails are an input of the entry-exit kernel (ADR 0202), which is parked; Zipf's
law for cities cannot be computed at province resolution; the Beveridge curve needs vacancies,
which arrive only with matching (ADR 0177, moved to 1.x by RFC 0207). The micro-target list of
15.7 mixes calibration targets with moments that have no source or no mechanism: job-finding and
separation rates (no matching, no source), firm entry and exit rates (kernel parked, no source),
survey inflation expectations (no source) and pass-through by invoicing currency (no posted-price
layer). A validation claim built on facts the model was fitted to, or cannot produce, is not a
validation claim (Grimm et al. 2005: the patterns must be independent of calibration).

This RFC states for each fact whether it is a target, a held-out test or not computable in 1.0,
adds held-out facts the model produces but is not fitted to, and makes `ceteris-rows check` fail
when a held-out V2 fact is also a calibration target. The issue records the decision under
Antonio's standing go-ahead of 2026-11-30; this RFC writes it into the spec.

## Decisions

### D1. What is each V2 fact?

Options:

- A. A table in 15.3 with a code per fact and one kind each (target, held-out test, not
  computable in 1.0 with the version or work that makes it computable), and the basis: which
  parameter or input fits it, or what is missing. Targets stay listed, marked as such.
- B. Keep the V2 row as prose and add a footnote on calibration: readers still count six facts as
  validation.
- C. Drop V2: loses the held-out facts that do exist (the Eaton and Kortum distance profile of
  ADR 0415).

Recommendation: A, because one row per fact with one kind is checkable and keeps the targets
visible without counting them as tests.

Decision: A, recommended, under Antonio's standing go-ahead of 2026-11-30 (accepts every
recommended option; #777 records it); Antonio may override.
Row: ADR 0448

### D2. What is each 15.7 micro target?

Options:

- A. A table in 15.7 with the same three kinds: price-change frequency a target (P03a on consumer
  and producer prices; the posted export-price frequency needs the posted-price layer of 8.2);
  intertemporal MPCs a target (ADR 0025); job-finding and separation rates not computable in 1.0
  (ADR 0177 in 1.x, no source); firm entry and exit rates not computable until the entry-exit
  kernel is wired and a source registered (ADR 0202); survey inflation expectations not computable
  until a survey source is registered, a held-out test then (P45 is borrowed, not fitted);
  pass-through by invoicing currency not computable until the posted-price layer is built (8.2
  already drops it without the layer).
- B. Keep the prose list: it promises moments with no source and no mechanism.

Recommendation: A, because it says what 1.0 can and cannot claim and what makes each moment
available.

Decision: A, recommended, under the same go-ahead, 2026-11-30.
Row: ADR 0449

### D3. Which held-out facts replace the lost tests?

Options:

- A. Three held-out V2 facts, registered in PREREGISTRATION.md section 8 before any score: the
  Eaton and Kortum (2002) distance-interval profile (already held out, ADR 0415); income
  elasticities by PIGL category, model against Comin, Lashkari and Mestieri (2021) (the PIGL
  parameters come from Alder, Boppart and Mueller 2022, a different form and sample); the change
  in the rank-size slope of urban provinces from 2000 to 2020 against GHSL epochs, once
  settlement classes are wired (#732). The 2000 rank-size is an input (GHSL E2000), so only the
  change is held out. Values not yet read in their source are entered with the band by the PR
  that reads them, before the first score (PREREGISTRATION rule 4).
- B. Only the distance profile: one held-out fact for the level.
- C. Add Zipf on simulated settlements: settlements are not agents in 1.0.

Recommendation: A, because each fact is produced by the model, fitted by nothing in it, and has
data. The income-elasticity test is weak as a model test (the elasticities follow mostly from the
borrowed PIGL parameters and the data-state weights) and says so in its row.

Decision: A, recommended, under the same go-ahead, 2026-11-30.
Row: ADR 0450

### D4. How is the separation enforced?

Options:

- A. `ceteris-rows check` reads the V2 table of 15.3 and PREREGISTRATION.md: every held-out code
  is in section 8 and every section 8 code is a held-out code; no held-out code appears in a
  calibration section (3 and 6); every V2 row has exactly one of the three kinds. It runs on
  every PR, spec-only ones included.
- B. A review rule: no automatic check, so a later PR can quietly calibrate to a test.

Recommendation: A, because the rows check already guards the spec on every PR.

Decision: A, recommended, under the same go-ahead, 2026-11-30.
Row: ADR 0451

## Spec changes

- Section 15.3: the V2 row points to a new V2 table, one coded row per fact with its kind and
  basis (D1, D3); ADRs 0448, 0450.
- Section 15.7, Targets: the micro-target list becomes a table with the same kinds (D2); ADR 0449.
- PREREGISTRATION.md section 8: the held-out V2 facts, their statistics, data and bands (D3); ADR
  0450.
- `tools/rows`: the V2 separation check and its test (D4); ADR 0451.

## Build

`tools/rows/src/lib.rs` `check_v2` with tests on planted violations; the repository passes. Beveridge
and job flows leave the 1.0 claims here; the pedia makes none, and the ODD (#783) is written from
this table. Follow-up: #811, sources for firm entry and exit rates and survey inflation
expectations.
