# RFC 0548. Each origin re-estimates HLW on the data released by its 1 January

Status: accepted
Date: 2026-12-22
Design sections: 9.3, 15.4, 16; specs/money/SPEC.md (Equations: policy rule; Invariants); amends ADRs 0678, 0877, 0878 and 0880
Release: 1.0, P5a and P9 (#1314, #1573, #1659)
Research: [HLW's estimates at the scored origins: the look-ahead and which vintage each origin takes](../docs/research/hlw-vintage-at-origins-2026-12-22.md)

## Summary

ADR 0678 starts every bank from HLW's one-sided r* and g of the quarter before the origin, read
from one pinned current-estimates workbook (final data point 2026Q3), and ADRs 0877 and 0878 take
the filter's parameters and start covariance from the run behind it. At every origin that run
uses observations from after the origin: the start quarter's own data, first released after 1
January, and a sample to 2026Q3 that holds all of the sealed window Z at the 2019 origin and Z's
2022 to 2024 at the 2022 origin. ADR 0462 lets a run read only releases dated by 1 January of
its origin. The study measures the look-ahead from published figures and a spike: the full sample
puts the US r* near the 2019 origin about 0.4 pp above what HLW's own model showed on data
through 2019; the parameters alone move a filtered start by 0.13 to 0.30 pp RMS (simulated, HLW
2023 Table A1 against Table 1); and 80 to 96 percent of a start difference is still in r* one to
three years later. HLW's real-time releases cannot replace the start: they run the 2017 model,
publish no parameters or covariance found here, begin in 2015Q4, and stop at 2020Q2 before the
2022 origin. This RFC has each origin re-estimate HLW's 2023 model on the pinned workbook's input
series cut at the last quarter released by its 1 January, start from that run's one-step
prediction, and prove each origin's values by exact replication. No code changes here; the
implementing issue builds it with RFC 0543's implementing PR (#1314).

## Decisions

### D1. Where do a run's HLW parameters, r*0 and g0 come from at each origin?

Options:

- A. The full-sample pinned workbook and its run at every origin, as now, with the look-ahead
  documented and flagged as latest-vintage: uses observations of periods after the origin
  (parameters to 2026Q3, the start quarter's data), which ADR 0461's latest-vintage allowance
  does not cover and which, at 2019 and 2022, are Z outcomes the run is scored on.
- B. The last HLW real-time release on or before 1 January of the origin, its final data point's
  r* and g and its run's parameters: the 2017 model (c fixed at 1) at 2019, the 2017 model with
  the May 2020 COVID indicator and data only to 2020Q2 at 2022, no release before 2015Q4 (so no
  Canadian or euro-area value at 2000, 2005 or 2010), and no published parameters or covariance
  per release found.
- C. One owner-side run per origin Y of HLW's pinned 2023 programs on the pinned workbook's input
  series cut at the last quarter released by 1 January Y (Y-1 Q3), pre-origin values at latest
  vintage under ADR 0461: parameters, one-sided r*, g and covariance from one run of the model
  the filter runs (ADR 0875). The values go into a curated `hlw_Y.toml` per origin (ADR 0811's
  naming), one row per covered economy with the run's code and input checksums; every other
  bank keeps the United States' parameters and the mean of the three starts (ADRs 0678, 0877).
- D. As C on real-time vintages of every input series: removes the revisions too, but needs full
  real-time histories of GDP, core prices and policy rates for Canada and the euro area back to
  1961 and 1972, which no verified open source holds.
- E. Real-time r*0 and g0 (B) with the full-sample parameters: still looks ahead and mixes two
  models in one start.

Recommendation: C, because it is the only option that uses nothing released after the origin
beyond ADR 0461's allowance, keeps one model and one run behind every number the filter starts
with, and covers every origin and all three economies; D is the follow-up if a source study finds
the real-time inputs. It applies at every origin, the 2000 calibration pack included, since ADR
0462 holds at every origin and the full-sample parameters are a function of Z's data for every
pack.

Decision: C, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-22.
Row: ADR 0899

### D2. What state does the run start from at the quarter before the origin?

Options:

- A. The origin run's one-step prediction from Y-1 Q3 to Y-1 Q4: r*0 and g0 as filtered at Y-1
  Q3 (random walks predict no change), z0 = r*0 - c g0, and the predicted covariance
  `F P_{Q3|Q3} F' + Q`; trend output, lags and pre-origin values as ADRs 0878 and 0882 set them.
- B. The origin run's one-sided Y-1 Q3 values used as the Q4 state with their filtered
  covariance: the same r*0 and g0, but a covariance one quarter too tight.
- C. The one-sided Y-1 Q4 values, as ADR 0678 reads today: not released by 1 January.

Recommendation: A, because it is the filter's own answer to what the bank knew on 1 January:
the last released quarter's estimate carried one step forward with the uncertainty of that step.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-22.
Row: ADR 0900

### D3. How are the origin values tested, and what if a cut sample cannot be estimated?

Options:

- A. ADR 0880's replication test keeps the full-sample run as the check of the filter's form and
  units. Each origin's row passes its own exact replication: fed its cut input series with its
  parameters and HLW's initial state and covariance, the filter's one-sided r*, g and output gap
  equal that run's at every quarter from each sample's start to Y-1 Q3 within 0.01 pp, for the
  United States, Canada and the euro area. ADR 0880's band test starts from the 2000 origin's
  row (parameters and D2 start), as a 2000 run starts; its bands do not move. The implementing PR
  reports each origin's r*0 beside the real-time workbook's estimate of the same quarter where
  one exists (US synthetic at every origin; Canada and the euro area at 2019), report-only. A cut
  sample the programs cannot estimate stops that origin's pack build with the reason, and the
  gap is filed; nothing falls back to the full sample.
- B. Only the full-sample replication: an origin row could be wrong with no test to catch it.
- C. As A, but a failed cut falls back to the full-sample values with a flag: silently restores
  the look-ahead this RFC removes.

Recommendation: A, because every value a run starts with is then proven against the run it came
from, the band test checks the start a 2000 run actually takes, and a failure is loud.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-22.
Row: ADR 0901

## Spec changes

- Money SPEC, Equations, policy rule: the parameters, r*0, g0 and start covariance come from one
  run per origin on the input series cut at Y-1 Q3, curated in `hlw_Y.toml` (ADR 0899); the start
  is that run's one-step prediction to Y-1 Q4 (ADR 0900). Amends ADRs 0678, 0877 and 0878.
- Money SPEC, Invariants: the per-origin replication test, and the band test started from the
  2000 origin's row (ADR 0901). Amends ADR 0880.

## Notes

- The 2023 model is itself a later method at the 2019 and 2022 origins: its COVID terms were
  designed on 2020 to 2022 data. One model throughout (ADR 0875) keeps it, and the study records
  that look-ahead.
- Not verified here: that HLW's 2023 programs estimate the 2022 cut (to 2021Q3, with the COVID
  terms of 2020 and 2021); the release dates that put Y-1 Q3 as the last quarter released by 1
  January in all three economies; and the terms of the replication-code archive, which the
  implementing PR reads before registering it (terms other than the New York Fed Terms of Use go
  to Antonio, law 9).
