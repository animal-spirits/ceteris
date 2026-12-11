# Held-out per-class H2 at the d5e2 fit: why four classes miss (#700)

Date: 2026-11-29. Status: analysis. No kernel, trade-core or calibration code changed, no refit run.
Sources: the committed fit `crates/ceteris-calibrate/fits/epsilon-d5e2.json`; the trial checkpoints
of the Mac runs in `~/ceteris-logs/` (owner Mac): `epsilon-d5e2-2026-11-21/checkpoints/` (8 trials),
`diag-eps0.1-2026-11-21/`, `diag-eps0.3-2026-11-21/`, and the #684 refit at d_0 on the smallest
linked distance, `684b/out/checkpoints/` (6 trials, commit b924398). Every model number below is a
trial record from those files; numbers marked "estimate" are interpolated from them.

## The check

ADR 0272 D4 holds out the class coefficients: the PPML distance coefficient on distw, per theta
class, of the model's flows at the data state, against the same regression on the pack's 2000 BACI
flows, each within 2 s.e. of the data's. This is the test of the theta-invariance the form
`ln D = (s_c epsilon / theta_c)(ln d - ln d_0,c)` claims: one epsilon gives every class the same
distance elasticity from the dark cost. P179 (ADR 0375) exempts a class with s_c < 1 and reports
it. The per-class check is not an RFC 0350 band; the pooled H2 band [-1.1, -0.7] is, and it passes
(model -0.75131, data -0.75122).

| Class | Goods | theta | Data (s.e.) | Model eps 0 | Model at fit | z at fit | s_c | Within |
|---|---|---|---|---|---|---|---|---|
| 0 | food, chemicals and metals | 2.91 | -0.864 (0.023) | -0.382 | -0.721 | +6.1 | 1 | no |
| 1 | machinery, electronics, vehicles | 4.14 | -0.662 (0.027) | -0.386 | -0.727 | -2.4 | 1 | no |
| 2 | agriculture, light manufacturing | 7.68 | -0.800 (0.029) | -0.815 | -1.068 | -9.3 | 1 | no |
| 3 | coal and other mining | 9.05 | -0.685 (0.121) | -0.515 | -0.502 | +1.5 | 0 | yes (exempt) |
| 4 | crude oil, gas, refined fuels | 16.91 | -1.429 (0.080) | -0.577 | -0.707 | +9.1 | 0.43 | no (exempt) |

z is (model - data) / s.e.; positive means the model's coefficient is too flat.

Model coefficient per class against epsilon (s_c in brackets where below 1):

| epsilon | Class 0 | Class 1 | Class 2 | Class 3 | Class 4 | Pooled |
|---|---|---|---|---|---|---|
| 0 | -0.382 | -0.386 | -0.815 | -0.515 | -0.577 | -0.470 |
| 0.1 | -0.471 | -0.475 | -0.884 | -0.502 (0) | -0.655 | -0.549 |
| 0.3 | -0.645 | -0.650 | -1.014 | -0.502 (0) | -0.707 (0.555) | -0.692 |
| 0.39003 | -0.721 | -0.727 | -1.068 | -0.502 (0) | -0.707 (0.428) | -0.751 |
| 0.72 | -0.989 | -0.788 (0.641) | -1.170 (0.793) | -0.502 (0) | -0.707 (0.232) | -0.860 |
| 2.0 | -0.990 (0.361) | -0.788 (0.231) | -1.170 (0.286) | -0.502 (0) | -0.707 (0.084) | -0.860 |

## Findings

1. **The data reject theta-invariance on their own.** The data's class coefficients differ by more
   than the check allows: class 0 against class 1 by 5.7 combined s.e., class 4 against class 1 by
   9.1. No single epsilon can put both class 0 and class 1 within 2 s.e. whatever the model's
   baseline, unless the baseline differed by class in just the right way. It does not.
2. **The baseline is class-specific and not ordered like the data.** At epsilon 0 the only distance
   cost is freight on the legs (P04, bulk rates P154 and P155 for classes 3 and 4), which reaches
   trade as theta_c times the ad valorem freight gradient. That puts class 2 (theta 7.68, heavy goods)
   at -0.815, already the data's -0.800, and classes 0 and 1 at -0.38. The dark cost then adds about
   the same slope to every class at s_c 1 (-0.87 per unit of epsilon in classes 0 and 1, -0.65 in
   class 2), so it cannot open the gap between classes the data show.
3. **The one epsilon is a compromise the pooled target sets.** The epsilon each class would take
   alone (estimate, linear between the trials above): class 0 about 0.56 (s_c 1.42), class 1 about
   0.31 (s_c 0.81), class 2 about 0 (the baseline is within 0.5 s.e.). The pooled root 0.39 sits
   between, too little for class 0 and too much for classes 1 and 2.
4. **Class 4 is capped by its ICIO share.** Once class 4's nu reaches 0 (epsilon above about 0.2),
   s_4 epsilon stays at 0.1667 in every trial (0.555 x 0.3, 0.428 x 0.39, 0.232 x 0.72, 0.084 x 2.0):
   more distance cost would push its cross-border share below the ICIO target, and nu cannot go
   negative (ADR 0092, the a >= 0 product rule of ADR 0272 D2). Its coefficient is therefore fixed
   at -0.707 for any epsilon. Reaching -1.43 needs about epsilon 1.1 on class 4 alone (estimate),
   6.5 times what the share allows. The data want fuel trade between near pairs cheaper than a
   frictionless nearest crossing allows: pipelines and overland flows (Russia to Europe, Canada to
   the United States) are short and dense in BACI, and the model ships fuels at the bulk sea rate
   and costs domestic legs no dark distance. No calibration parameter can close this.
5. **Class 3 passes by its standard error, not by the fit.** s_3 is 0 (theta_2 is fitted so good 2
   meets its share at nu 0, RFC 0355 D3), so its coefficient is the freight baseline, -0.502 in
   every trial with epsilon on. It is within because its s.e. is 0.12; the gap of 0.18 is the same
   kind as class 4's.
6. **The d_0 gauge does not touch the check.** The #684 refit, d_0 at the smallest linked distance,
   gives the same class coefficients at the same epsilon to 1e-4 in classes 0, 1, 2 and 4 (0.41475:
   -0.7419, -0.7480, -1.0827, -0.7068; d5e2 at 0.41464: -0.7418, -0.7479, -1.0827, -0.7068), as the
   d_0 study (`reports/d0-nu-identification-2026-11-20.md`) predicted. Class 3 moves by 0.005
   (-0.4977 against -0.5023). #684 will not change these verdicts.
7. **The fit improves the held-out classes overall.** Sum of squared z over the five classes: 648 at
   epsilon 0, 214 at the fit; over the gated classes 0 to 2: 532 and 129. Epsilon 0 has two classes
   within (2, 3), the fit one (3). ADR 0272 D4's ablation ("failing, epsilon stays 0 by default")
   names no scoring rule; read by count, epsilon would go off and the pooled band (an RFC 0350
   hard gate, -0.470 at epsilon 0) would fail.
8. **The s.e. is not the one ADR 0272 D4 names.** D4 says pair-clustered s.e.; `Gravity::coefficient`
   uses `ppml::fit_robust`, Eicker-Huber-White (HC0) on ordered pairs. With both directions of a
   pair in the sample, clustering on the unordered pair can raise the s.e. by up to sqrt(2) when the
   two directions' residuals move together (estimate; not computed, the BACI flows are on the owner
   pack). At that bound class 1 would be within (z -1.7) and classes 0, 2 and 4 would still miss
   (4.3, -6.6, 6.4). This is a conformance gap in the calibrate tool, found after the results;
   it is the accepted ADR's criterion, not a new one.

## Per class

| Class | Root cause | Fixable inside calibration | Switch-on test if fixed |
|---|---|---|---|
| 0 | one epsilon, set by the pooled target, is too small for the low-theta goods; data want s_c about 1.42 | yes, with s_c fitted per class and allowed above 1 (amends ADR 0272 D3 and P179) | made targets with known per-class s_c on the fixture world: the fit recovers each s_c and every class coefficient, and with s_c held at 1 class 0 misses |
| 1 | same compromise, the other side; data want s_c about 0.81; possibly within under the D4 s.e. | yes, as class 0; first check with the clustered s.e. | as class 0 |
| 2 | freight baseline already carries the data's distance effect; any dark cost overshoots | yes, s_2 at 0; but whether freight or the dark cost is mis-scaled is not identified without mode shares (P9, ADR 0022, ADR 0269) | as class 0, with s_2 recovered at 0 |
| 3 | s_3 = 0 by the share; coefficient is the freight baseline | not needed (within, exempt) | none; pinned as is |
| 4 | ICIO share caps s_4 epsilon at 0.1667; near-pair fuel trade cheaper in the data than any a >= 0 crossing | no: needs distance cost on domestic legs (d_0 study option 3) or a pipeline and overland mode for fuels; both are kernel changes under the freeze | the structural change's own test; until then pinned as an exempt known miss (P179) |

## Effect on the freeze

None of these is an RFC 0350 band, and none blocks the bands the freeze waits on: the pooled H2
passes, and the misses that block (Brexit and US-China welfare, border x10) run through RFC 0365
and RFC 0368, the #684 refit and the #667/#668 rescore. Whether per-class s_c moves Brexit welfare
is not known; it would be read at the rescore after the refit that applies it, not argued here.

## Outcome, per-class fit (#703)

The per-class fit of ADR 0415 ran on the full pack at commit 5dcc661
(`crates/ceteris-calibrate/fits/epsilon-5dcc661.json`, epsilon 0.38952, theta_2 8.9658), the fit
the flagship rescore of run-20261202T185252Z used (3 December, #802). The held-out record, model
against the data's pair-clustered class coefficient:

| Class | s_c | Model | Data (s.e.) | z | Verdict |
|---|---|---|---|---|---|
| 0 | 1.4454 | -0.8639 | -0.8639 (0.0271) | 0.0 | within |
| 1 | 0.8053 | -0.6615 | -0.6615 (0.0334) | 0.0 | within |
| 2 | 0 | -0.8138 | -0.8000 (0.0321) | -0.4 | within |
| 3 | 0 | -0.4952 | -0.6846 (0.1182) | +1.6 | within |
| 4 | 0.4161 | -0.7048 | -1.4294 (0.0815) | +8.9 | outside |

Classes 0 and 1 moved as the table above predicted (data wanted about 1.42 and 0.81). Class 2 is
within at s_2 0, the freight baseline alone. Class 4 is where the table put it: its ICIO share
holds s_4 at the share root, and the gap is not fixable inside calibration. With s_c below 1 it
is exempt under P179.

## Pinned

`d5e2_held_out_class_gaps_are_the_recorded_ones` (`crates/ceteris-calibrate/tests/epsilon.rs`)
asserts the d5e2 fit's held-out record: classes 0, 1, 2 and 4 outside 2 s.e., class 3 within,
classes 3 and 4 below s_c 1 (exempt), classes 0 to 2 at s_c 1.
`per_class_fit_held_out_record_is_the_recorded_one` asserts the 5dcc661 record above: classes 0
to 3 within, class 4 outside at its share root below 1. A refit that changes any verdict fails one
of them and must update this study. Entry in `docs/calibration-tolerances.md`. Owner: Antonio.
Decisions: RFC 0369 D1 A, carried out by ADR 0415.
