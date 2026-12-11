# The reference solver's tatonnement fallback: a residual safeguard on the Anderson step

Date: 2026-12-11. Issue: #1102 (research radar #1101). Main e7b5874. Stage: Working.

## Question

The reference solver's fallback, `solve::tatonnement`, mixes the tatonnement map by Anderson
acceleration (memory 5) with no safeguard beyond a restart from the best iterate when the step
grows tenfold. Anderson mixing is not globally convergent: on maps that plain iteration solves
it can stall or diverge, and safeguarded variants restore convergence (Zhang, O'Donoghue and
Boyd 2020; Peng et al. 2018). The radar entry asked whether the #1037 stall came from the
accelerator, and proposed the safeguard: keep an accelerated iterate only when the residual falls,
else take the plain step. Should the fallback take it?

## Evidence

1. Fixture, A/B (`tests/golden/p2-fixture`, `solve::tatonnement` from the data state and from
   40 perturbed starts, sd 0.05 to 0.5 on ln p and ln w, seeds 1 to 10, tolerance 1e-6). Without
   the guard: 41 of 41 converge, mean 102.4 iterations, most 128. With the guard (an accelerated
   iterate whose step max-norm is not below the step it replaced is dropped for the plain step
   from the previous iterate, the history kept): 41 of 41 converge, mean 84.0, most 99, about
   one step in four refused. 40 of the 41 starts need fewer iterations (the data state 76
   against 77) and one needs one more (83 against 82). The guard costs no extra evaluation: the
   test reads the step the next iteration computes anyway.
2. CI pack (`/tmp/ci1188/pack`, recalibrated at format 14, its reference export), the root at the
   natural rate from the data state: without the guard the step stays at the 0.1 clip for 5,000
   iterations (best 0.10000020); with it, 1,154 of 5,000 steps are refused and the step stays at
   the clip (best 0.10000865). The full model, same start: without the guard best 0.10000028
   after 5,000 iterations; with it 1,265 steps refused, best 0.10000020. Neither converges.
3. This repeats the 9 December probe on the same pack (`newton-line-search-2026-12-09.md`,
   evidence 1): plain tatonnement without Anderson diverges there (2-norm 7.31 by 200
   iterations), so the base map, step 0.2 clipped at 0.1, is not a contraction on the CI pack.
   The accelerator is not what stops the fallback; ADR 0599's line search made Newton solve the
   full pack's baseline without it (#1037 closed).

## Outcome

The fallback keeps Anderson mixing with the guard: an accelerated iterate whose step max-norm is
not below the max-norm of the step it replaced is dropped, and the plain step from the previous
iterate is taken instead, with the Anderson history kept; the tenfold restart is unchanged.
Lazy acceptance by the next residual is the form of Peng et al. (2018); the sufficient-decrease
form of Zhang, O'Donoghue and Boyd (2020) needs a step-size schedule that the fixture does not
need. Negative result recorded: on the CI pack the guard does not make the fallback converge,
because the plain map does not contract there, so the radar's hypothesis for #1037 does not hold.

## References

- Anderson, D. G. (1965). Iterative procedures for nonlinear integral equations. J. ACM 12(4).
- Walker, H. F. and Ni, P. (2011). Anderson acceleration for fixed-point iterations. SIAM J.
  Numer. Anal. 49(4).
- Peng, Y., Deng, B., Zhang, J., Geng, F., Qin, W. and Liu, L. (2018). Anderson acceleration for
  geometry optimization and physics simulation. ACM Trans. Graph. 37(4).
- Zhang, J., O'Donoghue, B. and Boyd, S. (2020). Globally convergent type-I Anderson acceleration
  for nonsmooth fixed-point iterations. SIAM J. Optim. 30(4).
- Radar entry #1102 cites two December 2026 preprints on Anderson divergence and safeguarding
  (arXiv 2612.02735, 2609.28950); not read for this study.
