# RFC RFCNUM. The Gaussian-process emulator takes a Matern 5/2 kernel

Status: accepted
Date: 2026-12-18
Design sections: 15.2; specs/inference/SPEC.md
Release: 1.0, P9 (#1511)
Research: [gp-kernel-2026-12-18.md](../docs/research/gp-kernel-2026-12-18.md)

## Summary

The history-matching emulator (ADR 0113) used a squared-exponential kernel. After the data
state's start moved (RFC 0513), its pre-registered held-out check failed on main: 5 of 10
toy-world runs inside 2 sd against at least 8, and 0.82 of 100 (0.91 inside 3 sd). The fit is an
interior optimum; more optimiser evaluations, a wider box, a trend mean and a cross-validated
variance scale (Bachoc 2013) all leave it failing. The squared-exponential kernel's variance is
too small between design points (Stein 1999). A Matern 5/2 kernel passes the check (10 of 10;
0.98 of 100) at the cost of a less accurate mean on very smooth functions. History matching rules
out the truth when the emulator is overconfident, so this RFC takes the calibrated kernel. The
check's criterion is unchanged.

## Decisions

### D1. Which kernel does the GP emulator use?

Options:

- A. Matern 5/2, `sf2 (1 + r + r^2 / 3) exp(-r)` with `r = sqrt(5 sum_i ((a_i - b_i) / l_i)^2)`,
  same box, starts and nugget.
- B. Squared exponential, as now: the more accurate mean and the better log score in every case
  of the study, but 3-sd coverage 0.91 on the toy world and 0.92 on exp(x) cos(y).
- C. Matern 3/2: overcovers and loses more accuracy (toy RMSE 6.2e-3 of the sd).
- D. Squared exponential with a leave-one-out variance scale (Bachoc 2013): the factor is 0.996
  on the toy world, so the check still fails.

Recommendation: A, because history matching's cut at 3 sd rules out the truth whenever the
emulator's interval misses it, the one error a later wave cannot undo (Vernon, Goldstein and Bower
2010); the held-out diagnostic of Bastos and O'Hagan (2009) accepts A and rejects B on the toy
world; A's 3-sd coverage is within 0.02 of nominal in 5 of 6 study cases; and A is the default of
DiceKriging and RobustGaSP for computer experiments. B's better log score comes from a sharper
mean, which history matching does not reward at the price of false exclusions.

Decision: A, recorded under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR ADRK

### D2. The off-design unit test's accuracy bound

Options:

- A. Move `predicts_a_smooth_function_off_the_design`'s per-point bound from 0.02 to 0.04: the
  0.02 was set for the squared-exponential kernel's accuracy on exp(x) cos(y); under A of D1 the
  largest of 20 errors is 0.026 and of 100 is 0.031. Its 3-sd coverage criterion (18 of 20) is
  unchanged and passes.
- B. Keep 0.02 and add training points: changes the design the test was fixed on.

Recommendation: A, because the bound measured the kernel's accuracy, which D1 knowingly trades,
and the test's calibration criterion stays as fixed.

Decision: A, recorded under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR ADRB

## Spec changes

- specs/inference/SPEC.md, Emulator: the Matern 5/2 kernel (ADR ADRK).
- specs/inference/SPEC.md, test plan: the toy-world coverage record after #1506 and the unit
  test's bound (ADR ADRB).

RFC 0515's spike compared the ensemble with the squared-exponential GP; its GP column is not
rerun here.
