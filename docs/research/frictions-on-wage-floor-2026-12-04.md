# The wage floor with frictions on

Date: 2026-12-04. Issue: #997 (from #996, RFC 0428 D4). Main 436d79d. Stage: Working.

## Question

RFC 0428 gave the reference's labour market a floor, the value of non-employment z w0 P / P0
(ADRs 0566 to 0568, P192 = 0.47), and #996 gave the frictionless agent model the same floor. With
frictions on the wage moves by ADR 0019's rule:

```
dlnw = pi^e + clip( kappa_w (x_i + u*_i), -c_max, c_max ),  times (1 - delta_w) when negative
```

with no floor. Where a province's value added falls far enough, the rule cuts its wage each tick
(damped by delta_w) towards zero while employment stays near the natural rate, so the
frictions-on run has no rest point where the reference has one. How should the floor enter the
rule, and how does it meet the rigidity delta_w (P40) and the wage clip c_max (P191)?

## Options

1. **A bound on the step.** The rule runs as now and the new wage is the larger of its result
   and the floor: a projection of the wage path onto w >= floor. Where the bound binds,
   employment is the labour targets at the floor and the province takes unemployment above u*.
   This is the structure of the downward-rigidity models the closure study already lists:
   W_t >= delta W_{t-1} with complementary slackness on employment (Schmitt-Grohe and Uribe 2016,
   JPE 124(5); Rodriguez-Clare, Ulate and Vasquez, NBER w27905), with the floor in place of the
   lagged wage. The rest points of a projected adjustment are the solutions of the
   complementarity it projects onto (Dupuis and Nagurney 1993; Nagurney and Zhang 1996), so with
   the rule's own rest point at x_i = -u*_i the run's rest points are the reference's floor
   closure.
2. **A reservation wage in the excess-demand term.** Labour supply is L^s above the floor and 0
   below it, so x_i jumps from about -u* to the targets over L^s as the wage crosses the floor.
   With one value of non-employment for the whole province, supply is a correspondence at the
   floor: the clipped excess term pushes the wage up by up to c_max a tick below it and down by
   up to (1 - delta_w) c_max above it, so the wage saws around the floor with an amplitude set by
   the clip, not by the data, and has no rest point. A smooth reservation-wage distribution
   (Kim and Vogel's participation margin) would remove the jump but moves every equilibrium, the
   option E that RFC 0428 D1 rejected for the reference.

Not measured: option 2 has no rest point at the floor by construction.

## Measurement (option 1)

The test of #996 with frictions on (`EconParams::default()`: kappa_w 0.1 with the gain cap,
delta_w 0.5, c_max 0.1): the P2 fixture with one province's A cut to a fifth, its reference root
under the floor closure as oracle (`ceteris_reference::solve::equilibrium`), wages over the world
price index and employment against the root's, every province.

| Variant | Ticks | Worst relative gap | Hit province, unemployment above u* (reference 0.6095) |
| --- | --- | --- | --- |
| No floor (main 436d79d) | 2,400 | 1.561 | not at the root |
| Floor as a bound after the step | 1,200 | 1.28e-5 | 0.6095 |
| Floor as a bound after the step | 2,400 | 9.79e-9 | 0.6095 |

The bound applies after the clip and after the rigidity, so delta_w slows the approach to the
floor from above and nothing else. A rise to the floor (the floor moving up with P, or a wage
already below it) is taken in one tick: below the floor no worker supplies labour, so a wage left
below it by the clip would hire labour the closure says is not supplied.

At the data state every floor is slack (lowest a = 0.26, RFC 0428), so runs where no floor binds
are unchanged bit for bit: the P0 and P2 goldens and the fixture's E3 x10 ensemble record are
unchanged. One golden moves: the P3 workbench's `tariff` branch sets country 0's wages to 1.1 by
an edit at tick 8, about 2% of their floors (40.9 to 71.1), and the floor lifts them in the next
tick.

## Outcome

RFC 0429: the floor bounds the frictions-on wage step after the clip and the rigidity, and a rise
to it is not clipped. Test `frictions_on_run_reaches_the_reference_floor` (1,200 ticks, V1's 1%).
