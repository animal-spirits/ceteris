# RFC 0371. One price clip for every good, for the border x10 restart

Status: proposed
Date: 2026-11-30
Design sections: 8.2; 17.1 (P03c, P151); trade SPEC price rule; amends ADR 0106
Release: 1.0 (P4 calibration, #216, #668; parameter change, lands after the kernel freeze)
Research: [Border x10: why output does not restart](../docs/research/x10-restart-2026-11-30.md); [Border x10 ledger panic, trace](../docs/research/x10-ledger-panic-2026-11-30.md)

## Summary

Under the border x10 shock with the default price rule, output collapses and a balance passes
i64 near step 56 to 60. The trace on the CI pack finds why output never restarts: ADR 0106 clips
storable commodities (goods 0, 1, 2, 5) at 0.3 log points per month (P151) and every other good
at 0.1 (P03c). A local good bought with storable imported inputs whose origins sit at Q = 0
cannot raise its price as fast as its unit input cost (good 5's index rises exp(0.3) per tick,
the local good's price exp(0.1)), so its value-added price falls without end; with no stock of
that local good, its traded users are cut to zero by the Leontief local chain; those are the
origins at Q = 0 whose prices keep rising. With one clip for every good (0.1 or 0.3) the same run
recovers to 0.97 to 0.99 of base output and runs 200 ticks without overflow. The production
side (Leontief chain, ADR 0020 and ADR 0093) amplifies but is not the cause, and the default
rule's unbounded gap at Q = 0 keeps origins at the clip but does not prevent recovery. Ledger
panics stay as they are (owner, 2026-10-31).

## Decisions

### D1. How is the border x10 restart trap removed?

Options:

- A. One clip for every good at 0.3 (P03c for prices set to P151's value; the wage clip stays
  0.1): the asymmetry goes; best recovery on the CI pack (0.994 of base at tick 190, 36 clipped
  ticks at most); ADR 0106's oil-crash case stays covered; non-storables may move 35% in a month
  where the gap is that large.
- B. One clip for every good at 0.1 (P151 set to 0.1): the asymmetry goes; recovery 0.984 of
  base, 80 clipped ticks at most and slower; reverses ADR 0106's commodity reason (oil fell
  about 30% in one month in 2008).
- C. A cost-push bound: a cell's clip is at least the step of its unit input cost: keeps both
  values, removes the race at its source; a kernel change to the price rule (freeze), needs a
  spike.
- D. Bounded gap of ADR 0340 on the default rule: does not reach the cause (with Q = 0 the
  bounded gap is still 2 kappa1, above the clip for most cells); keeps the asymmetry.

Recommendation: A, because it removes the cause with a parameter change, keeps ADR 0106's
commodity reason, and recovered best; C is the more general rule but needs a kernel change and
a spike, and can follow if A leaves misses.

Decision: pending, Antonio.
Row: none yet.

### D2. What gates the change before it lands?

Options:

- A. Repeat the counterfactual on the full 2000 pack at the #684 fit, rescore the RFC 0350 bands
  and the goldens under the chosen clip, and add a switch-on behaviour test (border x10 on the CI
  pack runs 120 ticks without overflow and ends within 5% of base output); land after the kernel
  freeze lifts.
- B. Land on the CI-pack evidence alone.

Recommendation: A, because the CI pack is a reduced world and a clip change moves every run
whose clip binds; the calibration rule needs a switch-on test.

Decision: pending, Antonio.
Row: none yet.

## Spec changes

None until D1 is decided. With A: section 17.1 P03c split into the price clip (0.3) and the wage
clip (0.1), P151 folded into it; trade SPEC price rule, one c_max_g for every good.

## Tests

- Switch-on: border x10 on the CI pack, default rule, 120 ticks, no ledger panic, world output at
  base prices within 5% of base at the end (fails at main: output 0 and panic in step 60).
- Goldens: moved only where a non-storable cell's gap passes 0.1; each move recorded.

## Consequences

- Removes the cause of the #216 overflow without touching ledger panics.
- Residual under equal clips: 40 to 470 producers per tick at L = 0 with VA > 0 (eta-1 employment
  flips) and a few cells still clipping up slowly; tracked in the study's Open section.
