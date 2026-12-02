# RFC 0411. What each RFC 0350 band measures, and the border pass-through score

Status: accepted
Date: 2026-12-02
Design sections: 15.7; ADRs 0364, 0365 (RFC 0350 bands), 0416 (RFC 0372)
Release: 1.0 (P4 gate; scorer only, no kernel change)
Research: [Comparable-model benchmarks](../docs/research/comparable-model-benchmarks-2026-12-01.md) (R2); issue #897

## Summary

Three RFC 0350 bands name a number without naming the object it is a number of, and the
literature reports each object at more than one value. The H2 band is read against a PPML
coefficient with exporter and importer fixed effects; the US-China pass-through band against the
border import price of Chinese goods (Amiti, Redding and Weinstein 2019); the short-run trade
elasticity band against the one-year horizon after a tariff change (Boehm, Levchenko and
Pandalai-Nayar 2023), whose impact value (0.26) lies outside the band. This RFC writes each
comparator into 15.7. It also finds that the run does not score the pass-through it names: the
recorded 0.941 is a proxy, China's absorption-weighted buyer price of traded goods, mostly
home-sourced (RFC 0372, diagnosis item 4; econ SPEC, the US-China row). The run records origin
unit values per country pair, so the like-for-like measure is computable. No band moves.

## Decisions

### D1. Does 15.7 name the literature comparator of each band?

Options:

- A. Name them in 15.7: H2 is the PPML distance coefficient with exporter and importer fixed
  effects (like-for-like value -0.84, Yotov et al. 2016), which is what
  `ceteris_reference::ppml::distance_elasticity` estimates; US-China pass-through is into the US
  tariff-inclusive border price of Chinese goods (Amiti, Redding and Weinstein 2019: 0.995, s.e.
  0.04), not retail or buyer prices; the short-run trade elasticity is the one-year response after
  the tariff change (Boehm, Levchenko and Pandalai-Nayar 2023: 0.76, s.e. 0.11).
- B. Leave 15.7 as it is; the comparators stay in the study.

Recommendation: A, because a band without its object can be passed by measuring a different
object, and the study found exactly that for pass-through (D2). No band moves.

Decision: A, recommended, under Antonio's standing instruction of 2026-11-30 (decide by
evidence, accepted now); Antonio may override.
Row: ADR 0517

### D2. How is the US-China pass-through scored?

Options:

- A. On the US border price of Chinese goods: `benchmark::border_pass_through`, the change in ln
  of origin unit value times (1 + tariff) over the change in ln (1 + tariff), summed over the
  traded goods whose tariff moved and that ship from CHN to USA in both runs, weighted by base
  value. 1 means the Chinese export price did not move. The proxy is printed beside it.
- B. Keep the proxy and note its object.

Recommendation: A, because it is the object Amiti, Redding and Weinstein estimate, from data
the run already records (`flows::MeanFlows`, origin value and units per pair), and the proxy can
pass while the border price does not.

Decision: A, recommended, under Antonio's standing instruction of 2026-11-30 (decide by
evidence, accepted now); Antonio may override.
Row: ADR 0518

## As built

- `benchmark::Outcome` carries the window's pair value and units and each pair's tariff;
  `benchmark::border_pass_through` computes D2.
- `border_pass_through_reads_the_exporter_price_of_the_goods_whose_tariff_moved`: hand outcomes,
  complete and three-quarter pass-through, NaN with no tariff change.
- `a_tariff_passes_through_to_the_border_price_by_at_most_its_size` (zoo statics, Armington toy,
  bounds fixed before the run): a 10-point tariff passes through 0.722 (in (0, 1]).
- `us_china_2018_is_reported` prints the border pass-through with its band and the proxy. The
  pack value is measured at the next rescore (the flagship run); until then the recorded 0.941 is
  the proxy's.

## Spec changes

- 15.7: the H2, US-China pass-through and short-run elasticity bands name their comparators
  (ADR 0517); the pass-through is scored on the border price (ADR 0518).
- econ SPEC, the US-China row: pass-through is scored on the border price; the proxy is
  reported beside it (ADR 0518).
