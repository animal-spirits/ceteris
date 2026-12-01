# Good-level tariffs for the direct theta per class: source and estimator (#806)

Date: 2026-11-30. Feeds RFC (#806). Desk study; the synthetic test is the only run.

## The problem

The #241 diagnosis (`reports/theta-ppml-diagnosis-2026-11-30.md`) found why the direct PPML theta
per class compresses the class spread: the pack's tariffs are the importer's WDI rate for two
groups (primary, manufactured) times "outside an agreement", ln(1 + t_odg) = c_dG (1 - A_od). The
tariff then moves with the agreement dummy, and a fit with exporter-good and importer-good effects
reads the agreement's whole effect on trade as a tariff elasticity. On synthetic data with a known
agreement effect the per-class fit returns theta above 1 when every true theta is 0
(`theta_by_class_reads_an_agreement_effect_as_a_tariff_elasticity`). A directed-pair effect
absorbs the agreement, and tariffs that vary by good within a pair then identify each class's
slope: every class within 10 percent on the same synthetic world
(`pair_effects_and_good_level_tariffs_recover_the_class_thetas`). This is the usual gravity
practice for trade-policy effects (Yotov et al. 2016, pair effects) and the identifying idea of
Caliendo and Parro (2015), whose tariff variation is across goods and partners with symmetric
pair costs differenced out; their values are the current P01 classes (ADRs 0023, 0101).

## Sources (licence check of 2026-11-30)

| Source | Coverage | Terms found | Verdict |
| --- | --- | --- | --- |
| MAcMap-HS6 (CEPII; Fontagne, Guimbard and Orefice 2022 replication package, Mendeley Data, DOI 10.17632/wd52cwgw73.10, version 10 of 2024-02-06) | Bilateral applied tariffs with every regional agreement and preference, ad valorem equivalents of specific duties and quotas, HS6 (revision 2007), 152 importers and 189 exporters, 2001, 2004 to 2016 every three years | CEPII item page: "Creative Commons BY NC SA"; the Mendeley page shows CC BY 4.0. The stricter reading is taken. Free download, no registration | Usable for estimation, fetch only, closed-source-only; only derived estimates are produced |
| WTO Tariff and Trade Data (IDB) | MFN applied by line, preferential rates for few importers before 2005 | Non-commercial, no redistribution (`wto-tariffs`) | MFN plus the agreement dummy: no preferential margins (GSP, partial preferences), so the contrast within agreement pairs is lost |
| UNCTAD TRAINS via WITS | Preferential rates by pair and product | Login, no redistribution (`unctad-trains`) | Same content for 2000 as MAcMap's inputs, without the ad valorem equivalents of specific duties, and behind a login |
| Teti Global Tariff Database | Bilateral statutory rates 1988 to 2021, HS6 | No licence stated (`teti-gtd`, rejected) | Out |

MAcMap-HS6 is the only one that is bilateral, includes preferences and specific duties, and is
downloadable without a login. Its first year is 2001, one year after the 2000 BACI flows; applied
tariffs move slowly year to year outside accession and agreement start dates, so the year gap is
recorded, not corrected. The download hosts (cepii.fr, data.mendeley.com and its file store) are
refused by the cloud egress proxy, so the file is fetched owner-side.

The non-commercial terms follow the precedent of `unctad-trains` for P53 (ADR 0027): the data
stay out of the pack and the paid build, and a theta fitted on them is a research estimate. P01
keeps its literature values in the paid build unless the owner switches, which is already the
owner's decision (`gravity_2000.toml` is not read by the pack build).

## Aggregating HS lines to goods

A good's rate is the simple mean of its HS6 lines' ad valorem equivalents for the pair. The
import-weighted mean is the common alternative and is biased downward, because a prohibitive line
gets no weight (Anderson and Neary 2005). MAcMap's own weighting by reference groups of
importers (Bouet et al. 2008) needs the group trade files, which the package does not carry for
the P2 goods. HS 2007 lines go to goods through the OECD HS to CPA key's HS 2007 version, as the
other HS readers do for their revisions.

## References

- Anderson, J. E. and Neary, J. P. (2005). Measuring the Restrictiveness of International Trade
  Policy. MIT Press.
- Bouet, A., Decreux, Y., Fontagne, L., Jean, S. and Laborde, D. (2008). Assessing applied
  protection across the world. Review of International Economics 16(5).
- Caliendo, L. and Parro, F. (2015). Estimates of the trade and welfare effects of NAFTA. Review
  of Economic Studies 82(1).
- Fontagne, L., Guimbard, H. and Orefice, G. (2022). Tariff-based product-level trade
  elasticities. Journal of International Economics 137.
- Guimbard, H., Jean, S., Mimouni, M. and Pichot, X. (2012). MAcMap-HS6 2007, an exhaustive and
  consistent measure of applied protection in 2007. International Economics 130.
- Yotov, Y. V., Piermartini, R., Monteiro, J.-A. and Larch, M. (2016). An Advanced Guide to Trade
  Policy Analysis: The Structural Gravity Model. WTO and UNCTAD.
