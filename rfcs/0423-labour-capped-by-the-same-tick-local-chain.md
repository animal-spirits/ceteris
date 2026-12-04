# RFC 0423. Labour capped by the same-tick local chain

Status: accepted
Date: 2026-12-04
Design sections: 7.3, 8.5 (econ SPEC Labour: input cap, frictionless mode); ADR 0266; RFC 0378
Release: 1.0, P5a (#942, border x10 on the calibrated 2000 pack)
Research: [Border x10 is a knife-edge on the fixture](../docs/research/x10-knife-edge-2026-11-30.md);
the full-pack diagnosis is on #942 and in PR #971

## Summary

Border x10 on the calibrated 2000 pack stops at tick 68 with a wage bill past the ledger (#942,
#971): an enterprise with no output keeps hiring on its notional target (25 times its base
labour), its province's wage follows its value-added price, which climbs at the price clip because
its cell has demand and no supply, and it pays the bill from an unlimited overdraft. ADR 0266 caps
labour at what the traded inputs allow and sets no cap from local inputs, because both lagged local
caps it built failed (one flips every other tick, one locks a province at zero, RFC 0266). The
residual is written in the econ SPEC: "an enterprise short of a local input still hires on its
notional target". This RFC closes it with a same-tick cap, the one form RFC 0266 did not build: at
E1 the province's local chain is run on the output the targets give, and an enterprise whose chain
output is cut hires only the labour that output needs.

On the fixture's x10 ensemble (RFC 0378, K 32, E3 package, 1,500 ticks) main meets C1 in 0 members
and the ADR 0228 gate numbers in 0; with the cap both are met in 32 of 32, no member halts, the
world price index ends at 1.0456 to 1.0495 and output at 0.9889 to 0.9891 of base.

## Decisions

### D1. How is labour capped by local inputs?

Options:

- A. Same-tick chain cap. At E1, each enterprise's output cap is min(VA(L*) / a_VA, Y_in), its
  notional target's output and its traded-input output; `local::fills` runs the province's chain
  on those caps. An enterprise whose chain output y falls below its cap (beyond `SCARCEST`) hires
  min(L*, VA^-1(a_VA y)); others are unchanged. The wage rule reads these targets: the frictionless
  wage clears on them at each wage it tries, the default rule's excess and slope use them. Where
  the chain cuts nothing the targets, the wage and every bit are as on main. No new parameter.
- B. Price ceiling on a cell with zero supply: removes the clip-rate climb of the cell, not the
  wage bill of a firm that produces nothing; a new parameter and a departure from the Q = 0 rule.
- C. Overdraft limit on enterprises: bounds the debt, not the hiring; a firm at its limit still
  holds the labour and the province's clearing wage still reads its target. It is a finance rule
  (A9 banks, P5) and a new parameter.
- D. A lagged local cap (from last tick's fill, or stock plus last output): built twice in RFC
  0266 and failed both ways (alternation; province lock at zero).
- E. Notional local orders: spikes 2 and 3 here capped on the chain run at the notional orders of
  downstream firms instead of the targets' output. On the fixture ensemble 3 and 6 of 32 members
  collapsed (index 28 to 1.3e5, zero output). Negative result.

Recommendation: A. It is the fixed-coefficient bound ADR 0266 already applies, extended to the
inputs ADR 0266 left out, evaluated where they are produced (the same tick), so it uses no lag and
no new parameter; it is bit-identical wherever no local input binds; and it is the only option
measured to keep the ensemble bounded.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-04.
Row: ADR 0553

### D2. What wage does a frictionless province take when the chain leaves no enterprise able to hire?

Options:

- A. Keep the last wage, in the chain branch only: the chain caps every target at 0 whatever the
  wage, because the cap binds on an input, not on labour cost, so no wage clears and lowering it
  hires no one. Traded-input rationing keeps its rule (the wage halves when no enterprise would
  hire, ADR 0266), which `frictionless_unemployment_is_the_natural_rate` pins.
- B. Halve, as the traded branch does: measured, spike 1 halved province 24 (fixture, local
  producers at p_VA below 0 under x10) every tick until its wage reached 0 and the price bounds
  invariant halted all 32 members at ticks 1,087 to 1,092.
- C. Keep the last wage in both branches: one rule, but it changes a pinned oracle with no measured
  failure of the traded branch.

Recommendation: A, because only the chain branch has a wage-independent cut, measured to drive the
halving to 0; C has no evidence behind it.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-04.
Row: ADR 0554

### D3. The E3 x10 ensemble record bands

RFC 0378's band rule (99% central beta-binomial interval, Jeffreys prior) on 32 of 32 gives 27 to
32 for both C1 (was 0 to 5, RFC 0420) and C2 (was 0 to 12). The two claim tests stay on demand,
since the record test now holds the counts.

Decision: re-fix both bands at 27 to 32 by RFC 0378's rule, taken under Antonio's standing rule
(ADR 0528), 2026-12-04.
Row: ADR 0555

## As built

`systems::local_caps` and the `chained` targets in `systems::labour`. The frictionless branch keeps
w1 bit for bit where `local_caps` at w1's targets is `None`; else it solves for w2 on the chained
targets and applies ADR 0266's rationed rule (interior or w_top) to the chain caps, with D2 where
no enterprise can hire. Tests: `e3_x10_ensemble_record` (bands of D3), the econ goldens unchanged,
`frictionless_unemployment_is_the_natural_rate` unchanged. `write_off_runs_are_thread_independent`
seeded its write-offs from the x10 path, whose firms no longer overdraw; it now starts every third
enterprise at twice its loss cap in debt, so the write-off still fires, and its assertion is
unchanged.

Measured on the CI pack (calibrated, border x10, price anchor off, 1,200 ticks budgeted): main
has up to 74 enterprises employing with no output (tick 35, in 25 ticks of 469); with the cap at
most 14 (tick 105, in 74 ticks of 473), the residue of cuts that happen after E1 within the tick. Both runs stop near tick 470 (main 469, cap 473) with a payment past the
ledger, from a different mechanism: broad inflation (world index 2,116 on main at tick 460,
geometric mean of prices 84 by tick 300 with the cap; top 100 cells 61% of the arithmetic index),
with expected inflation rising from 0.009 to 0.016 a tick. That is not the zero-output mechanism of
#942; it is #975. Under the E3 package on the CI pack both main and the cap end with no
output by tick 160; main keeps up to 728 enterprises employing with no output, the cap none. That
is a separate E3 defect on the CI pack (x1.1 under E3 runs the index to 7.7e5 by tick 200), #976.

Not measured here: the full 2000 pack. The Mac reruns `x10_overflow_diagnosis` (#971) and the
flagship rescore (F1, F2, F3, G1, G3) at the PR head; this RFC records the result on #942.

## Spec changes

- Econ SPEC, Labour, input cap: local inputs cap through the same-tick chain (D1, ADR 0553); the
  "Local inputs set no cap" residual is replaced.
- Econ SPEC, frictionless mode: the wage clears on the chained targets; where the chain leaves no
  enterprise able to hire, the last wage is kept (D2, ADR 0554).
- `docs/calibration-tolerances.md`: the E3 x10 record bands (D3, ADR 0555).
