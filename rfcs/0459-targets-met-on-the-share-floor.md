# RFC 0459. A border share target on the share's floor is met below the bracket's top

Status: accepted
Date: 2026-12-11
Design sections: 17.1 (P05, P180); ADRs 0092, 0387, 0552
Release: 1.0, P4 (#973, from the solver stress sweep over epsilon)
Research: [border-share-floor-2026-12-11.md](../docs/research/border-share-floor-2026-12-11.md)

## Summary

A friction group's cross-border share falls with its nu to a floor, the imports no border
friction can move (a good some countries do not make). On the `tests/epsilon.rs` fixture with
group 4 at nu 9.9 the target sits on that floor, flat to 1e-14 for nu above about 4. The border
fit then holds the group at the bracket's top, nu 10 (ADR 0552), or finds a root anywhere on the
floor where the noise crosses the target, and the scaling at nu 10 is marginal: pass 1 of the
trial at epsilon 0.8 failed there as unbalanced (#973). The class fit's nu search stalls on the
same floor with residual 1.7e-10 of the target and fails. Both searches already have a tolerance
for a target met at the end of a bracket, MET_REL (1e-6, #917), which they do not apply to the
floor. On the fixture the class's distance coefficient on the floor is set by flows far below
the scaling's resolution, so that case has no identified answer; the study records it.

## Decisions

### D1. Where does the border fit meet a target within MET_REL of its share's floor?

Options:

- A. At the root of share = target + MET_REL target: a group whose share at the bracket's top is
  within MET_REL of its target, either side, while its share at nu 0 is above that, is solved by
  Brent for that shifted target. That is the smallest nu meeting the target within the fit's
  tolerance, where the share still falls and the scaling is well conditioned (nu 1.33 on the
  fixture). Other groups are fitted as before.
- B. At the bracket's top, as now when the target is below the floor, and at a root on the floor
  when it is above: nu is then set by the scaling's noise, and the scaling at the top is
  marginal, the failure of #973.
- C. Lower the top of the bracket when a Brent evaluation's scaling fails, as the upper-end probe
  halves it: a held group then still sits at an arbitrary point of the floor, and the fit moves
  with whichever evaluation failed.

Recommendation: A, because a target the floor meets within the fit's own tolerance carries no
information on nu beyond that point, and the smallest nu that meets it is the one the data
supports without depending on noise; it keeps every other group's fit unchanged.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-11.
Row: ADR 0635

### D2. Where does the class fit's nu search stop on a share's floor?

Options:

- A. Where it stands, when no step can be taken (a singular share Jacobian, or no halving that
  reduces the residuals) and every share is within MET_REL of its target; such a search failed
  before, so no fit that succeeded moves.
- B. As now, an error: "the shares stalled" though they are met to 1e-10 of their targets.

Recommendation: A, because it applies the tolerance the fit already grants every other root
search (#917) and turns a misleading error into the verdict on the class's coefficient.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-11.
Row: ADR 0636

## As built

`ceteris_calibrate::border::fit_at_spending` shifts the residual of a group whose share at the
bracket's top is within `epsilon::MET_REL` of its target by MET_REL of the target (D1).
`epsilon::nu_newton` takes the groups' target shares and settles a stalled or singular step
whose shares are within MET_REL (D2). Test `a_target_on_its_share_floor_is_met_below_the_bracket_top`
fits group 4 of the #973 case at nu below 5 with its share within MET_REL above its target, where
main held it at nu 10. Test `a_class_unidentified_on_its_share_floor_gets_the_class_fits_verdict`
runs the whole #973 case at epsilon 0.8: main ends in the unbalanced scaling, the change in the
class fit's typed error on class 4's coefficient. Unit test
`a_share_met_on_its_floor_settles_where_it_stands` covers D2.

Negative result: the #973 case cannot recover its truth. On the share's floor class 4's only
international flows are one exporter's, and its coefficient is set by pairs of 1e-11 to 1e-30
against flows of 2e7, below the scaling's resolution; at nu 9.9 it moves by 2.5e-6 from s_c 0.5
to 4. A guard naming a class whose coefficient rests on such flows as not identified is a
follow-up, #1211.

## Spec changes

- Spec 17, P05: a target within MET_REL of the share's floor is met at share = target + MET_REL
  target (D1, ADR 0635).
- Spec 17, P180: the class fit's nu search settles on a floor met within MET_REL (D2, ADR 0636).
