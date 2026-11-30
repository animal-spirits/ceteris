# RFC 0370. Like-for-like Brexit shock and the owner of the remaining gap

Status: proposed
Date: 2026-11-30
Design sections: 15 (RFC 0350 free-moment bands); trade SPEC scope table (services, P8)
Release: 1.0 (P4 calibration; no kernel change)
Research: [Hard and soft Brexit band misses at the #684 fit](../docs/research/brexit-band-misses-2026-11-30.md); `reports/exposure-accounting-2026-11-26.md`

## Summary

Hard and soft Brexit miss their RFC 0350 bands at d5e2 and at the #684 fit alike (-0.758% and
-0.283% against [-4.0%, -1.33%] and [-2.0%, -0.67%]). The study finds the trade core is not the
cause: the d_0 change moved neither number, the model's welfare matches input-output ACR for GBR
to 0.002 points, and openness matches ICIO 2000. The bands are 0.5x to 1.5x of Dhingra et al.'s
headline, which includes a future-integration term the shock files do not carry; the soft
like-for-like source value (-0.53%) is itself outside the soft band. Against the like-for-like
source the model transmits 0.53 of the shock, the shortfall being untraded services (P8) and
2000 base-year exposure. This RFC asks how to make the case like for like and who owns the rest.
No band of RFC 0350 moves under the recommendation.

## Decisions

### D1. How is the band made like for like with the shock?

Options:

- A. Keep the bands; add Dhingra et al.'s future-integration counterfactual (intra-EU NTBs fall
  with GBR excluded) to `brexit-soft.shocks` and `brexit-hard.shocks`, after reading their Table 4
  and integration assumption and reconciling the two C7 decompositions. Test data only, no kernel
  change; one rescore. The band stays as fixed in advance.
- B. Rebase the bands to 0.5x to 1.5x of the like-for-like source (-0.53%, -1.44%):
  [-0.795%, -0.265%] and [-2.16%, -0.72%]. The model passes both by 5% to 7% of the edge. This
  moves a pass criterion after seeing results; the pass carries no evidence.
- C. Change nothing; record both as known misses until P8.

Recommendation: A, because it keeps the criterion fixed in advance and removes the mapping error
by construction, so the remaining gap measures exposure only. Expected outcome (estimate): the
model transmits about half of the integration term too, so both cases still miss, by the
exposure gap D2 owns.

Decision: pending, Antonio.

Applied (issue #713): Table 4 integration term, intra-EU27 NTB fall of 5.63% (soft) and 12.65%
(hard) over 10 years, as `ntb` factors 0.9437 and 0.8735 on all 702 ordered EU27 pairs in both shock
files; pin `brexit_shocks_carry_the_integration_term`. Rescore pending (pack, owner Mac).

### D2. Who owns the remaining like-for-like gap?

Options:

- A. P8 traded services owns it, with base-year exposure measured by a report-only 2000 against
  2014 comparison (BACI, WDI, ONS). Pin test below; revisit at the P8 gate; owner Antonio.
- B. Domestic-leg distance cost (option 3, #212) before P8.

Recommendation: A, because transmission and openness pass and the #684 distance change moved
welfare by under 0.001 points, so a distance mechanism cannot close a first-order exposure gap;
services are 68.5% of GBR final demand and local until P8.

Decision: pending, Antonio.

## Remaining gap

- Written reason: the shock omits the integration term (D1) and the model lacks traded services
  and 2014 exposure (D2); the study gives the split.
- Pinning test: `brexit_bands_are_not_like_for_like` (no pack) and the band verdict asserted in
  `eu_loses_from_soft_brexit` and `benchmark_cases_are_reported` (pack, nightly): a fit that moves
  either case into its band fails there and updates the study.
- Owner: Antonio.

## Spec changes

None until a decision is taken.
