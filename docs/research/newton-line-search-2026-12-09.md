# The reference solver's Newton step: which line search

Date: 2026-12-09. Issue: #1037 (P3 gate item 6, #171). Main 4df9ba1. Stage: Working.

## Question

The reference solver finds no equilibrium for the full pack's baseline: Newton-Krylov fails and
the tatonnement fallback stays at its step clip for 5,000 iterations (#1037). The econ SPEC says
the system is solved with Newton-Krylov "(scipy)", but `solve::newton` takes the capped step
(cap 0.3) with no line search, where scipy's `newton_krylov` backtracks by default (Armijo).
Which globalisation should Newton use?

## Evidence

1. The fallback cannot rescue the baseline. On the CI pack with Newton switched off (probe, start
   max residual 0.769, 2-norm 0.403): the Anderson tatonnement holds its max step at the 0.1
   clip to 3,700 iterations, best 0.0751 at iteration 50 and never better; with a residual-decrease
   guard on the Anderson step the 2-norm reaches 2.60 at 250 iterations (88 of 500 steps
   rejected); plain tatonnement without Anderson reaches 7.31 by 200 iterations. The base map
   (step 0.2, clip 0.1) is not a contraction there, so the baseline has to come from Newton.
2. Monotone Armijo (scipy's default; the 2-norm, sufficient decrease 1e-4, halving, the test
   `continuation::corrector` already uses): the reference test `unreachable_destination_solves`
   stalls at max residual 7e-8 after 200 steps. In a curved valley a monotone test accepts only
   tiny steps (negative result).
3. Nonmonotone Armijo (Grippo, Lampariello and Lucidi 1986): the same test against the largest
   2-norm of the last 10 iterates. Every reference test passes, with equal or fewer Newton steps
   (`two_province_closed_form` 118 against 126). CI pack, `p3_reference_ci` nesting test: passes,
   baseline 7 Newton steps (main 7), branch 5.
4. Full pack (run-d2a-967's pack recalibrated at 4df9ba1 plus this change, `P3_GATE_K=32`, RunPod
   32 vCPU, result on #1037, 2026-12-09): `frictionless_tariff_effect_nests` passes in 1,388 s.
   The baseline economy converges by Newton to 6.662e-11 at step 75 with no tatonnement, its
   logged residual (the max-norm; the Armijo test uses the 2-norm) rising from 3.95 to 5.28 by
   step 7 before it descends; whether a monotone test on the 2-norm would refuse that path was not
   measured. The tariff branch converges to 5.134e-11 at step 28. Without a line search (main
   735e657) Newton failed on this baseline and the fallback stalled (#1037).

## Outcome

Newton's capped step is backtracked by a nonmonotone Armijo test on the residual's 2-norm: accept
step t when the new 2-norm is at most (1 - 1e-4 t) times the largest of the last 10 iterates',
halving t from the cap, and take the step anyway once t falls below 1e-4 of the cap. The
tolerance (1e-10), step cap (0.3), iteration cap and fallback are unchanged.

## References

- Grippo, L., Lampariello, F. and Lucidi, S. (1986). A nonmonotone line search technique for
  Newton's method. SIAM Journal on Numerical Analysis 23(4), 707-716.
- Knoll, D. A. and Keyes, D. E. (2004). Jacobian-free Newton-Krylov methods: a survey of approaches
  and applications. Journal of Computational Physics 193(2), 357-397.
- SciPy `scipy.optimize.newton_krylov`: `line_search='armijo'` by default.
