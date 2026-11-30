# Border x10 ledger panic on the 2000 pack: trace (#216, #668)

Status: measured 2026-11-30 on the pack recalibrated at the #684 fit (eps 0.390128, theta_2
8.9626, MAX_PASSES 3000; tables from `~/ceteris-logs/rescore2/`), main 21219f1 with
`GOOD2_THETA_FITTED` set to the fit, default price rule (anchor off), frictionless, every
crossing's tau x 10. Harness: ignored test `x10_diag.rs`, project files `x10-panic/`. No code
change; no band or test moved.

## What the logs show

- Default rule: `ledger overflow` at `crates/ceteris-core/src/ledger.rs:177` (`moved`: a balance
  past i64). Same panic in every pack run since 2026-11-12 (`rerun/bench_P_off.log`,
  `bands-667.log`, `rescore/d5e2-bands-off.log`, `rescore2/bands-off.log`), so #684 did not
  cause it.
- E3 rule: no panic; price bounds violated at tick 1081 to 1138 (wage 0), the E3 collapse
  (#561, #694).

## Trace, default rule

1. Tick 0: output of whole traded sectors goes to exactly 0. At tick 0 no active cell has
   Q = 0; after the first step about every import-dependent small economy (ALB, ARM, AZE, BDI,
   BIH, BMU, ALD, AND, ATG, GEO, ISL, MDA, ABW, LAO, NAM, BRN) has traded goods 5, 1, 0 or 2
   at Q = 0 with D at or above its base (ALB p57 good 5: q0 4.53e5, Q 0, D 7.32e5).
2. First cause is the value-added price. ALB p57 good 5 at tick 0: own price 4.49, unit input
   cost 5.05, VA price -3.45, so E1 hires no one (`value_added_price`). The x10 wedge lifts
   the input price index of imported goods about 10x (good 5 index 11.5, good 3 10.6, against
   local goods at 0.38). The input cap of ADR 0266 does not bind (input output 1.2e6).
3. The default rule then runs away. With Q = 0 the gap `gain (D - Q) / max(Q, floor)` is
   D over the floor, far above c_max, so every such cell steps by the clip, exp(0.3) = 1.35
   per tick: max price ratio 1.35, 1.82, 2.46, ... 27 at tick 10, 460 at tick 20, 2.3e4 at
   tick 34, 2.1e7 at tick 55. The clip counter of the top cells equals
   the tick count. D falls (NAM p2726 good 5: 0.17 at tick 32, against 1e5 to 1e6 at base) but
   never below the floor's share, so the gap never leaves the clip.
4. Output does not restart when VA turns positive. ALB p57 good 5 has VA > 0 from tick 2 and
   VA 5e2 to 1e3 by tick 20, input output 6e5, yet employment flips between 0 and 1e-4 to 4e2
   (its Q was not logged after tick 0). NAM p2726 good 5 hires 3.5e4 at VA 1e3 and
   is at Q = 0 from tick 20 to 55 (top of the price list). The same-tick local-input chain (local good 9, coefficient 0.66 to 0.83)
   is the candidate limit; not traced.
5. Prices that grow 1.35^t push a balance past i64 at tick 56 (panic in step 56): the overflow is
   the symptom, not the cause.

## Reading

The panic has two parts. (a) A real economic shock: Leontief producers whose imported inputs
cost 10x shut at once (no input substitution), which the model is meant to allow. (b) A price
rule with no exit: an origin with Q = 0 and D > 0 raises its price at the clip forever, because
the gap is scaled by the floor, not bounded by D/(D + Q) as the anchored rule is (ADR 0340),
and the producer does not resume (item 4). Neither the fit nor theta_2 enters either part.

A panic-to-typed-stop change in `moved` would not change dynamics, but the owner decided on
2026-10-31 to leave ledger-overflow panics as they are until P5's money anchor; and it would
not score the band. No robustness fix is proposed.

## Open

- Item 4: why output stays 0 at VA > 0 with input cover. Trace E1 employment against the
  frictionless wage and the local good 9 chain at ALB p57 and NAM p2726. This decides between
  a production fix and a price-rule fix (bounded gap of ADR 0340 for the default rule), and is
  the step before any RFC.
- The E3 rule's tick-1100 collapse is the same scenario under the other rule (#694).
