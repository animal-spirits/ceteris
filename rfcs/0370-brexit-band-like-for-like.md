# RFC 0370. Like-for-like Brexit shock and the owner of the remaining gap

Status: accepted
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

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-03.
Row: ADR 0549

Applied (issue #713): Table 4 integration term, intra-EU27 NTB fall of 5.63% (soft) and 12.65%
(hard) over 10 years, as `ntb` factors 0.9437 and 0.8735 on all 702 ordered EU27 pairs in both shock
files; pin `brexit_shocks_carry_the_integration_term`. Rescored 2026-12-03 (#560, #802) against the
integrating baseline of #944: hard -1.617%, soft -0.846%, both in band. The estimate above was
wrong; see the study's outcome section.

### D2. Who owns the remaining like-for-like gap?

Options:

- A. P8 traded services owns it, with base-year exposure measured by a report-only 2000 against
  2014 comparison (BACI, WDI, ONS). Pin test below; revisit at the P8 gate; owner Antonio.
- B. Domestic-leg distance cost (option 3, #212) before P8.

Recommendation: A, because transmission and openness pass and the #684 distance change moved
welfare by under 0.001 points, so a distance mechanism cannot close a first-order exposure gap;
services are 68.5% of GBR final demand and local until P8.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-03. Both cases are in band since
#944, so what P8 owns is the like-for-like shortfall, not a band miss; a P8 change that moves
either case is rescored against the same bands.
Row: ADR 0550

### D3. What does an integration factor do to a crossing it would take below tau 1?

Found 2026-11-30 (#775) in a dry run of the flagship harness on the CI pack: the intra-EU27
factors 0.9437 and 0.8735 multiply each crossing leg's tau, and where a friction group's border
nu is near 0 (two groups sit at nu 0 in `fits/epsilon-d5e2.json`) the leg falls below 1. The
kernel refuses such a leg ("route tau below 1"), so both Brexit cases panic and F1 and F2 of the
flagship check would be void. The full pack has not run the files since #720.

Options:

- A. Floor the leg at tau 1 (the border cost removed in full), count the floored crossing-good
  cells and the log points not delivered, and print them with each shocked run.
- B. Spread the remainder over the route's domestic legs. Those legs are shared with domestic and
  third-country routes, so the cut would reach pairs the shock does not name.
- C. Drop the integration term again (D1 C) until the network carries a pair-level cost.

Recommendation: A, because the pair-specific part of a route's cost in this network is its
crossing leg, so a pair-level fall can remove at most that leg's cost; the printed shortfall keeps
the part not delivered visible, and it can only shrink the UK's loss, so it biases toward a miss,
not a pass.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-03. Applied earlier under his 2026-11-30 instruction to take the recommended
option where a decision is needed (`shock::Applied`, test
`a_cut_below_tau_1_stops_at_1_and_is_counted`). Reversible by reverting the floor.
Row: ADR 0551

## Remaining gap

None against the bands: both cases pass at the 3 December rescore (#560). The like-for-like
shortfall (untraded services, 2000 exposure) stays with P8 (D2). The benchmark tests
`eu_loses_from_soft_brexit` and `benchmark_cases_are_reported` assert both bands (pack, nightly
and flagship), in place of the pins this RFC set; `brexit_bands_are_not_like_for_like` (no pack)
keeps the reason D1 was needed.

## Spec changes

- Section 15, free-moment gates: the Brexit cases are scored like for like with their source, the
  shock carrying the integration term against an integrating EU28 baseline, a factor that would
  take a crossing below tau 1 stopping there (ADRs 0549, 0551).
- trade SPEC, open questions: the Brexit magnitudes are no longer a miss; the like-for-like
  shortfall is P8's (ADR 0550).
