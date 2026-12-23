# The drifted reference: why the direct solve sticks, and the calibration's own root

Date: 2026-12-23. Issue: #1702 (P3 gate item 6, #171). Main 099f58b. Stage: Right.

## Question

P3 gate item 6 grades the tariff experiment against the reference equilibrium at drifted
fundamentals (RFC 0437). On the full pack that reference has never solved: the runs of 2026-12-06
(2b546b1) and 2026-12-22 both ended with the tatonnement fallback at its step clip after 5,000
iterations. ADR 0599's line search (#1037) was checked on the full pack with the nesting test
only, whose reference has no drift. Is there no equilibrium, or does the solver not find it?

A method qualifies if it reaches the tolerance of 1e-10 from the
calibrated pack at every month item 6 reads, solves cases built to stop the direct solve, and
gives the direct solve's root where both converge. No tolerance, cap or pass criterion moves.

## Setup

The CI pack calibrated at 099f58b as `scripts/pack-ci.sh` does (1,340 provinces, 12,706 unknowns),
its reference economies built as item 6 builds them. An idle cell is an active market whose output
is exactly zero. A harder drift is the pack's own log drift times 1.5. Times are on a 4-core cloud
host that ran other work, so they are rough.

## Why the direct solve sticks

1. **It starts where some cells are idle.** The direct solve starts at the calibration's undrifted
   prices and wages with the drifted A and L0. The cost of a unit of value added rises as A falls,
   and where the price no longer covers it the enterprise hires no one. At month 504 of the CI pack
   56 cells start idle. An idle cell's equation, ln((D + e) / (Q + e)) with e = 1e-12 of its base
   size, is about ln 1e12 = 27.6 and flat in the cell's own price, so Newton has no direction there
   and a tatonnement step is clipped for ever. The full pack's worst markets on 22 December were
   cells of good 1 at 26.2 to 26.9.
2. **GMRES misses its tolerance.** With 100 vectors and no preconditioner it stops at 0.10 to 0.21
   relative residual where 1e-2 to 1e-8 is asked, from the 19th Newton step on. The steps are then
   poor and Newton converges linearly at best. RFC 0427 measured the same stall for border shocks.

| Economy | Direct Newton |
|---|---|
| CI pack, month 504 | 25 steps, from 56 idle cells |
| CI pack, month 48, drift x1.5 | 46 steps, from 28 idle cells |
| CI pack, month 504, drift x1.5 | fails: residual 12.8 after 80 steps, one cell idle a step earlier |
| P2 fixture, A of country 0 at e^-4 | fails: 23.8 after 200 steps, 57 idle at the start |
| P2 fixture, A of country 1 at e^-3 | fails: 15.5 after 200 steps, 57 idle at the start |
| P2 fixture, A of country 1 at e^-4 | fails: 22.4 after 200 steps, 57 idle at the start |
| P2 fixture, A of country 2 at e^-4 | fails: 17.3 after 200 steps, 56 idle at the start |

The other 12 fixture cases (each of 4 countries at e^-2, e^-2.5, e^-3 and e^-4) converge.

## The calibration's own root

At the calibration's prices and wages every goods market of the CI pack clears to 1e-13 and every
province's labour demand is its natural-rate employment. The start residual (2.98 undrifted) is
only the wage floor of ADR 0566: some calibrated wages lie below the value of non-employment, by up
to 1.49 in ln. With those floors lowered below the wages, the calibration's own point is a root,
with residual 1.2e-13. The drifted equilibrium can then be followed from a known root, with no
search: the floors rise to their values while A and L0 drift.

## Continuation

`continuation::equilibrium` (ADR 0565) follows a root through a parameter with a tangent predictor
and a corrector preconditioned by the Jacobian's province blocks. Extended to move A, L0 and the
floors, it gives:

| Economy | Continuation |
|---|---|
| CI pack, item 6's nine months (48, 84, then 144 to 504 by 60), baseline and branch | all solve, residuals at most 6.9e-11; 273 s for month 48, 138 to 184 s for each later one |
| CI pack, month 504, drift x1.5 | solves, residual 1.8e-11, no idle cell |
| P2 fixture, the 16 cases above | all solve, residuals at most 1.5e-11, 6 to 10 points, about 1 s each |

At month 48 of the CI pack, where the direct Newton also converges (28 steps), the two roots differ
by at most 2.7e-10 in any ln p or ln w.

Two changes make it affordable. The province blocks of a point serve its whole corrector, since
GMRES reaches 1e-8 in about 40 products with them, where building them takes 176 evaluations; and a
predictor that would leave a cell idle is refused before its corrector runs.

## Options

- A. Keep the direct solve. Fails the full pack and the cases above.
- B. Precondition the direct solve. It cures the second cause and not the first: Newton still starts
  among idle cells.
- C. Continue from the calibration's own root. Solves every case tried.

C is chosen: it removes both causes, starts from a point known to be exact, and when it stops it
names where the branch ends (ADR 0565), which tells a missing equilibrium from a failed search.

## Not shown here

The full pack is not in the cloud. Whether its drifted reference solves at every month is measured
by `the_reference_solves_at_every_month_read` on the owner's Mac; the result goes on #1702.

## References

- Allgower, E. L. and Georg, K. (2003). Introduction to Numerical Continuation Methods. SIAM.
- Knoll, D. A. and Keyes, D. E. (2004). Jacobian-free Newton-Krylov methods: a survey of approaches
  and applications. Journal of Computational Physics 193(2), 357-397.
