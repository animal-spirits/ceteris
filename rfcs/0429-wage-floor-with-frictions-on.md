# RFC 0429. The wage floor with frictions on: a bound on the wage step

Status: accepted
Date: 2026-12-04
Design sections: 8.7 (labour); econ SPEC Wages
Release: 1.0, P5 (#997; from #996, RFC 0428 D4)
Research: [frictions-on-wage-floor-2026-12-04.md](../docs/research/frictions-on-wage-floor-2026-12-04.md)
(#997)

## Summary

RFC 0428 gave the reference's labour market a floor, the value of non-employment z w0 P / P0
(ADRs 0566 to 0568, P192), and #996 gave the frictionless agent model the same floor. With
frictions on the wage still moves by ADR 0019's rule alone, so where a province's value added
falls far enough the rule cuts its wage towards zero with employment near the natural rate, and
the run has no rest point where the reference has one. This RFC bounds the rule's step below by
the same floor: the new wage is the larger of the rule's result and the floor, after the clip and
the rigidity, and where the bound binds the province takes unemployment above u*. Where no floor
binds, as at every pack's base, runs are unchanged bit for bit.

## Decisions

### D1. How the floor enters the frictions-on wage rule

Options:

- A. A bound on the step: w_t = max(rule(w_{t-1}), z w0 P / P0). A projection of the wage path
  onto the floor, the structure of downward-rigidity models (W_t >= delta W_{t-1} with
  complementary slackness on employment: Schmitt-Grohe and Uribe 2016; Rodriguez-Clare, Ulate
  and Vasquez) with the floor in place of the lagged wage. The rest points of a projected
  adjustment are the solutions of the complementarity it projects onto (Dupuis and Nagurney
  1993), so the run's rest points are the reference's floor closure (ADR 0566).
- B. A reservation wage in the excess-demand term: supply L^s above the floor, 0 below. With one
  value of non-employment per province supply jumps at the floor, so the clipped term saws the
  wage around it with an amplitude set by the clip, with no rest point.
- C. A smooth reservation-wage distribution in supply: removes B's jump but moves every
  equilibrium, the closure RFC 0428 D1 rejected (option E) for the reference.
- D. No floor with frictions on: the frictions-on run keeps no rest point where the frictionless
  run and the reference have one.

Recommendation: A, because it is the only option whose rest points are the reference's, it
leaves every run where the floor is slack unchanged, and it is measured: on the P2 fixture with
one province's A cut to a fifth, the frictions-on run (kappa_w 0.1 with the gain cap, delta_w
0.5, c_max 0.1) reaches the reference's root within 1.3e-5 at 1,200 ticks and 9.8e-9 at 2,400,
against 1.56 without the floor; the province's unemployment above u* is the reference's 0.6095.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-04.
Row: ADR 0569

### D2. The bound's order against the rigidity delta_w (P40) and the wage clip c_max (P191)

Options:

- A. The bound applies after the clip and the rigidity, and a rise to the floor is not clipped:
  delta_w slows the approach to the floor from above and nothing else, and a wage below the floor
  (the floor rising with P faster than the rule, or a shock) is lifted to it in the tick.
- B. The rise to the floor is clipped at pi^e + c_max a tick: a wage below the floor for several
  ticks hires labour the closure says is not supplied, since below it no worker works.
- C. The floor replaces the rigidity where it binds (delta_w off at the floor): changes the
  approach from above, which ADR 0019 governs, for no gain in the rest point.

Recommendation: A, because the floor is a participation constraint, not a wage-setting
adjustment: P191 bounds how fast the excess-demand term moves the wage and P40 how fast it is
cut, and neither speaks to a wage workers do not accept. A keeps both as they are above the floor.
In the smoothed calibration build the floor is a branch that keeps its primal outcome (ADR 0530),
as the rigidity's sign test does.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-04.
Row: ADR 0570

### D3. The oracle

The frictions-on run is judged as the frictionless one is (#996): the P2 fixture with one
province's A cut to a fifth, wages over the world price index and employment in every province
within V1's 1% of the reference's root under the floor closure, the hit province at its floor
with unemployment above u*.

Decision: the reference's root as the oracle, recommended, taken under Antonio's standing rule
(ADR 0528), 2026-12-04.

## Spec changes

- spec 08, 8.7 labour: the floor bounds the wage with frictions on as well (ADRs 0569, 0570).
- econ SPEC, Wages: the bound after the clip and the rigidity, unclipped rises to it, the test.

## Tests

- `ceteris-cli` `tests/wage_floor.rs`: `frictions_on_run_reaches_the_reference_floor` (1,200
  ticks, `EconParams::default()`); it fails without the floor (1.56 at 2,400 ticks).
- Golden move, reviewed: `tests/golden/p3-workbench.txt`, the four `tariff` members only. That
  branch's edit at tick 8 sets the wage of every province of country 0 to 1.1, about 2% of its
  floor (40.9 to 71.1 on the fixture), and the floor lifts it in the next tick, as D2 decides.
  The `main` members, the P0 and P2 goldens and the fixture's E3 x10 ensemble record are
  unchanged (every floor slack at the data state).
