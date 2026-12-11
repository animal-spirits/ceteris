# A cheaper block stability check: an Arnoldi screen before the power measurement

Date: 2026-12-11. Issue #1090 (follow-up of #1121). Feeds RFC 0447.

## Question

Every coupled block's limits (ADRs 0267, 0574, 0591, 0596, 0598) are decided by one criterion:
the map is stable when its spectral radius, measured as the growth rate of its iterates over the
second half of 4,000 ticks from a fixed start vector, is at most 1 + 2e-3 (P157). A run whose
parameters differ from the calibration's measures its limits again (ADR 0596), so every ensemble
member pays for thousands of these measurements. On the CI pack the P3 gate's item 3 spent 2,946 s
on four cores (#1121), most of it in `Block::radius_at`. Can the decisions be made cheaper without
changing any of them?

## Evidence

All measurements are on the CI pack (`scripts/pack-ci.sh`, calibrated from main), on the cloud
host the agent runs on (4 cores). Each traced pass recorded the block's dimension, the 4,000-tick
measurement R, power estimates over shorter runs, and the 80 x 80 Hessenberg matrix of 80 Arnoldi
steps from the same start vector, so the Ritz radius at 20, 40, 60 and 80 steps could be read
off one trace. Members 0 to 7 except 3 were traced at their drawn parameters for one tick; member
3 also with a 16,000-tick measurement. Together: 13,490 radius passes over 32 block dimensions
from 32 to 6,444.

**Shorter power runs change decisions.** Against the 4,000-tick measurement on member 3 (1,842
passes), the stable/unstable decision flips in 23 passes at 2,000 ticks, 21 at 1,000 and 33 at
500. The 4,000-tick measurement itself differs from a 16,000-tick one by at most 1.03e-3 (p99
5.2e-4) and flips 8 decisions; it is the criterion the stored limits were made with, so it stays
the reference. Shortening the run is rejected.

**Arnoldi with a fixed step count reads the radius closely but not safely enough to decide
alone.** The Ritz values of m Arnoldi steps (Saad 2011, ch. 6) are the eigenvalues of the m x m
Hessenberg projection, computed here by the EISPACK `hqr` shifted QR iteration (Press et al. 2007,
11.6; Golub and Van Loan 2013, 7.5). Over the 13,490 passes, the largest Ritz modulus against
the 4,000-tick measurement R (understatement R minus Ritz radius, overstatement the reverse):

| Steps | Decisions that differ, per member | Median error | Largest understatement | Largest overstatement |
| --- | --- | --- | --- | --- |
| 20 | 0 to 140 | 2.2e-3 | 1.2e-1 | 4.0e-2 |
| 40 | 0 to 43 | 2.2e-4 | 1.5e-2 | 6.6e-2 |
| 60 | 2 to 18 | 6.2e-5 | 7.5e-3 | 5.2e-2 |
| 80 | 0 to 23 | 2.3e-5 | 6.0e-3 | 2.7e-2 |

At 60 steps the error is small at the median, but decisions near the threshold still differ, and
80 steps does not remove that. The overstatement is the larger tail: Ritz values are eigenvalues
of a compression of the map and lie in its field of values, which for a non-normal map extends
beyond its spectrum (Trefethen and Embree 2005), so a stable map can show a Ritz radius above 1. The largest case is a stable pass of member 5
(dimension 4,774, R = 1 + 2e-3 - 2.5e-3) whose Ritz radius is 5.2e-2 higher.

**A two-sided screen fails.** A screen that decides "stable" well below the threshold and
"unstable" well above it, and runs the power measurement in between, decided every pass of
members 3, 0 and 1 as the power measurement did with bands of 0.01 below and 0.03 above. Member 5's
pass above makes it wrong once in 13,490 passes, which would change that member's limits. No
band narrower than the overstatement tail (5.2e-2) is safe, and so the screen does not decide
"unstable".

**A one-sided screen keeps every decision.** The screen calls a map stable when its Ritz radius at
60 steps is at most 1 + 2e-3 - delta, and otherwise runs the 4,000-tick measurement:

| delta | Margin over the largest understatement | Wrong decisions | Passes run by power |
| --- | --- | --- | --- |
| 0.010 | 1.3x | 0 | 27.6% |
| 0.015 | 2.0x | 0 | 44.0% |
| 0.020 | 2.7x | 0 | 53.3% |
| 0.030 | 4.0x | 0 | 70.4% |

The Arnoldi run's own cost is 60 applications of the map and two Gram-Schmidt passes against up
to 60 basis vectors, against 4,000 applications. In 68 to 116 passes per member the Arnoldi run breaks
down (a new vector's norm falls below 1e-12): the Krylov space of the start vector is invariant,
and the Ritz values of the steps taken are the eigenvalues of the map on that space. The traces and
the tables above use those values; where the QR iteration does not converge, the power measurement
decides.

Correction (2026-12-11, review of #1172): the power measurement does see modes outside that
space, as rounding seeds them and an unstable one grows over 4,000 steps, so a Ritz estimate
from the invariant space alone can miss an unstable mode the measurement finds. The screen now
goes on past a breakdown from a fixed vector orthogonal to the basis, as ARPACK restarts its
Arnoldi factorization, with a zero below the diagonal of the Hessenberg matrix there. The
matrix is then block upper triangular, its eigenvalues are those of the invariant space and
more, and its largest modulus is at least the traced one, up to rounding. So every pass the restarted screen
calls stable was called stable in the traces, where none was wrong; it can only send more
passes to the measurement.

**At delta 0.015 the stored limits are reproduced bit for bit.** Measuring the CI pack's limits at
the default parameters (`world::block_terms`, `block::limits`) gives the stored limits exactly in
both modes (153 finite limits in the default mode, 1,456 frictionless), as main does. Time for the
limits on the idle host: 90.2 s on main against 4.35 s with the screen in the default mode, and
48.1 s against 6.83 s frictionless. Members 0 to 7 of the P3 ensemble, each measuring its limits
at its drawn parameters (ADR 0596) and run one tick, end with state hashes identical to main's, in
465 s against 1,145 s.

## Recommendation

Screen each radius decision with 60 Arnoldi steps from the measurement's start vector: a Ritz
radius at most 1 + TOLERANCE - 0.015 is stable; anything else, and a QR iteration that does not
converge, goes to the 4,000-tick power measurement unchanged. The criterion P157 and the reference measurement stay as
they are; the step count and band are numerical constants of the measurement, as ITERATIONS and
BISECTIONS are, and are not registered. A full-pack check of the stored limits on the owner's Mac
follows the next full-pack recalibration.

## Negative results

- Shorter power runs (500 to 2,000 ticks): 21 to 33 decisions flip per member.
- A flattened kernel for `Block::step` (#1121): 13% slower than the run-length form.
- A two-sided Arnoldi screen: one wrong "unstable" decision in 13,490 passes (member 5).

## References

- Golub, G. H. and C. F. Van Loan (2013). Matrix Computations, 4th ed. Johns Hopkins University
  Press, 7.5.
- Press, W. H., S. A. Teukolsky, W. T. Vetterling and B. P. Flannery (2007). Numerical Recipes,
  3rd ed. Cambridge University Press, 11.6.
- Saad, Y. (2011). Numerical Methods for Large Eigenvalue Problems, revised ed. SIAM, ch. 6.
- Trefethen, L. N. and M. Embree (2005). Spectra and Pseudospectra. Princeton University Press.
