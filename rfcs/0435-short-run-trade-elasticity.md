# RFC 0435. How fast sourcing adjusts to a tariff: rho by indirect inference

Status: accepted
Date: 2026-12-06
Design sections: 15.7, 17
Release: 1.0, P3 Branch E (#200); the free moment is a P4 gate
Research: [How fast sourcing adjusts to a tariff: taking rho from the evidence](../docs/research/short-run-trade-elasticity-2026-12-06.md)

## Summary

ADR 0027's partial adjustment of cross-border sourcing (register P53, switch S12) is built but
off, and its fit from BACI local projections around the 2018-19 tariffs failed its placebos
twice: the trade war breaks the identification of Boehm, Levchenko and Pandalai-Nayar (2023), the
benchmark P53 cites. This RFC takes rho from that benchmark's published impulse response by
indirect inference in the model: run their projection on the model's own flows after small
discriminatory tariff changes, and choose one rate for every class so that the model's one-year
over ten-year elasticity equals theirs, 0.76 / 2.12. The ratio removes the long-run level, which
in the model is theta_c (ADRs 0092, 0095) and is not reconciled with theirs here. S12 turns on
only if the same measurement passes 15.7's free moment at the fitted rate on the full pack, and
the gates of a default change pass; otherwise it stays off, as #200's acceptance requires.

## Decisions

### D1. Where does rho come from?

Options:

- A. Repair the BACI fit (HS6 projections with three-way effects, LP-DiD): non-commercial data, a
  build that does not exist, and the trade war still breaks the design.
- B. BLP-N's MFN design on BACI 1996-2018: the cleanest identification, the same licence wall.
- C. A closed form from two published points: maps their ratio through a response form the model
  does not have (the ex-tariff value's instant term, price responses, general equilibrium).
- D. Indirect inference in the model: the rate at which the model's projection, D2, gives a
  one-year over ten-year ratio of P198 = 0.76 / 2.12, both labelled in BLP-N's text (p. 17).

Recommendation: D, because it is the like-for-like object (ADR 0517), needs only published
coefficients, and does not depend on the long-run level.

Decision: D, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-06.
Row: ADR 0586, P198

### D2. How is the model's elasticity measured?

Options:

- A. The closed-form share response of the kernel (`tariff_elasticity_path_matches_closed_form`):
  partial equilibrium, and not trade values.
- B. BLP-N's projection on the model's flows. On a calibrated pack, frictions on, K members per
  arm under common random numbers: at month 24 every (importer, exporter, tariff group) rate
  between countries with provinces moves by a draw uniform on [-P199, P199], P199 = 0.05, floored
  at 0 (one fixed draw); the regressor is the realised change in ln(1 + tau). For each traded
  good, international pair and horizon h = 0 to 10, the dependent variable is the member mean of
  ln X(branch) - ln X(baseline), X the year's ex-tariff value at origin prices summed over the 12
  ticks of year 2 + h (the arms agree up to month 24, so this is BLP-N's change from t - 1).
  Exporters among the importer's top 10 in the good in the year before the change are dropped,
  as are pairs with no flow in either arm. OLS with importer-good and exporter-good effects,
  pooled over goods.

Recommendation: B, because it measures what BLP-N measure, and the pairing removes the trends
they need controls for.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-06.
Row: ADR 0587, P199

### D3. One rate, or one per class?

Options:

- A. One rate for every theta class (P53 equal across classes).
- B. A rate per class: no per-class speed is published; BLP-N's sections give levels in a figure.

Recommendation: A, because the evidence pins one pooled shape.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-06.
Row: ADR 0588

### D4. How is the rate found, and what if it cannot be?

Options:

- A. A grid over half-lives, nearest point.
- B. Bisection on the half-life H in [1, 240] months (rho = 1 - 2^(-1/H)) for the root of the
  model's ratio minus P198, to 0.5 months; if the ratio does not cross P198 in the bracket, the
  fit fails and is reported with the ratios at both ends. The full path h = 0 to 10 is reported
  beside BLP-N's, with no criterion on it.

Recommendation: B, because it is exact to the stated resolution and says when the model cannot
reach the target.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-06.
Row: ADR 0589

### D5. When does S12 turn on, and with which value?

Options:

- A. When the fit succeeds.
- B. When, at the fitted rate on the full pack, D2's measurement passes 15.7's free moment (the
  one-year elasticity in [0.5, 1.5], long run over short run at least 1.5), and the gates of a
  default change pass: goldens re-blessed as a reviewed event, V1 nesting, the P2 flagship gate
  and P3 gate items 1 to 3 and 6. P53 takes the full pack's fit. The CI pack runs the fit and the
  free moment report-only. If the one-year level fails, S12 stays off, P53 records the fit, and
  the level is filed against theta. The UK Global Tariff of 2021 (open data) is the
  out-of-sample check once runs reach 2021.

Recommendation: B, because the free moment was fixed before this fit (ADRs 0364, 0517), and #200's
acceptance turns S12 on only past a falsification test.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-06.
Row: ADR 0590

## Spec changes

- 15.7, free-moment gates: the short-run elasticity is measured by D2's projection, and S12's
  default follows D5 (ADRs 0586 to 0590).
- 17: P53's source (ADRs 0586, 0588); P198 (target ratio), P199 (tariff draw half-width).
