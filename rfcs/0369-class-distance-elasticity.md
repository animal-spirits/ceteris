# RFC 0369. Per-class distance elasticity for the held-out H2 misses

Status: accepted
Date: 2026-11-29
Design sections: 5.4, 15.3, 17.1 (P158, P179); ADRs 0092, 0264, 0272, 0375, 0376, 0412
Release: 1.0 (P4 calibration; no kernel change)
Research: [Held-out per-class H2 at the d5e2 fit](../docs/research/h2-held-out-classes-2026-11-29.md); issue #700

## Summary

The d5e2 fit meets the pooled H2 band, but ADR 0272 D4's held-out class coefficients miss in
classes 0, 1, 2 and 4 (z +6.1, -2.4, -9.3, +9.1); class 3 is within by its wide s.e. The study finds
the theta-invariance the one-epsilon form claims is rejected by the data alone (class 0 against
class 1 differ by 5.7 s.e.), the freight baseline differs by class in an order the data do not
share, and class 4 is capped by its ICIO share at a >= 0 for any epsilon. Classes 0 to 2 are
reachable inside calibration if s_c (P179) is fitted per class to the class's own coefficient;
class 4 is not. This RFC asks how to treat the gated classes, how to read D4's ablation, and which
s.e. the check uses. No band of RFC 0350 moves.

## Decisions

### D1. How are the class 0 to 2 misses resolved?

Options:

- A. Fit s_c per class to the class's own distance coefficient, s_c in [0, s_max] with s_max above 1
  (estimate needed: class 0 about 1.42), subject to the class's ICIO share at nu >= 0 as now;
  epsilon stays the common scale. Amends ADR 0272 D3 and D4 and P179. The class coefficients become
  targets, so the held-out test moves to ADR 0264's per-class theta recovery on ln distw and the Eaton
  and Kortum six-interval check, which D4 already names. Calibration only: the kernel already
  carries s_c. Needs one Mac refit and the RFC 0350 rescore.
- B. Keep one epsilon; record classes 0 to 2 as tier-2 known misses (ADR 0257) traced to the
  theta-invariant form, pinned, owner Antonio, revisited at P9's joint estimation (ADR 0022,
  freight and mode shares by class, ADR 0269).
- C. Fit freight per class now instead of the dark cost (mode-share moments). Not possible before
  P9's data; listed for completeness.

Recommendation: A, because the data identify a separate distance elasticity per class at 5 to 9
s.e., which is the standard multi-sector gravity form, and it needs no kernel change. Its risk:
class 2's s_c at 0 may hide a freight mis-scale that only P9 can separate; P9 re-splits freight and
dark cost on the same targets.

Decision: A, Antonio, 2026-11-29 (question card, held-out H2 thread). Implementation, the Mac
refit and the RFC 0350 rescore follow in #703, after the #684 refit.
Code (#703): `epsilon::fit_class_scales` runs after the pooled epsilon root, epsilon held as the
common scale; per class s_c in [0, 4] and its groups' nu are solved together by Newton (the class
coefficient and the shares; alternating the two settled too slowly on the fixture), and a class
whose nu would fall below 0 takes the share root below its coefficient root (reported as capped); with `theta_fit`, the class of good 2 keeps its s_c
(theta_2 carries it, RFC 0355 D3). The pooled coefficient is reported, not refitted, after the
class fit. The theta-recovery and six-interval checks are #707 (`ceteris_calibrate::held_out`, tolerances in
the econ SPEC, H2 per theta class). The Mac refit is the fit at 5dcc661
(`crates/ceteris-calibrate/fits/epsilon-5dcc661.json`), which the flagship rescore of
run-20261202T185252Z used (#802): classes 0 to 3 within 2 s.e., class 4 outside at its share root
(study, Outcome, per-class fit).
Row: ADR 0415

### D2. How is ADR 0272 D4's ablation read for epsilon's default?

Options:

- A. By the sum of squared class z, with the pooled band (RFC 0350, a hard gate) required: the fit
  (129 over classes 0 to 2, 214 over all) beats epsilon 0 (532, 648), so epsilon stays on.
- B. By the count of classes within: epsilon 0 has 2, the fit 1, so epsilon goes off by default and
  the pooled band fails at -0.470.

Recommendation: A, because a count rule switches off the only mechanism that meets an accepted hard
gate, and D4 fixed no scoring rule; this states one before any refit is read.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-11.
Row: ADR 0652

### D3. Class 4 (fuels)

Options:

- A. Record it as the exempt known miss P179 already names, traced to the missing near-pair cost
  structure (distance cost on domestic legs, the d_0 study's option 3, or a pipeline and overland
  mode for fuels), both kernel changes after the freeze; owner Antonio; pinned.
- B. Open the structural change now as the named exception to the kernel freeze.

Recommendation: A, because the miss is not an RFC 0350 band and does not block the freeze, and the
two structural candidates need their own data and spike.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-11. The 5dcc661
record holds it: class 4 alone outside (z +8.9), at its share root s_4 0.416.
Row: ADR 0653

### D4. Which s.e. does the held-out check use?

Not an option: ADR 0272 D4 names pair-clustered s.e., and `Gravity::coefficient` uses HC0 on
ordered pairs. The calibrate tool is brought to the ADR (cluster on the unordered pair, as
`ppml` already supports), and the held-out record is rewritten at the next refit. Class 1 may pass
under it (estimate); classes 0, 2 and 4 miss at any plausible inflation. Recorded here so the
change is not read as a criterion moved after a result. Code (#703): the held-out data s.e. is
`Gravity::clustered`, the same dummy-variable PPML (`ppml::fit_clustered`) with the s.e. clustered
on the unordered pair.

## Spec changes

- 17.1 P179 (ADR 0415): s_c fitted per class to the class's own distance coefficient, range above 1,
  subject to the share; the held-out test moves to the theta recovery and interval checks (amends
  ADR 0272 D3 and D4, ADR 0375).
- 17.1 P179 (ADRs 0652, 0653): the held-out record is read by the sum of squared class z with the
  pooled band required, and class 4's gap is the exempt known miss. D4 needs no row (ADR 0272 D4).
