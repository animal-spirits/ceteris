# RFC 0372. US-China 2018 welfare sign: decompose before classifying

Status: accepted (D1 and D2 under the standing rule, 2026-11-30)
Date: 2026-11-30
Design sections: 15.3, 15.7; ADRs 0257, 0364 (RFC 0350 bands)
Release: 1.0 (P4 and P5 gates; no kernel change)
Research: `reports/exposure-accounting-2026-11-26.md`, `docs/research/rfc0350-bands-fitted.md`; issue #709

## Summary

Under the #684 fit (rescore 2026-11-29, default price rule, `~/ceteris-logs/rescore2/bands-off.log`)
the US-China 2018 case gives USA welfare +0.0044% of GDP against the RFC 0350 band [-0.1%, -0.02%]
(Fajgelbaum et al. 2020: -0.04%), CHN -0.076%, US traded buyer price +0.118%, CHN -0.348%,
pass-through proxy 0.941 (in band). The value is unchanged from d5e2 (+0.0044%), so the
distance refits do not touch it. This RFC finds that the explanation recorded so far does not add
up, names the term that must carry the gain, fixes in advance how a measured decomposition
classifies the miss, and pins the current record. No band or shock file moves.

## Diagnosis

`benchmark::welfare` is d ln I - sum_g Omega_g d ln q_g, with I pop income including the tariff
rebate (econ SPEC, income). For a small tariff from a low base the standard first-order split of
the US change is (estimates; M = US imports from China over US income, about 1% in 2000, from
the exposure note, unverified against the pack):

| Term | Estimate | Sign |
|---|---|---|
| Terms of trade on imports from China, M t (1 - pass-through) | 0.01 x 0.061 x 0.059 = +0.0036% | gain |
| Efficiency loss on imports from China, about 1/2 theta t^2 M, theta 7.7 to 9.3 (P01 traded goods) | -0.014% to -0.017% | loss |
| Terms of trade on exports to China under the 7.6-point retaliation | small, US exports to China about 0.2% of income | loss |
| Terms of trade against third countries: demand diverted from China raises US income relative to the rest of the world, times US imports from them | not measured | gain |

1. The exposure note (2026-11-26) matched the measured +0.0044% with the first row alone. That
   leaves out the efficiency loss, which by this arithmetic is four times larger. The China rows
   together give about -0.01%, so the measured value needs a further gain of about +0.015%. The
   only first-order gain left is the third-country terms of trade, the textbook reason a large
   country's small tariff raises its welfare in long-run quantitative trade models (Costinot and
   Rodriguez-Clare 2014, optimal tariffs). Fajgelbaum et al. estimate complete pass-through and
   report a short-run loss that sets this channel near zero. So the candidate root cause is an
   object mismatch: the model scores a long-run general-equilibrium steady state (1,200 ticks)
   against a short-run measured figure.
2. This is not yet established. The same residual would appear if the rebate or a payment leg
   were miscounted in pop income. Only the measured split separates the two, and it has not been
   run.
3. Even at zero terms-of-trade gain the China-only shock at 2000 exposure gives about -0.015%
   (estimate), above the band's upper end -0.02%. Fajgelbaum's figure covers all 2018 US tariffs
   and all partners at 2017 exposure (econ SPEC, the US-China row). The band may be unreachable
   by the like-for-like China-only case on the 2000 pack. That is a band-object question for D2,
   not a reason to move the band.
4. The pass-through proxy is China's absorption-weighted buyer price of the covered goods, mostly
   home-sourced, not the border price of China's exports to the US. It passes, but it does not
   measure what Amiti, Redding and Weinstein measure.
5. Under the E3 rule the base is not stationary (max |dlnp| 5.0), so the E3 numbers (USA -8.6%,
   proxy 1.73) are not scores (as in `docs/research/rfc0350-bands-fitted.md`).

## Decisions

### D1. How is the US-China welfare sign miss classified?

Options:

- A. Measure first, with the rule fixed now: the pack test `us_china_2018_is_reported` prints the
  US terms (d ln I, traded and local price terms, rest-of-world d ln I, import share) and the
  third-country terms of trade T = (d ln I_US - d ln I_row) x imports. At the next rescore (the
  #703 refit), if T is at least the measured welfare plus the hand efficiency loss
  (+0.015%) within a factor of 2, the miss is a horizon mismatch: a tier-2 ADR under ADR 0257
  names the unbuilt short-run price response (#200, the short-run elasticity band) as its owner
  mechanism, and the gap stays pinned. Otherwise it is treated as an accounting defect: a bug
  issue, root-cause fix, rescore. The miss stays a gate miss until then.
- B. Classify as tier-2 now on the exposure note's reasoning: closes the item today, but on an
  argument whose arithmetic does not close (item 1).
- C. Treat as a defect now and search the rebate and payment code before measuring: may be a
  search for a bug that does not exist; the decomposition is one pack run.

Recommendation: A, because it settles bug against mechanism with one run that is already
scheduled, and fixes the pass rule before the result is seen.

Decision: A, recommended, taken under Antonio's standing no-wait rule (2026-11-28), 2026-11-30;
Antonio may override.
Row: ADR 0416

### D2. Is the band's object revisited?

Options:

- A. After D1's measurement, if the China-only case cannot reach the band at zero terms-of-trade
  gain, a separate RFC proposes the like-for-like all-partner 2018 shock (Fajgelbaum Table I in
  full, with retaliations), transcribed from the paper before any run. The band does not move.
- B. Leave the China-only shock as the only case.

Recommendation: A, because the band's source covers all partners and the shock file does not.

Decision: A, recommended, under the same rule, 2026-11-30.
Row: ADR 0416

## Remaining gap

USA +0.0044% against [-0.1%, -0.02%], wrong sign. Reason: not established; candidate is the
long-run third-country terms of trade (item 1) against the short-run figure. Pinning test:
`us_china_2018_record_is_the_wrong_sign_miss` (CI, on
`crates/ceteris-calibrate/tests/data/benchmark/us-china-2018-record.json`), and
`us_china_2018_is_reported` (pack, fails if the verdict moves). Owner: Antonio.

## Spec changes

- econ SPEC, the US-China 2018 row of the benchmark table: points to this RFC, ADR 0416.
