# RFC 0528. P142's shipping density: held-out split, score and benchmark in the AIS window

Status: accepted
Date: 2026-12-18
Design sections: 15.4, 17.1 (P142); `specs/inference/PREREGISTRATION.md` sections 4 and 7
Release: 1.0, P9
Research: [Scoring P142's shipping density out of sample in the AIS window](../docs/research/shipping-density-held-out-2026-12-18.md)

## Summary

ADR 0656 fits P142's shipping-density operator across sea zones against the AIS window (January
2015 to February 2021) in P9, because ADR 0087's 2000-2010 fit cannot reach it. ADR 0087 still
requires operators to be fitted in sample and scored out of sample, and the 2000-2010 hindcast no
longer covers this observable. The source is one aggregate raster per vessel layer, so no years
can be held out; the window straddles the selection period and the sealed one (ADR 0107). This RFC
names the data layer, the held-out split, the window each period scores and the pass rule, before
any fit is seen. It refines ADR 0656 and changes no other decision.

## Decisions

### D1. Which AIS layer the zones are scored against

Options:

- A. GLOBAL, all vessel types: adds fishing, leisure, passenger traffic and platforms, which no
  trade flow drives.
- B. Commercial (cargo and tankers), aggregated to sea zones by the zone holding each cell's centre
  (ADR 0654). Stationary ships count, so anchorages weigh more than their tonne-km: a marked
  shortcut.
- C. Commercial and passenger: passenger traffic is ferries and cruises, outside the trade flows.

Recommendation: B, because it is the traffic that tonne-km measures.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-18.
Row: ADR 0833

### D2. The held-out split

Options:

- A. Random held-out zones: lanes make neighbouring zones share traffic, so the score measures
  interpolation and overstates skill (Roberts et al. 2017; Ploton et al. 2020).
- B. Held-out years: impossible, one raster covers the window.
- C. Blocked five-fold cross-validation, blocks the zones' H3 resolution-0 parents (bits 45 to 51
  of the H3 index), fold = base cell mod 5. The operator is fitted on four folds and predicts the
  fifth; the five held-out predictions pooled are the out-of-sample prediction; the operator used
  by runs is fitted on all zones.
- D. Leave one ocean basin out: needs a basin attribute the pack lacks and an owner-side build.

Recommendation: C, because blocked cross-validation is the standard for spatially dependent data
(Roberts et al. 2017; Valavi et al. 2019) and its blocks come from the zone index alone, exactly
and without new data.

Decision: C, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-18.
Row: ADR 0834

### D3. The model months each period scores

Options:

- A. The model's traffic over the whole window in S: reads sealed-period model output in a
  selection score, against ADR 0107.
- B. S: the fit and the S score use the model's mean annual tonne-km over 2015-2018 (the table at
  the last ticks of 2015 to 2018) against the full-window raster, a marked shortcut (the data
  cannot be split); Z: the mean over the whole window, scored once per gate under the sealed-gate
  flag with the operator fitted in S.
- C. Score only in Z: leaves the selection period with no shipping score.

Recommendation: B, because it keeps the seal and still scores in S.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-18.
Row: ADR 0835

### D4. Score, benchmark and pass

Options:

- A. Log RMSE of the operator's held-out predictions as the pass rule: depends on an operator form
  not yet fixed, and no bound has evidence behind it.
- B. Pass: Spearman correlation over sea zones of the ensemble-mean tonne-km (K = 32) with the
  layer's counts at least 0.7, the subnational track's bound (pre-registration section 4), and
  above the Spearman of the benchmark, each zone's sea and canal edge length split as ADR 0654
  splits tonne-km. Ties take average ranks. Reported beside it: log RMSE over the pooled held-out
  folds for the model's operator and for the same operator form fitted on the benchmark, over
  zones where both are positive, with the count of zero zones. Monte Carlo error and the edge rule
  as in pre-registration section 2.
- C. Spearman alone, no benchmark: a network that merely draws lanes where ships go would pass.

Recommendation: B, because the rank score needs no fit (any monotone operator leaves it
unchanged), so it is out of sample by construction, and the benchmark shows the flows, not the
network's drawing, carry the information. No published zone-level figure exists to set a bound
for this observable, so 0.7 is the subnational track's bound and is named as such.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-18.
Row: ADR 0836

## Spec changes

- 15.4, out-of-sample targets: a shipping-density row (ADRs 0833 to 0836).
- 17.1, P142: the shipping score is blocked five-fold by H3 base cell, S on 2015-2018 model traffic
  (ADRs 0834, 0835).
- `specs/inference/PREREGISTRATION.md`, section 4: the shipping-density row and its rule; section
  7: the target table row, empty until built.
