# RFC 0378. The basis of each PWT price level in the pack

Status: accepted
Date: 2026-11-30
Design sections: 16; ADRs 0098, 0282, 0289, 0290, 0317; econ SPEC "Price levels", "Real GDP check"
Release: 1.0 (pre-P3 data audit, #244)
Research: [PWT and WDI price levels](../docs/research/pwt-wdi-price-levels-2026-11-01.md)

## Summary

#244: PWT 11's 2000 price level differs from WDI's by a median 12.7% where PWT interpolated it
(37 ICIO economies, between ICP 1996 and 2005) and 50.7% where it extrapolated it (12, back from
ICP 2005), against 3.2% where it is a benchmark (31). ADR 0290 gates the real GDP check on the
benchmark economies only, reading PWT's `i_cig` from the fetch cache, so the pack itself does not
say which p_c values rest on a benchmark. The issue's acceptance asks for an imputation rule or a
flag in the pack. The study found neither source clearly better off-benchmark, and the owner chose
on 2026-11-01 (RFC 0282 D8) to keep PWT's levels there rather than switch to WDI's; an imputation
rule would reopen that choice without new evidence. This RFC records the basis in the pack instead.

## Decisions

### D1. What does the pack record about how each price level was made?

Options:

- A. A column `price_level_basis` in `econ_countries.arrow`: PWT's `i_cig` of 2000 where
  `price_level_source` is `pwt` (`Benchmark`, `Interpolated`, `Extrapolated`, or PWT's other flags
  as written); for a country of several economies, the flag of the economy furthest from a
  benchmark (Benchmark, then Interpolated, then Extrapolated, then any other flag); null for a WDI
  or donor level. The simulation does not read it; checks, calibration and the scorecard group
  by it. A new pack column: the pack's file hash moves when it is rebuilt; no run hash moves.
- B. An imputation rule: replace interpolated and extrapolated PWT levels with WDI's level or the
  Penn-effect fit. Moves p_c for 49 ICIO economies and every run that reads them, and reverses
  the D8 choice (its option C) on the same evidence.
- C. Nothing in the pack: the check keeps reading `i_cig` from the fetch cache, and a reader of
  the pack (scorecard, app, a user) cannot tell a benchmark level from an extrapolated one.

Recommendation: A, because it makes the pack say which levels are measured at 2000 without
moving any level the owner kept, and costs no run hash.

Decision: A, recommended, under Antonio's standing go-ahead of 2026-11-30 (accepts every
recommended option); Antonio may override.
Row: ADR 0426

### D2. Where does the real GDP check read the basis?

Options:

- A. From the pack's `price_level_basis`: one record of the basis, the one users see, and the
  gate covers exactly the levels the pack marks as benchmarks.
- B. From PWT's `i_cig` in the fetch cache, as now: two records of the same fact, which can part
  if the build's country mapping changes.

Recommendation: A, because the check then tests the pack it gates.

Decision: A, recommended, under the same go-ahead, 2026-11-30.
Row: ADR 0426

## Spec changes

- Section 16, the price level sentence: the basis of a PWT level is recorded per country and the
  real GDP check reads it (D1, D2); ADR 0426.
- econ SPEC, `econ_countries.arrow` row, Price levels and Real GDP check: the column and its
  rule (D1); the check reads it (D2); ADR 0426.

## Build

`price_level::bases` and the `price_level_basis` column (`ceteris-pack`), with
`tests/price_level.rs` `a_pwt_level_records_its_basis_and_others_none`; `econ_build.rs`
`real_gdp_against_wdi_ppp` reads the column. The installed 2000 pack and the CI pack fixture gain
the column at their next owner-side build (the PWT file is not reachable from the cloud).
