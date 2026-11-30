# E3 price rule: stability diagnosis and rule-change design, 30 November 2026

Status: design for #561, chosen in `reports/structure-contingency-2026-11-30.md` section 4.1. Step 1
is diagnosis and test code only, inside the kernel freeze. Step 2 changes the money-anchored rule
(ADR 0338, trade SPEC "Money-anchored rule") and needs an RFC; it lands after the freeze. No gain is
tuned to make a test pass: a gain changes only if the linearization derives it, as P178 was.

## What is known

- The calibrated state is a fixed point of the E3 rule: every gap term is zero there.
- On the CI pack it is linearly unstable: round-off grows about 4.0x per tick (1.0e-10 at tick 5,
  5.4e-4 at tick 16) until |l| saturates at 2 by tick 24. The default rule holds 1e-11 for 80
  ticks from the same state.
- The trade SPEC's stability argument for kappa_b (P178) is a single-good linearization with
  radius at most 0.95 and states it ignores coupling with kappa_m, the origin terms and the
  input chain. The measured radius near 4 says one of those couplings carries the mode.
- After saturation about 600 active cells end with almost no volume. Their l is 0 and their
  weight in lbar_g is 0, so they keep moving by the good-level and nominal terms with no
  feedback. Separate from the instability, but the stationarity test counts them.

## Step 1. Measure the unstable mode (cloud, CI pack, about half a day)

One ignored test, `e3_linear_mode_on_the_ci_pack` in `crates/ceteris-calibrate/tests/`, reading
`CETERIS_PACK` (the CI pack calibrated as `scripts/pack-ci.sh` does):

1. Power iteration on the tick map. Start at the steady state, perturb ln p by a seeded vector
   of norm 1e-9, step one tick, measure the growth of the deviation from the steady state,
   rescale it back to 1e-9, and repeat for 40 ticks. Report the growth factor per tick (the
   leading |eigenvalue|) and whether the sign alternates (real negative: overshoot, gain too
   high; real positive: a self-reinforcing loop).
2. The mode's composition: share of the deviation by good, traded against local, and by country.
3. The gap decomposition at the mode: per cell, the four terms of the E3 gap (origin relative,
   good level, nominal, stock), so the term that carries the mode is read off, not guessed.
4. Ablations fixed now, one run each, diagnosis only (none is a candidate setting): kappa_m = 0;
   kappa_b = 0; kappa_r traded = 0; kappa_r local = 0; stock term off. A term whose removal
   brings the radius below 1 is the carrier.

Go/no-go: Step 1 is done when one term or one pair is identified as the carrier, with the radius
under each ablation in the study. If no single ablation drops the radius below 1, the mode is a
joint one and the study says which pairs do; Step 2 then waits for an RFC that changes the rule
form, not a gain.

## Step 2. Rule change, by carrier (written before Step 1 runs)

| Carrier found | Reading | Candidate change |
|---|---|---|
| nominal term kappa_m | income I responds to the same tick's prices, so the anchor feeds its own deviation | evaluate the nominal term on last tick's I and M, or derive kappa_m from the measured loop gain |
| good-level kappa_b | Leontief inputs make a good's cost follow its own price; the SPEC's E_b counts households only | derive kappa_b from E_b including the input chain, or move the good level to cost plus margin |
| origin term kappa_r | local cells with kappa_r local priced against an lbar_g that is itself moving | derive a_o from the measured within-good elasticity per class |
| stock term | inventory target moves with D, which moves with p | target on lagged demand, as the default rule's stock target |

Separately in the same RFC, whatever the carrier: a cell with zero volume (D + Q = 0) keeps its
price, since no term of the rule has information about it. This is a rule detail, not tuning.

Each candidate is accepted only if all hold, in this order:

1. `e3_linear_mode_on_the_ci_pack` reports a radius below 1 (the switch-on test of the change:
   it fails today at about 4.0).
2. `e3_base_is_stationary_on_the_ci_pack`: 600 ticks, max |dln p| over the last 50 at most
   `STATIONARY_TOL` 1e-6.
3. The fixture results of the trade SPEC still hold: a 5% money shock returns the index to within
   1% by tick 9; `price_rule_off_equals_status_quo` unchanged.
4. Full pack (Mac): E3 base stationary, then the RFC 0350 bands rescored once on E3, as RFC 0368
   planned; the border x10 gate as fixed in RFC 0368.

## Cost and order

- Step 1: half a day of cloud time and a study in `docs/research/`; inside the freeze.
- Step 2: an RFC (next number from `rfcs/`, ids from `ceteris-rows -- next`), one kernel PR after
  the freeze, the switch-on tests above, goldens re-blessed as a reviewed event.
- Full-pack rescore on the Mac: about the length of the #703 rescore.
- If Step 1 shows the mode is joint and no rule form keeps E3's money anchor stable, the fallback
  is option C of the memo (supersede ADR 0414, default rule plus RFC 0371), decided by card.
