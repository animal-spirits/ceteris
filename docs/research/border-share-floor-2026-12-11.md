# A border share target on the share's floor: why the epsilon fit went unbalanced

Date: 2026-12-11. Issue #973. Feeds RFC 0459 (ADRs 0635, 0636). Harness: the `tests/epsilon.rs` fixture (four
countries, seven traded goods), release build on the thread host, scratch probes not kept.

## Question

#973 asks why `fit_epsilon_at` at epsilon 0.8 ends in an unbalanced Sinkhorn on the fixture case
of #972 with group 4 instead at nu 9.9 (targets made at epsilon 0.4, class scales
[0, 1, 1, 1, 1], group nu [0, 0.6, 0.35, 0.2, 9.9]): `Unbalanced("epsilon 0.8: border fit at
scales [2.566e-6, 1, 1, 1, 1], theta_2 9.27, pass 1: ... flat: no balanced scaling")`. The issue
asks whether the class-scale step should stop a class at a floor before the Sinkhorn goes flat,
or whether the verdict is right.

## Findings

1. **The scaling fails inside the border fit, not at the class scale.** Pass 1's border fit runs
   13 rounds of Brent with group 4 held at nu 10 and fails in round 14's evaluation, at a nu that
   differs from round 13's by about 1e-9 in group 3 only. The scaling at nu 10 for group 4 is
   marginal: it balances in one round and not in the next.
2. **Group 4's target sits on its share's floor.** Group 4 is one good whose cross-border share
   falls from 0.0656 at nu 0 to 0.0272366014 at nu 2 and is flat at 0.027236600987376 (to the
   scaling's noise, about 1e-14) for every nu from about 4 to 12, at epsilon 0.4 and 0.8 and at
   scales [1; 5], [2.566e-6, 1, 1, 1, 1] and [0, 0.5, 0.5, 0.5, 0.5]. The floor is forced
   imports: the good's international flows are one exporter's sales to two countries that need
   it, and the border friction, equal across foreign origins, cannot move them. The target
   (0.02723660098737846, made at nu 9.9) is below the share at nu 10 by 4e-15 in pass 0, so the
   group is held at the top of its bracket as too little cost (RFC 0422), and the trial would
   have returned that error once its scales settled. In other rounds the target is 1e-15 above
   the floor and Brent finds a root anywhere from nu 5 to 9.9, wherever the noise crosses it.
3. **On the floor nu is not identified by the share.** Any nu above about 4 meets the target
   to 1e-13 of it. MET_REL (1e-6, #917) is the tolerance the fit already grants a root search at
   the end of its bracket; the smallest nu whose share is within it, where the share equals the
   target plus MET_REL of it, is about 1.33 on the fixture, where the share still falls by about
   4e-8 per unit nu and the scaling is well conditioned.
4. **With the border fit meeting group 4 there, the trial passes.** The prototype (the border
   fit's root at share = target + MET_REL target for a group whose share at the bracket's top is
   within MET_REL of its target) holds group 4 at nu 1.3318 in every data-state round of every
   pass; class 0 takes s_c 2.66e-6 and the trial settles. The class fit then stops in class 4's
   nu search: Newton on group 4's share stalls at nu 3.03 with residual 4.7e-12 (1.7e-10 of the
   target), the floor again. Settling a stalled search whose shares are within MET_REL of their
   targets, the same tolerance, lets the class fit reach class 4's coefficient.
5. **Class 4 is not identified on the floor either.** Class 4 is group 4's single good. Its
   international flows are exporter 1's 1.95e6 and 6.55e5 to two importers; every other
   international pair carries 1e-11 to 1e-30 at nu 9.9 (the data) against flows of 2e7 at home.
   The PPML coefficient with exporter and importer effects is set by those dust pairs: at s_c 0.5
   it is -1.08 at nu 1.33, -2.02 at nu 3, -2.37 at nu 4, -2.654 at nu 6 and -2.6592139 at nu 9.9
   (the data's), while at nu 9.9 it moves by 2.5e-6 from s_c 0.5 to 4. The dust pairs are far
   below the scaling's resolution (its tolerance leaves about 1e-6 absolute on flows of 2e7), so
   the coefficient's value there is noise. Neither nu_4 nor s_4 is identified in this case; the
   issue's expected answer (s_c = truth x 0.4 / 0.8) cannot be recovered by any fit.
6. **The verdict.** With both changes the fit ends in the class fit's typed error, "class 4's
   distance coefficient is still above the data's -2.659 at s_c 4 with its nu at the shares",
   at the state it fitted, instead of an unbalanced scaling from a marginal corner of the nu
   bracket. A guard that names a class whose coefficient rests on flows below the scaling's
   resolution as not identified would be a better message; it is a separate change,
   #1211.

## Answer to the issue

The class scale is not the cause: class 0's step only moved the spending enough to tip a
scaling that was already marginal. The cause is a target on its share's floor held at the top of
the nu bracket. The fit should meet such a target at the smallest nu that meets it within the
fit's tolerance, not at the bracket's top, and its other nu search should accept the same
tolerance where no step can improve on it. The fixture case itself has no identified answer.

## Effect elsewhere

A group whose share at the bracket's top is more than MET_REL from its target is fitted as
before, and the nu search changes only where it used to fail, so a fit moves only if one of its
groups sits within MET_REL of its share's floor. The workspace tests and goldens stand (recorded
in the PR). The warm-start path of `fit_border_nu_seeded` (examples only)
brackets as before.
