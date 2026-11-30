# RFC 0405. Good-level tariffs and pair effects for the direct theta per class

Status: accepted (source, estimator and data handling); the estimate lands owner-side, and whether
the model switches to it stays the owner's decision
Date: 2026-11-30
Design sections: 5.4, 15.2, 17.1; `specs/trade/SPEC.md`; ADRs 0005, 0022, 0023, 0027, 0050, 0101
Release: 1.0, P9 (#806, from the #241 diagnosis)
Research: [Good-level tariffs for the direct theta per class](../docs/research/theta-tariff-source-2026-11-30.md)

## Summary

The direct PPML theta per class (ADR 0022) uses the pack's tariffs, the importer's WDI rate for
two groups times "outside an agreement", so it reads the agreement effect as a tariff elasticity
and compresses the class spread (#241). A directed-pair effect absorbs the agreement, and tariffs
that vary by good within a pair then identify each class's theta (synthetic test: every class
within 10 percent). #806 decided (2026-11-30, under Antonio's standing instruction of that day):
MAcMap-HS6 2001 as the tariff source, read from the cache for estimation only, and a pooled PPML
with directed-pair effects as the theta estimate. The pack format does not change.

## Decisions

### D1. Which tariffs identify theta per class?

Options:

- A. MAcMap-HS6 2001 (CEPII, in the Fontagne, Guimbard and Orefice 2022 replication package):
  bilateral applied tariffs with every agreement and preference and ad valorem equivalents of
  specific duties, HS6 revision 2007, 152 importers. Licence CC BY-NC-SA on CEPII's page (the
  Mendeley page shows CC BY 4.0; the stricter reading holds), so fetch only and closed-source-only.
- B. WTO IDB MFN rates by line with the agreement dummy as now: no preferential margins, so
  agreement pairs carry no tariff contrast; non-commercial as well.
- C. UNCTAD TRAINS preferential rates: login, no redistribution, no ad valorem equivalents of
  specific duties.
- D. Teti Global Tariff Database: no licence stated (rejected in `sources.toml`).

Recommendation: A, because it is the only source that is bilateral, includes preferences and
specific duties, and downloads without a login. Its 2001 rates stand for 2000, a gap recorded in
the report.

Decision: A, recommended, under Antonio's standing instruction of 2026-11-30 (decide by
evidence, accepted now); Antonio may override.
Row: ADR 0503

### D2. The estimator

Options:

- A. One pooled PPML of international flows on, per class, ln(1 + t) and ln tau (S05), with
  directed-pair, exporter-good and importer-good effects, clustered by unordered pair (Yotov et al.
  2016). A good's tariff for a pair is the simple mean of its HS6 lines (an import-weighted mean
  gives a prohibitive line no weight; Anderson and Neary 2005); HS 2007 lines go to goods by the
  OECD key's HS 2007 version. Every gravity fit (P01, P05, P04) takes the good-level tariffs, rows
  without a rate dropped. Without the file the fits keep the two groups and a stop rule fires, so
  nothing is written.
- B. Per class fits as now, with good-level tariffs but no pair effect: the agreement still loads
  on the tariff wherever preferences and agreements coincide.
- C. Caliendo and Parro (2015) triple differences: drops the multilateral resistance terms the
  fixed effects already carry and keeps only triangles with full tariff data.

Recommendation: A, because it is the specification the synthetic test validates and the one
gravity practice uses for trade-policy effects.

Decision: A, recommended, under the standing instruction; Antonio may override.
Row: ADR 0504

### D3. Where the tariffs live, and what the estimate is

Options:

- A. In the cache only. The owner extracts the 2001 table to `macmap-hs6-2001.csv` (importer,
  exporter, hs6, ave), and `ceteris gravity` reads it; the pack keeps its two-group tariffs, which
  the kernel uses. A theta fitted on non-commercial data is a research estimate, as P53's rho on
  TRAINS is (ADR 0027): reported against the class values of ADRs 0023 and 0101, and not shipped
  in the paid build unless an open source with the same content appears.
- B. A pack table of tariffs per importer, exporter and class (#806 step 3): a format change, and
  it would put share-alike, non-commercial data in the pack.

Recommendation: A, because the estimate needs the data only at estimation, and the licence keeps
them out of the pack.

Decision: A, recommended, under the standing instruction; Antonio may override.
Row: ADR 0505

## Spec changes

- 15.2 Direct structural estimation: theta\_g with directed-pair effects on good-level tariffs.
- 17.1 P01: the direct estimate's tariffs and estimator, research-only (ADRs 0503 to 0505).
- `specs/trade/SPEC.md`: the theta row of the parameter table names the estimator.
- `crates/ceteris-pack/config/sources.toml`: `cepii-macmap` entry; the P53 note's line on MAcMap
  now points to it.

## Consequences

- `ceteris gravity` fits P01 by `theta_pairs` when the cache holds the file, and every fit uses
  its tariffs; without it a stop rule fires and the report says so.
- The fetch and the rerun on 2000 BACI are owner-side (the egress proxy refuses cepii.fr and
  data.mendeley.com). If the file's columns or HS revision differ from the reader's, the reader
  fails naming what it found.
- The PPML class spread of the P4 free-moment gates (15.7, at least 3) is measured on the model's
  flows and the pack's tariffs; this RFC changes the estimator of the data's theta, not that gate.

## References

- Anderson, J. E. and Neary, J. P. (2005). Measuring the Restrictiveness of International Trade
  Policy. MIT Press.
- Caliendo, L. and Parro, F. (2015). Estimates of the trade and welfare effects of NAFTA. Review
  of Economic Studies 82(1).
- Fontagne, L., Guimbard, H. and Orefice, G. (2022). Tariff-based product-level trade
  elasticities. Journal of International Economics 137.
- Guimbard, H., Jean, S., Mimouni, M. and Pichot, X. (2012). MAcMap-HS6 2007, an exhaustive and
  consistent measure of applied protection in 2007. International Economics 130.
- Yotov, Y. V., Piermartini, R., Monteiro, J.-A. and Larch, M. (2016). An Advanced Guide to Trade
  Policy Analysis: The Structural Gravity Model. WTO and UNCTAD.
