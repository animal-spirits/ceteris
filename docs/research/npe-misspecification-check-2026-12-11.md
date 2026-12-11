# Checking an observation against the simulations before trusting NPE

Date: 2026-12-11. Issue: #1103 (research radar #1101; RFC 0401, ADRs 0492 to 0494; #764).
Main b79d91d. Stage: Working and Right on the toy; no flagship observation is checked yet (P9).

## Question

NPE (ADR 0492, ADR 0493) is trained on summaries simulated from the prior and returns a posterior
for any summaries it is given. If the observed summaries lie where no simulation went, the network
extrapolates and its posterior means nothing, and nothing in the draws says so (Cannon, Ward and
Sisson 2022; Kelly, Warne, Frazier and Nott 2025, arXiv 2503.12315, review the failure). ADR 0494
already widens the posterior for a known discrepancy; it does not detect an unknown one. Which
check should run before an NPE posterior is used, with which settings, and what happens when it
fails?

## Evidence

**The method in use.** The `sbi` package (0.25) ships two checks. `calc_misspecification_mmd`
compares the observation with simulations by the maximum mean discrepancy (Gretton et al. 2012,
JMLR 13), following Schmitt, Buerkner, Koethe and Radev (2023, DAGM GCPR, 541-557): a Gaussian
kernel with the median-heuristic bandwidth (Garreau, Jitkrittum and Kanagawa 2018), the biased
estimator, and a null from the same statistic between simulated sets, with defaults of 1000 null
draws and at most 1000 simulations per statistic; `sbi` returns `p = #{null >= observed} / draws`.
Ceteris adds one to both counts, `p = (1 + #{null >= observed}) / (1 + draws)`, the usual
finite-sample correction for a Monte Carlo test (Phipson and Smyth 2010, Stat. Appl. Genet. Mol. Biol. 9(1)), so p is never 0.
The second, `calc_misspecification_logprob`, needs a separate unconditional density estimator
for the summaries and is unpublished (its docs say so). Schmitt et al. run the MMD in a learned
summary space; with no summary network the test runs in the data space, which `sbi` also offers.

**One observation.** NPE here conditions on one vector of summaries. Schmitt et al. use the
biased estimator so that a single observation can be tested, and report that the power with one
observation is low against small discrepancies and rises quickly with a few. The unbiased
estimator is undefined with one observation. So the check is a screen for summaries the model
cannot produce, and the Kennedy-O'Hagan noise (ADR 0494) still carries the small discrepancies.

**The level.** Neither Schmitt et al. nor `sbi`'s MMD function fix a level; `sbi`'s companion
log-probability test defaults to 0.05, and Schmitt et al. calibrate to a chosen type I error. A
false alarm costs a look at the summaries; a miss lets an extrapolated posterior through, so the
conventional 0.05 is taken rather than a stricter one. With 1000 null draws the smallest p is
1/1001, so 0.05 is resolved.

**Which simulations.** The training summaries are what the network has seen, so they define where
it does not extrapolate. With ADR 0494's noise they include the discrepancy error, so the check
asks whether the observation lies outside the model plus its known discrepancy, the same question
ABC and history matching ask with the same scale. Coordinates are standardised by the training
mean and sd, as the network's inputs are, so no summary dominates the distance by its units.

**One null for all observations.** The null distribution does not involve the observation, so it
is computed once per trained network and reused, as the network itself is amortised. `sbi` draws
a fresh null per call; reusing one changes nothing for each single test and makes many checks
cheap: one null is `1000 x (M^2/2)` kernel values, one observation `M^2/2`.

## Toy results (main b79d91d, debug build)

On the RFC 0400 linear Gaussian toy (`x = (theta_1, theta_1 + theta_2) + 0.3 e`, 5000
simulations), null of 1000 draws with `M = 300`, pass numbers fixed in the SPEC before the run:

- Size: 8 of 200 observations simulated from the model flagged (4 percent at level 5 percent;
  the pass allowed 20).
- Power: (6, 6), (-6, -6), (3, -6), (-3, 6) and (0, 9), each at least 10 noise sd from any
  summary the box can produce, all flagged, p 0.001 to 0.002.

## Recommendation

1. The MMD check as `sbi` and Schmitt et al. define it: biased squared MMD, Gaussian kernel,
   lower-median bandwidth, 1000 null draws, at most 1000 simulations per statistic, one null per
   trained network.
2. In the standardised space of the training summaries, noise included.
3. Level 0.05, fixed; a flagged observation gets no posterior from `sample_checked`.

Not taken: the log-probability check (a second density estimator, unpublished); a learned
summary space (NPE here has no summary network; reopened when one is added); a stricter level
(fewer false alarms bought with misses, which cost more here).
