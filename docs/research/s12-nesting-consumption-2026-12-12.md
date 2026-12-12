# S12 and V1 nesting: the loop runs through household spending

Date: 2026-12-12. Issue: #1213 (ADRs 0021, 0590, 0633, 0634, 0638, 0639). Main f901f5c.
Stage: Right (a finding). Probe hooks were run locally and not committed; the figures name the
probe and its settings.

## Question

With S12 on, V1's frictionless fixture does not settle at the GE reference above a sourcing
half-life of 2 to 4 months, while P53's prior is 12 to 48 months and the CI pack's fit is 30.6
(#1213). Which part of the model carries the cycle, and what change nests S12 without moving
P53 or the price rule's step P03?

## Earlier evidence (#1213 comments, 2026-12-11 and 2026-12-12)

1. Stability ends where kappa1 times the half-life lies between 0.1 and 0.2.
2. The unstable mode is an income loop. Households spend their whole money balance each tick
   (8.6's P2 stand-in, m = 1 and lambda = 0), so a price move changes incomes, which change next
   tick's spending one for one. Under quantity-weight smoothing the value elasticity of demand is
   +1 at impact.
3. Rejected as fixes: pricing on target weights, capping only traded goods' gains, a global
   bound on kappa1 (it fails V1's 1% at instant sourcing), slowing only local goods' gains.

## Probe

`systems::demand` was given two local hooks, both off unless an environment variable is set.

- Share of balance: each pop spends the share 1 - 2^(-1/h) of its balance, h the spend
  half-life in months. This is 8.6's rule with m = 0 and w\* = 0.
- Buffer stock: expected income ybar is last tick's income smoothed at half-life H; spending is
  m ybar + lambda (M - ybar), clamped to [0, M]. This is 8.6's rule with w\* = 1. Balances start
  at their P2 levels, so every run has a start transient.

Figures are the largest log deviation of prices from the reference in ticks 1100 to 1200 on the
frictionless fixture (kappa1 0.05, 1,200 ticks), at sourcing half-life 0 (instant), 12, 30.6 and
48 months. "Default" is the largest relative price gap between a sticky run and an instant run
of the default fixture at tick 1200.

| Spending rule | 0 | 12 | 30.6 | 48 | Default |
| --- | --- | --- | --- | --- | --- |
| Whole balance (P2 stand-in) | stable | 2.29 | 3.07 | 5.20 | 3.07 at 30.6 |
| Share of balance, h 6 | 1.9e-4 | | 1.6e-3 | 0.14 | |
| Share of balance, h 8 | 2.3e-4 | | 2.6e-4 | 2.7e-2 | |
| Share of balance, h 12 | 3.2e-4 | 3.1e-4 | 3.1e-4 | 1.6e-3 | 1.1e-5 at 30.6, 3.3e-4 at 48 |
| Share of balance, h 16 | 4.5e-4 | | 4.1e-4 | 6.3e-4 | |
| Buffer, m 1, H 12, lambda 0.05 | 2.8e-4 | 6.2e-4 | 2.59 | 3.08 | 1.01 at 30.6, diverging |
| Buffer, m 1, H 60, lambda 0.056 | 3.0e-5 | 4.6e-5 | 1.12 | 1.67 | |
| Buffer, m 1, H 120, lambda 0.056 | 1.5e-4 | 1.2e-4 | 1.38 | 1.97 | 0.63 at 30.6 |
| Buffer, m 0.8, H 12, lambda 0.056 | 1.9e-3 | | 1.2e-2 | 0.21 | |
| Buffer, m 0.7, H 12, lambda 0.05 | 1.0e-3 | | 3.5e-3 | 3.1e-2, decaying | |
| Buffer, m 0.7, H 12, lambda 0.02 | 1.5e-3 | | 1.5e-3 | 1.6e-3 | |
| Buffer, m 0.5, H 12, lambda 0.05 | 1.5e-4 | | 2.8e-4 | 6.1e-3 | 4.3e-3 at 48 |
| Buffer, m 0.5, H 12, lambda 0.02 | 2.4e-4 | | 2.2e-4 | 3.6e-4 | 7.2e-5 at 48 |
| Buffer, m 0.5, H 12, lambda 0.01 | 1.3e-2 | | 3.8e-3 | 1.3e-3 | |
| Buffer, m 0.5, H 12, lambda 0.056 | 1.4e-4 | | 6.0e-4 | 1.2e-2, decaying | 6.6e-4 at 30.6 |
| Buffer, m 0.2, H 12, lambda 0.056 | 2.2e-4 | | 2.3e-4 | 5.8e-3 | |

The start transient is 0.1 to 0.6 in ticks 100 to 200 for every rule other than the whole
balance, because balances start at full-spend levels. It is smallest at high m.

## Findings

1. The cycle runs through household spending. The whole-balance stand-in and the buffer rule at
   m = 1 cycle at 30.6 and 48 months. Spending below one for one on impact is not enough by
   itself: the share-of-balance rules at h 6 and 8 and the buffer rule at m = 0.8 miss 1% at 48.
   The configurations that nest at instant sourcing, 30.6 and 48 are share of balance at h 12
   and 16, and the buffer rule at m 0.5 to 0.7 with lambda 0.02, m 0.5 with lambda 0.05 and
   m 0.2; m 0.5 with lambda 0.01 nests at 30.6 and 48 only (finding 3).
2. Smoothing income more slowly does not help when m = 1 (H 12, 60 and 120 all fail at 30.6).
   The impact propensity m is what matters.
3. Inside P37's prior (m 0.5 to 1, lambda 0.01 to 0.05 per month), m = 0.5 to 0.7 with lambda
   0.02 nests at 30.6 and 48 in the frictionless and default modes. m = 1, the prior's top,
   does not. m = 0.7 with lambda 0.05 settles too slowly to be within 1% at 48 months by
   tick 1200. m = 0.5 with lambda 0.01 nests at 30.6 and 48 but misses 1% at instant sourcing.
4. The price rule (P03, kappa1) and P53 need no change. The fix belongs to 8.6's consumption
   rule, which 8.6 already schedules for calibration in P5 with money and banks, disciplined by
   intertemporal MPCs (Fagereng, Holm and Natvik 2021; Auclert, Rognlie and Straub 2024).

## Limits

The probe is one fixture, one kappa1 and one pop structure; P37 will differ by wealth bracket
and labour status. The buffer hook fixes w\* at 1 and starts balances off the rule's steady
state. Whether the calibrated rule nests S12 is a test to run then, not a result here.
