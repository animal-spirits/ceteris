# RFC 0688. The class stage of the distance fit searches near its answer

Status: accepted
Date: 2026-12-29
Design sections: 15.3
Release: 1.0, P9 (#1478)
Research: none; it carries RFC 0675 on to the stage after the trials

## Summary

After the search for epsilon, the distance fit gives each theta class its own scale s_c (ADR 0415). On the full pack of 2000 with the data of #1529 this stage ran for more than three hours after eight finished trials and was stopped by its time limit, silent for its last 78 minutes in the class of fuels. RFC 0675 mended the trials and left this stage as it was.

Four things made it slow:

1. A class whose groups sit at nu 0 looked for the s_c that meets the data's distance coefficient on [0, 4], and only then for the smaller s_c that its import share allows. The far end is probed first. Trade hardly balances there, and one Sinkhorn scaling can take up to 1,000,000 sweeps. The far root was then thrown away.
2. A class whose nu falls to 0 during its joint solve was bisected on [0, 4] for the s_c where that happens, with a full solve for nu at each step. Each time the lower end of the bracket rose, the upper end went back to 4, so the search began again about every 15 steps.
3. Each probe of the joint solve computed the data state twice: once for the distance coefficient, once for the import share.
4. The first pass fitted the borders and theta_2 again, which the trial had just done.

The stage kept nothing of what it had finished, so a rerun began it again.

## Decisions
### D1. How does a class find its s_c?

Options:

- A. Outwards from the s_c it has, widening fourfold up to the ends allowed today. A class at nu 0 follows the smaller of its two residuals, the distance coefficient's and the import share's: both fall as s_c rises, so the smaller root is the root of the smaller residual and the larger root is never looked for. A class whose nu falls to 0 in the joint solve is solved that way first; if the share sets its s_c there, that is the cap that the bisection looked for.
- B. As today, with a scaling that gives up after a while. RFC 0675 tried that on the P2 fixture and found it unsafe: a scaling stood still for 50,000 sweeps and converged after 91,598.
- C. Leave out the class stage where it does not finish. The classes would keep s_c 1 and miss their own distance coefficients (ADR 0415).

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-29.
Row: ADR 1238

The definition of the answer does not change, and its root moves within the tolerance of the search, 1e-6 in s_c. One case that was an error is now a result: a class whose data coefficient is out of reach even at s_c 4 while its import share sets a smaller s_c. The share's s_c is the answer there, as it is when the coefficient's root is 3.9.

Each probe reads the coefficient and the shares from one data state, and the first pass takes the borders and theta_2 of the trial, which settled at the same scales. Neither changes what is solved.

### D2. What is kept of a class stage that is stopped?

Options:

- A. Each finished border fit, theta_2 and s_c, in the fit cache under the trial it starts from. A rerun replays them bit for bit and goes on.
- B. Each probe. A rerun would lose less, but a probe starts its scalings from the first probe of its search, which would have to be kept or computed again.
- C. Nothing, as today.

Recommendation: A, because the longest step is one border fit, ten minutes on the full pack.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-29.
Row: ADR 1239

The stage also prints a line for each probe, so a log shows what it does.

## Pass criteria

1. The tests of the distance fit pass, with no tolerance changed.
2. On the CI pack, set up as the full pack's fit (fuels capped by their imports), the stage gives the same scales as before within 1e-5, in fewer data states.
3. A stage stopped half way and started again ends on the same bits as one that was not.
4. On the full pack with the data of #1529 the stage finishes. The owner's machine measures it.

## Results

1. Met: the 36 tests that were there pass as they were, and two new ones hold the search below the cap and the replay of a stopped stage.
2. Met as far as the old stage came. On the CI pack at epsilon 0.3903, with class 4 capped by its imports at s_c 0.42, the first three classes end on the same s_c within 1e-12 (1.4399841607885, 0.8001205971959, 0.1029877675676), in 13 data states each instead of 26. In class 3 the old stage was stopped in the search of point 2, unfinished after 354 data states; the new one needed 8, and 101 for all five classes in every pass. With theta_2 fitted too, as on the full pack, the stage finished in 91 data states for the classes and four border fits.
3. Met on the P2 fixture (`a_stopped_class_fit_goes_on_where_it_was`): the last line of the kept steps cut in the middle, the same bits at the end.
4. Met on 2026-12-31. The first full run, 2026-12-30 on the data of #1974, ended on a false root after eight hours. With that and the fault below mended, one epsilon with its class stage took 9,805 s on the full pack (commit 3e0b7320): epsilon 0.38991, theta_2 8.60409, s_c 1.4355, 0.8002, 0, 0 and 0.4056. The pooled distance coefficient is -0.75126 where the data's is -0.75122, which puts epsilon 0.00007 from its answer against a tolerance of 0.001. The held-out coefficient of class 4 still misses, -0.687 against -1.429, as in every fit so far; a class capped by its imports is exempt (ADR 0653).

### The false root of 2026-12-30

The run stopped at epsilon 0.38991 with class 2 at s_c 8.5e-8 and its distance coefficient at -0.8188, where the data's is -0.8000. The class has no root there: freight alone, at s_c 0, already makes its trade fall with distance more than the data's, and s_c is not below 0 (P179), since a cost that falls with distance is none. Its answer is s_c 0 with nu at its import share, as in the fit of 2026-12-29 (epsilon 0.39030), which missed by -0.0177. The miss is now -0.0188, 0.6 of the data's standard error of 0.0321.

The search did not get there because of a fault in `joint_newton` that the data had only not met before. A Newton step that leaves [0, 4] is halved until it stays inside. Next to 0 each halved step still reduces the residual a little, so s_c creeps towards 0, and once such a step was shorter than SCALE_TOL the search took the place for a root. The check of #1256 then rightly refused it. Now only a full step that short is a root; a short halved step that heads below 0 goes to s_c 0 and solves the nu there, and any other is left to the reduced search. No tolerance changes.

On the small map, with class 2's data coefficient set 0.0159 and 0.0359 above the model's at s_c 0, the old search ends in the same error in both cases (s_c 2.6e-9 and 4.7e-8), and the new one returns s_c 0 with the import share met within 1e-14. `halved_steps_that_creep_to_s_c_zero_take_the_floor` holds it over 200 slopes and three starts; the old search fails it.

### An answer that depended on its start (2026-12-31)

Three fits of the full pack at almost the same epsilon gave theta_2 8.751, 8.667 and 8.632, each lower than the one it began from. The data had hardly moved. On the CI pack the same data gave 7.1905 from a start at 8.751 and 7.1737 from one at 8.667.

`at_theta` builds the kernel of a good at another theta. It rescaled the border crossings only: the legs inside a country and those to its gateways kept the theta of the inputs. It also raised the gateway masses in a crossing to the power, which theta does not touch (ADR 0092). Both are mended, and `tests/at_theta.rs` holds every leg against a kernel built at that theta. From 8.751 and from 8.632 the fit on the CI pack now gives 6.525978712175, equal to 2e-14.

## Spec changes

- 15.3; appendix A; econ SPEC, the epsilon fit.

## References

- RFC 0353 (ADR 0373); RFC 0361; RFC 0369 (ADR 0415); RFC 0499; RFC 0675; #931; #1478; #1529.
