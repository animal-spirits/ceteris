# The reference solver past border x2.2: continuation, and where the branch ends

Date: 2026-12-04. Issue: #992 (blocks #989, #942). Main cd1329e. Stage: Right.

## Question

On the CI pack the reference GE solver converges from the data state up to border x2.2 and fails
at x2.5, x2.8, x3, x5 and x10, with its tatonnement fallback pinned at the step cap. Warm starts
from solved neighbours also fail (x2 from x1). Is that solver failure, or is there no equilibrium?

## Setup

CI pack calibrated as `scripts/pack-ci.sh` does, frictionless, `drift: false`; inputs exported by
`write_inputs` after `shock::apply` and `shock::trade_params` at border x1, x3, x5 and x10 (the
#989 exports). The border shock changes only the crossings between two countries: k times
m^-theta and inv_loss over m. All other inputs are equal (checked field by field). Residual
evaluation takes 0.078 s; 12,706 unknowns (11,366 ln p, 1,340 ln w).

## Why Newton stalls

1. At x2.2 Newton from the data state needs 993 s; past it the unpreconditioned GMRES stalls at
   0.4% relative residual after 150 vectors, and the Newton step goes nowhere.
2. A warm start from a solved neighbour lands where Slovenia's fuel enterprises (value-added
   share 0.043 at base) produce exactly zero, and Newton loses its gradient there.
3. Plain continuation fails even for a 0.5% border step near x2.2 without a tangent predictor: the
   predictor's start residual is 0.027 instead of 30 for that step.

## Continuation

Because the shock is a power law in m, the inputs at m^t are exactly the geometric blend of the
two ends' k and inv_loss, so continuation runs inside the reference crate on the exported inputs
(`continuation::blend`, half point equal to border sqrt(3) within 1e-14). Each point is:

- a tangent predictor, J dx/dt = -dF/dt with dF/dt by forward difference (delta 1e-6);
- a Newton-Krylov corrector whose GMRES (200 vectors) is right-preconditioned by the Jacobian's
  province blocks (each province's active cells and its wage, differenced with delta 1e-7, 16
  provinces apart, LU with partial pivoting); steps capped at 0.3 and backtracked on the 2-norm.

The tangent solves reach 1e-8 relative residual at every point. On the fixture, border x2 by continuation reaches the direct root within 1e-8 (test
`continuation_reaches_the_direct_root`).

## Results on the CI pack

A probe (step in ln m, 0.05 halving to 1e-4) and three production solves (`ceteris reference
solve --from x1 --inputs xM`, step in t from 0.02) all pass x2.2 and all stop at the same place:

| Run | Last t | Border at the last point | Step there |
|---|---|---|---|
| probe | | x2.26722 | ln m 9.8e-5 |
| x3 | 0.7447 | x2.266 | 1.8e-4 |
| x5 | 0.5077 | x2.264 | 8.8e-5 |
| x10 | 0.3544 | x2.262 | 1.2e-4 |

From x1 to x2.0 a point costs 5 to 6 corrector steps at step 0.05 in ln m; from x2.2 the step falls
to 2e-4 and the corrector needs 6 to 10.

## Where the branch ends

One unknown dominates the branch's tangent from x1.7 on: ln w of province 1189, a Slovenian
province (country 28, the CI pack's SVN). It falls from 3.66 at x1.105 to -1.615 at x2.267 (the
wage 38.9 to 0.199, 195 times lower); the next is province 1150, also Slovenian (3.59 to -0.65).
Every other wage stays above ln 1.46.

Fits of |d ln w / d ln m| over x2.15 to x2.267 to A (l* - l)^-beta:

| beta | l* as a border | SSE (log scale) |
|---|---|---|
| 0.5 (a fold) | x2.2705 | 0.230 |
| 0.75 | x2.2759 | 0.025 |
| 1.0 (ln w to minus infinity) | x2.2831 | 0.0029 |
| 1.25 | x2.2915 | 0.024 |

So the wage goes to zero at about x2.28; it is not a turning point that a pseudo-arclength method
could pass.

The mechanism, from `model::evaluate` along the branch for province 1189 (employment held at the
natural rate, labour demand 11,100 to 11,111 against an employed supply of 11,100):

| Border | Wage | Value added / output, goods 1, 7, 8, 9 |
|---|---|---|
| x1.105 | 38.86 | 0.0457, 0.0737, 0.0975, 0.181 |
| x1.492 | 16.65 | 0.0227, 0.0257, 0.0344, 0.0767 |
| x2.014 | 4.474 | 0.0063, 0.0068, 0.0080, 0.0206 |
| x2.198 | 1.192 | 0.0017, 0.0018, 0.0021, 0.0055 |
| x2.254 | 0.386 | 0.00054, 0.00058, 0.00066, 0.00178 |
| x2.267 | 0.199 | 0.00028, 0.00030, 0.00034, 0.00092 |

As the border thickens, the traded inputs of the province's four sectors (good 1, fuel, and the
local goods 7, 8, 9) cost more relative to what they sell for, and value added per unit falls
toward zero in all four together. The reference model holds every province's employment at its
natural rate, N = (1 - u*) L^s, so the wage is what clears the labour market and falls with value
added. Value added per unit extrapolates to zero between x2.28 and x2.29 (good 9, linear in m over
the last two points), the same place as the wage fit. Past it, sales do not cover inputs at any
positive wage, and the reference model has no equilibrium with all provinces employed at the
natural rate.

## Answer

At x3, x5 and x10 on the CI pack, the reference model has no equilibrium on the branch from the
base economy. The branch ends at about x2.28, where Slovenia's province 1189 has zero value added
and its wage reaches zero. This is non-existence under the model's full-employment closure, not a
solver failure: the continuation tracks the branch to x2.267 with residual at TOL at every point.
The solver now says so: it stops with the last t and names the unknown moving fastest along the
branch.

The agent model's #989 failure at x10 is the same squeeze seen dynamically: local value-added
prices fall below the wage (#989). Whether the reference should instead allow unemployment above
u* where value added cannot pay a positive wage (a labour closure with a wage floor or a
complementarity condition) is a model question, and needs its own research and RFC: filed as a
follow-up issue, not decided here.

## Negative results

- Unpreconditioned GMRES in the corrector: stalls at 0.4% after 150 vectors past x2.2.
- Continuation without a tangent predictor: fails for a 0.5% step near x2.2.
- A wider step near the end (probe at h 0.0004 in ln m) fails at x2.2588 and must halve; no setting
  passed x2.2677.
