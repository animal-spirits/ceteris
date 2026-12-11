# RFC 0451. P5a gate item 2 pre-registered: the policy-rate shock, its windows and its scoring

Status: accepted
Date: 2026-12-11
Design sections: 9.2, 14.5, 17, 21.1
Release: 1.0, P5a (#1099)
Research: [P5a gate item 2: what a policy-rate shock should do, and how the gate scores it](../docs/research/p5a-policy-shock-preregistration-2026-12-11.md)

## Summary

Gate P5a item 2 asks that "a policy-rate shock moves credit, output, inflation and the exchange
rate with plausible signs and lags", with no shock, horizon, window or tolerance. The development
laws require pass criteria fixed before the run. This RFC fixes the shock (D1), the measures and
windows (D2) and how the gate scores them (D3), from the monetary-shock literature, before any
P5a gate run. It changes no model behaviour.

## Decisions

### D1. The shock

Options:

- A. A 100 bp addition to the United States' floating rule in month 12 of the run, decaying with a
  half-life of P210 = 3 months (P209 = 100 bp), the rule's own feedback left in the path; run on
  the P5a gate configuration with `section.monetary`, `section.currencies` and `section.fx` on,
  scored on the full pack and checked on the CI pack at its largest floating economy. The size the
  studies report per; the persistence of Christiano, Eichenbaum and Evans's (1999) funds rate,
  back to zero by about six months; the country most of the evidence measures.
- B. A one-month 100 bp impulse: the rule has no smoothing, so the rate is back at the rule's value
  the next month, far shorter than any estimated shock.
- C. Shock every floating country in turn: one branch ensemble per country for a criterion whose
  evidence is mostly from one economy; regime-dependent transmission (Brandao-Marques et al. 2020)
  makes a pooled pass ill-defined.

Recommendation: A, because it matches the size and persistence of the measured shocks in the
economy they were measured in, and the exchange rate the item names exists only with the currency
layer and its rule on.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0619

### D2. Measures and windows

Options:

- A. Months h after the shock, horizon 48, paired log differences:
  - Output, real value added of the shocked country: trough at h 6 to 30; mean over h 6 to 24
    below zero; trough depth between 0.1% and 3%.
  - Inflation, read through its consumer price level: the level's paired log difference at h is
    the inflation response cumulated over months 0 to h. No criterion before h 12; mean over h 24
    to 48 below zero, so cumulated inflation is below baseline two to four years out.
  - Exchange rate, its nominal effective rate on base-year trade weights (up is appreciation):
    mean over h 0 to 2 above zero; largest appreciation at h 0 to 36.
  - Credit, the real stock of loans to its private non-financial agents: no criterion before
    h 12; mean over h 12 to 36 below zero.

  Each window holds the measured timings with margin: output troughs at 7 to 21 months (IMF EMDE
  panel, Gertler and Karadi 2015, Romer and Romer 2004 as read by Coibion 2012, CEE 1999); a lower
  price level two to four years out with no reliable first-year sign (the price puzzle, Romer and
  Romer's flat prices); appreciation on impact for pure policy surprises (Grundler, Mayer and
  Scharler 2023) with a peak up to three years out in VARs (Eichenbaum and Evans 1995, Scholl and
  Uhlig 2008); total credit falling with a lag after an early rise in business credit lines
  (den Haan, Sumner and Yamashiro 2007; Barraza, Civelli and Zaniboni 2019).
- B. Signs only, at one horizon each: passes a response of any size and either timing.
- C. Point targets fitted to one study's impulse responses: the studies disagree by a factor of
  four on output depth; one of them as the target fails models consistent with the others.
- D. A, with inflation scored as its own monthly or twelve-month rate in a window: every study
  cited reports the price level (CEE 1999, Romer and Romer 2004, Gertler and Karadi 2015, the IMF
  EMDE panel), so no measured timing fixes an inflation window, and a month-on-month rate adds
  noise the level integrates out.

Recommendation: A, because it fixes the signs and lags the item names at windows that every
identification family supports, scores inflation on the measure those studies report, and bounds
output depth by the spread of the estimates rather than by one of them.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0620

### D3. Scoring

Options:

- A. Paired branch and baseline over the spec 14 ensemble, K = 32 members (RFC 0378's size). A sign
  criterion is met when the 90% CRN interval of its window mean lies wholly on its side of zero;
  a timing criterion is read on the ensemble mean path; the depth band on the ensemble mean
  trough. Each response holds exactly 32 members, or the item is not met. The item is met when
  every criterion is. A run with no stock of private loans does not
  meet the credit criterion: the item stays unmet until the P5a build provides one; absence is not
  a waiver.
- B. Every member meets every criterion (RFC 0378 D2): sign criteria are statements about the mean
  effect, and single-member noise near a window edge would fail a model whose mean effect is
  clear.
- C. Score credit at P5b, where bank credit is built: moves a criterion out of the gate the plan
  puts it in, which is a gate change reserved to Antonio.

Recommendation: A, because it scores means with the engine's own intervals, as spec 14.5 reports
effects, and keeps the gate's four outcomes in the gate.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0621

## Pass criteria

This RFC is the pass criterion of P5a gate item 2. It is fixed before any gate run and changes
only by a later RFC that records the old and new values and why. `ceteris_calibrate::policy_shock`
scores paired responses against D2 and D3; its tests check that a textbook response meets every
criterion, that a run without private loans, an early output trough, a response too small and a
depreciation each fail, and that a first-year price puzzle is not scored. The shock edit and the
gate run (`policy_rate_shock_has_plausible_signs_and_lags`) come with the P5a build that gives
the rate a path to demand and credit; today the rate reaches the economy only through the
exchange-rate rule and no private loans exist, so the item is unmet. That work is #1188.

## Spec changes

- specs/p5/PLAN.md, gate P5a item 2 and B4: point to this RFC.
- specs/money/SPEC.md, test plan row for the P5a policy shock: the windows and scoring.
- spec/17: P209 shock size and P210 shock half-life (validation).
- spec/21 21.1 item 6: names the pre-registration.
