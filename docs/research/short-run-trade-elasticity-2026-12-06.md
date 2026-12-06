# How fast sourcing adjusts to a tariff: taking rho from the evidence

Date: 2026-12-06. Issue: #200 (`specs/p3/PLAN.md` Branch E; ADRs 0027, 0095). Main 9f2cb85.
Stage: Right. No run was made for this study: the fit target, the measurement and the gate are
fixed here before any number is computed.

## Question

ADR 0027 gives every theta class a monthly rate rho_c (register P53) at which cross-border
sourcing adjusts toward the long-run gravity kernel; switch S12 is instant (rho = 1) by default.
E1a and E1b built the mechanism (#316, #319). The fit of rho from BACI local projections around
the 2018-19 tariffs (`ceteris calibrate rho`, #351, #354) failed its pre-shock placebos twice,
and the 2026-11-11 report records it. Antonio requeued #200 on 2026-12-05. Three questions:
where rho comes from, how the model's short-run elasticity is measured so that it is the object
the evidence measures, and when S12 turns on.

## What exists

- **Mechanism.** The lagged crossing kernel blends in logs toward its target at rate rho_c, and
  the shares read origin prices smoothed at the same rate (ADR 0027, E1a and E1b). On a toy world
  the foreign access term follows f^(1 - (1 - rho)^n) after a permanent tariff change
  (`tariff_elasticity_path_matches_closed_form`). The steady state does not depend on rho.
- **Register.** P53: half-life 24 months, prior 12 to 48 months, from Boehm, Levchenko and
  Pandalai-Nayar (2023; BLP-N below). All classes equal; no class-specific evidence is cited.
- **Gate.** 15.7 already fixes the P4 free moment: the short-run trade elasticity in [0.5, 1.5]
  at the one-year horizon after the tariff change (BLP-N: 0.76; the impact value is not the
  object, ADR 0517), long run over short run at least 1.5, "from the gate after #200".
- **The failed fit.** `ceteris_calibrate::rho` regresses class-pair log flow changes on pair
  tariff changes by year and grid-searches the half-life. The trade war breaks the identifying
  assumptions BLP-N rely on: its tariffs are discriminatory, between the two largest partners,
  announced months ahead and concurrent with China-specific demand shocks; class-pair aggregates
  with pair and year effects leave importer-class-year and exporter-class-year shocks in the
  error (roadblock recon 2026-11-08, section 2). Its data (Teti, TRAINS) are non-commercial.
- **Levels differ.** The model's long-run elasticity is theta_c (ADRs 0092, 0095): 2.91 to 16.91
  by class. BLP-N's long run is 1.75 to 2.25 on trade values exclusive of tariffs, pooled over
  products. The two levels measure different objects at different aggregation and are not
  reconciled here.

## Evidence

BLP-N (2023, AER 113(4); NBER w27064, revised November 2022), read from the working paper:

- Baseline local projections of Δh ln X (t - 1 to t + h, annual, trade values exclusive of
  tariffs) on the instrumented MFN tariff change Δ0 ln τ, with importer-HS4-year,
  exporter-HS4-year and importer-exporter-HS4 effects, lagged controls, and each importer's top-10
  partners dropped. h = 0 is the year of the change.
- Impulse response, Figure 2 (p. 17): 0.26 at h = 0, 0.76 at h = 1 and 2.12 at h = 10 are
  labelled in the text; the bar labels read 0.85, 1.02, 1.02, 1.24, 1.30, 2.06, 1.90, 1.93 for
  h = 2 to 9 (assigned by position). Standard errors: 0.33 at h = 10 (Table 1, column 9); the
  per-horizon errors of Table 3 (0.07, 0.11, 0.15, 0.19, 0.23, 0.32 at h = 0, 1, 3, 5, 7, 10)
  were read only from a summary and are unverified.
- "Over the first 7 years, the elasticity converges smoothly to the long-run value, and then is
  stable for years 7-10" (p. 16). The long run is 1.75 to 2.25.
- By HS section the long run ranges from 0.75 to about 5 and the one-year value from 0.5 to about
  1.5 (Section 4.1, Figure 3); the per-section values are in a figure only, with no speeds.

So the evidence pins the shape of the response, the ratio of the one-year to the ten-year
elasticity, 0.76 / 2.12 = 0.358, with both numbers labelled in the text. It does not pin a
speed per class.

A sanity check, not a fit: if the share response at month n is 1 - (1 - rho)^n and annual flows
average the months of a year, a tariff change at the start of year 0 gives a one-year to ten-year
ratio of 0.358 at a half-life of about 29 months, and a change at mid-year about 19 months; a
least-squares fit to the whole labelled path puts the half-life at 26 to 37 months. Every value
is inside P53's prior. The model's own measured response need not follow this form: the
ex-tariff value adds an instant term, posted prices respond, and the flows are general
equilibrium. So the fit must be made in the model.

## Options

### Where rho comes from

1. **Repair the BACI fit** (HS6 local projections with three-way effects, LP-DiD with clean
   controls). Fixes the placebo failure in principle; needs non-commercial data, the Mac, and an
   HS6 build that does not exist; the trade war still violates BLP-N's design.
2. **BLP-N's MFN design on BACI 1996-2018.** The cleanest identification; the same licence wall
   and a larger build.
3. **Closed form from two published points.** Fast, but maps the published ratio through a
   response form the model does not have (the sanity check above): a measurement mismatch of the
   kind ADR 0517 exists to prevent.
4. **Indirect inference in the model against the published shape.** Run BLP-N's projection on the
   model's own flows after small discriminatory tariff changes, and choose rho so that the
   model's one-year over ten-year ratio equals BLP-N's 0.358. Theta-free (the ratio removes the
   level), licence-clean (published coefficients only), the like-for-like object, and the
   falsification of E2b turned into the fit.

### One rate or one per class

1. One rate for every class: what the evidence pins (a pooled shape).
2. A rate per class: no per-class speed is published; the section ranges are levels in a figure.

### What turns S12 on

1. The fit alone.
2. 15.7's free moment on the same measurement (one-year elasticity in [0.5, 1.5], long run over
   short run at least 1.5), plus the gates any default change passes (goldens re-blessed as a
   reviewed event, V1 nesting unchanged, the P2 and P3 gates).

## Recommendation

Source 4, one rate, switch-on by 2. The fitted ratio makes long run over short run 2.79, so the
second condition of the free moment follows from the fit; the first, the one-year level, then
tests the model's long-run level against BLP-N's (theta, not rho). If it fails, S12 stays off,
as #200's acceptance requires, and the failure is recorded against theta. The fit and the gate
run on the CI pack in CI (report-only) and on the full pack owner-side; P53 and the default take
the full pack's values. The UK Global Tariff of 2021 (open data) is the out-of-sample check
when runs reach 2021.

## Not measured

Everything: the fit and its gate follow the RFC.
