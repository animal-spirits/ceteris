# RFC 0420. The E3 x10 ensemble's C1 band under one price clip

Status: accepted
Date: 2026-12-03
Design sections: none (a test band, `docs/calibration-tolerances.md`)
Release: 1.0 (P5a x10 gate record; lands with RFC 0371)
Research: [Border x10 is a knife-edge on the fixture](../docs/research/x10-knife-edge-2026-11-30.md)

## Summary

RFC 0378 D3 pins the E3-alone border x10 ensemble with a record test, `e3_x10_ensemble_record`,
whose counts of members meeting C1 (the RFC 0342 go number) and C2 (the ADR 0228 gate numbers)
must lie in bands fixed before its first run (C1 3 to 24 of 32, C2 0 to 12); a band moves only
by RFC. RFC 0371 (ADR 0543) raises the price clip of every non-storable good from 0.1 to 0.3.
Under it the record test's C1 count is 0 of 32 (RFC 0378's first run: 10 of 32), outside its
band; C2 stays 0 of 32, inside its band. Every member now runs 1,500 ticks without a halt and
ends in the frozen dead world class (index 15.1 to 16.5, output 0); on main 10 members survive
(index 1.069 to 1.086, output 0.989), 15 freeze and 7 run away, and 4 stop on the price-bounds
invariant. With B's clip of 0.1 for every good the count is 10 of 32, as on main, so the move is
the faster non-storable price step on the E3 anchored rule, not the removal of the asymmetry.
Why the faster step turns every survivor into a frozen member is not traced; the E3 x10 record
already names the island's idle markets (ADR 0341, #694) as the reason the package misses the
gate, and its revisit stays with that fix. E3 is off by default and its x10 verdict (RFC 0378
D2) was "not met" before this change and stays so.

## Decisions

### D1. What does the record test pin after RFC 0371?

Options:

- A. Re-fix the C1 band by RFC 0378 D3's own rule from the count measured under one price clip:
  the 99% central interval of the beta-binomial prediction for 32 members from 0 of 32 with a
  Jeffreys prior, 0 to 5 (the rule gives 3 to 24 from the study's 7 of 18, as RFC 0378 fixed).
  C2's band (0 to 12) holds and stays. A recovery, from ADR 0341's restart (#694) or otherwise,
  shows as a C1 count above 5 and is recorded by the same route.
- B. Keep 3 to 24 and ignore the test with the miss as the reason: the ensemble stops guarding
  the x10 path in CI.
- C. Hold RFC 0371 until the E3 survivors are restored: blocks the border x10 restart on the
  default rule, which is the case the calibrated pack runs (#942), for a rule that is off by
  default and already misses its gate.

Recommendation: A, because the record test's purpose is to see and record a change in the x10
path, which it did; a band from the same rule keeps it doing so, where B loses the guard and C
holds the default rule's fix for an off-by-default package.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-03.
Row: ADR 0545.

## Spec changes

None. `docs/calibration-tolerances.md` (P5a x10 gate) records the counts and the band;
`crates/ceteris-econ/tests/p5_price_anchor.rs` `e3_x10_ensemble_record` asserts C1 in 0 to 5.

## Result

Measured 2026-12-03, main 68be6b4 with RFC 0371 A (price clip 0.3 for every good, wage clip
0.1), test profile release:

| Criterion | Members meeting it | Old band | New band |
|---|---|---|---|
| C1, RFC 0342 go number | 0 of 32 | 3 to 24 | 0 to 5 |
| C2, gate numbers, E3 alone | 0 of 32 | 0 to 12 | 0 to 12 |

Control on the same base, price clip 0.1 for every good (RFC 0371 option B): C1 10 of 32, C2 0
of 32, the main classes.
