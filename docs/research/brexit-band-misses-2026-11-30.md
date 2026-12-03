# Hard and soft Brexit band misses at the #684 fit, 30 November 2026

Status: analysis inside the kernel freeze. No kernel, wiring, band or parameter changed. Inputs:
the #684 rescore (`~/ceteris-logs/rescore2/`, owner Mac, fit `epsilon-684b.json`, 2000 pack
recalibrated at pass 337), `reports/exposure-accounting-2026-11-26.md`, RFC 0350,
`specs/pre-p3/C7-LITERATURE.md` ("Japan and Brexit"). "Estimate" marks hand arithmetic;
"unverified" means no source in the repository backs the number.

## Scores

| Case | Band (RFC 0350) | d5e2 | #684 | Like-for-like source (C7) | Model / like-for-like |
|---|---|---|---|---|---|
| Hard, GBR welfare | [-4.0%, -1.33%] | -0.758% | -0.7577% | -1.44% (NTB -1.31, tariff -0.13) | 0.526 |
| Soft, GBR welfare | [-2.0%, -0.67%] | -0.283% | -0.2833% | -0.53% (NTB) | 0.535 |

EU27 -0.140% hard, -0.052% soft; Ireland -0.457% hard, the EU's largest loser as in the source.
Base and shocked runs are stationary (max |d ln p| over the last 50 ticks 6.1e-7 hard, 8.8e-8 soft).

## Findings

1. **The distance structure does not drive the miss.** Moving d_0 to the smallest linked
   distance (#684) changed the hard and soft welfare in the fourth significant figure. Nothing in
   the fitted distance elasticity reaches UK-EU welfare at first order.
2. **Transmission is right.** Under border x1.1 the GBR welfare is -1.253% against the
   input-output ACR -1.251% (ADR 0265 form; province gap -0.13 points); ACR-IO passes for every
   graded country (median 1.129, correlation 0.939) and openness per class is 0.985 to 1.087 of
   ICIO 2000. The model turns its own import shares into welfare as the formula says.
3. **Calibrated exposure matches its target.** Pack table `econ_home_shares`: GBR imports 32.7%
   of traded-goods absorption, 232.6 bn USD, 13.9% of GDP (1,671.6 bn USD), ICIO 2000. Goods are
   20.7% of GBR household final demand, services 68.5%, and services are local until P8.
4. **The band and the shock are not like for like.** The bands are 0.5x to 1.5x of Dhingra et
   al.'s headline (-2.66%, -1.34%), which includes exclusion from future intra-EU NTB cuts. The
   shock files carry only the NTB rise and, hard, MFN tariffs. The soft like-for-like source value
   (-0.53%) is itself outside the soft band, so no model that reproduces the source's own NTB
   effect can pass. Hard like-for-like (-1.44%) is inside by 0.11 points.
5. **Rebasing would pass on a thin margin.** Bands rebased to 0.5x to 1.5x of the like-for-like
   values are [-0.795%, -0.265%] soft and [-2.16%, -0.72%] hard. The model lands inside both, by
   0.018 and 0.038 points (7% and 5% of the inner edge). That is computed after seeing the
   result, so it is no evidence for the model (development laws: no pass criterion moves after
   seeing results without an RFC).
6. **The like-for-like shortfall (ratio 0.53) is exposure the model does not carry.** Dhingra et
   al. apply the NTB to goods and services in WIOD 2014. Services: UK services imports in 2000
   are about 5.5% of GDP (estimate, from memory of WDI, unverified), about 40% of the goods
   figure; with the same EU share and NTB the first-order loss rises by about 40%, ratio about
   0.74 (estimate). The rest, about a quarter, is base year (2000 exposure against 2014,
   direction known: less exposure in 2000, size unverified) and the source's sector detail (31
   sectors, Caliendo-Parro elasticities; second order).

## Root cause

Two parts, neither in the trade core:

- **Shock mapping (soft: all of the band miss; hard: most).** The band scores a counterfactual the
  shock files do not run: Dhingra's future-integration term (0.90 soft, 1.61 hard, as quoted in
  C7; the two C7 decompositions do not reconcile, see the 26 November note, unverified).
- **Missing exposure (the like-for-like ratio 0.53).** Untraded services (P8) and 2000 base-year
  trade intensity. Both are scope, not calibration.

## Prediction for the #703 rescore

Per-class s_c (ADR 0415) changes distance cost by class at fixed ICIO openness. By finding 1
it should move hard and soft welfare by less than 0.02 points (estimate). A larger move means
finding 1 is wrong and this study is redone.

## What would settle the unverified parts

- Dhingra et al. 2017 Table 4 and the integration assumption (intra-EU NTB path), read from the
  paper. Needed to write the integration shock (RFC 0370 D1 A).
- UK services imports over GDP and the EU share, 2000 and 2014 (WDI, ONS Pink Book); UK-EU goods
  trade over GDP 2000 against 2014 (BACI, in the pack). Report only.

## Outcome, 3 December 2026 (#560)

Both cases are in band at the flagship rescore of run-20261202T185252Z on main 2e207994 (#802,
owner Mac, 02:15Z 3 December; same pack and fit, no refit):

| Case | Band | 5dcc661 (00:15Z) | 2e207994 (02:15Z) |
|---|---|---|---|
| Hard, GBR welfare | [-4.0%, -1.33%] | -0.851%, miss | -1.617%, pass |
| Soft, GBR welfare | [-2.0%, -0.67%] | -0.360%, miss | -0.846%, pass |

What moved them is the counterfactual, not the trade core: the shock files carry Dhingra et al.'s
integration term (RFC 0370 D1, #713), and #944 measures each case against a baseline in which the
EU28, the UK included, keeps integrating, the In world of the source (CEP working paper sec. 2.4
and 3.2; Economic Policy 32(92), Table 4). F3, G1 and the openness range are the same in both columns, so the trade core did not move.

The prediction of D1 above, that both cases would still miss by the exposure gap, was wrong
(negative result for that estimate): it took the integration term as a cost the model would
transmit at about half, measured from the status quo. Against the integrating baseline the UK
forgoes the integration it would have had, which the status-quo comparison left out.

The margins are thin: hard is 0.29 points and soft 0.18 points inside the near edge. The like-for-
like shortfall of finding 6 (untraded services, 2000 exposure) is still there and stays with P8
(D2); a P8 or exposure change that moves either case is rescored against the same bands. From this
PR the benchmark tests assert both bands (`eu_loses_from_soft_brexit`,
`benchmark_cases_are_reported`) in place of the pins.
