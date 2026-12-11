# RFC 0441. Grading the tariff comparison where its adjustment has settled

Status: accepted
Date: 2026-12-09, accepted 2026-12-10
Design sections: 14.7, 17
Release: 1.0, P3
Research: [Gate item 6: reading the tariff comparison where the adjustment has settled](../docs/research/c4-settled-horizon-2026-12-09.md)

## Summary

Gate item 6 grades the J2 tariff's frictions-on effect against the reference ten years after the
edit (ADR 0582, P195) by ADR 0584's test. On the CI pack China manufacturing output is flagged at
about twice the reference, carried by the slow kappa_w draws that the evidence supports (#1041,
#1044), and the gap closes with time: the ensemble reads 2.007, 1.317 and 1.043 of the reference
at months 144, 264 and 504. P195's citation (Boehm, Levchenko and Pandalai-Nayar 2023) is about
trade elasticities, which agree at ten years here; regional output and earnings adjust for longer
(Dix-Carneiro and Kovak 2017: the earnings effect at 20 years three times the effect at 10;
Autor, Dorn and Hanson 2021: employment effects present nearly a decade after the China shock
plateaued). This RFC grades the comparison at the first five-yearly checkpoint where every
outcome's ratio to the reference has settled, capped at year 42 of the run, keeps the ten-year
figure on record, and has the UI say "still adjusting" where only the ten-year figure misses.
ADR 0584's test, P196 and P197 are unchanged. Written after the diagnostic runs at months 264 and
504 and before any rerun under it (#1093). Not a waiver.

## Decisions

### D1. At which horizon is gate item 6 graded?

Options:

- A. Ten years after the edit (ADR 0582, P195), as now: China output stays flagged on the members
  whose kappa_w the evidence supports; no path to a pass but a waiver (#1093).
- B. A fixed later horizon, month 504: grades the long run the reference represents; every member
  runs 504 months, and outcomes that settled at ten years are read decades later.
- C. The settled horizon: the first checkpoint, every five years from the ten-year horizon, at
  which every outcome's ensemble mean effect over its reference effect has settled (D2), capped at
  month 504 (year 42 of the run) or the ten-year horizon if later. ADR 0584's test applies there.
  The ten-year figure and the two-year short run (ADR 0582; month 48 for J2's edit at month 24)
  are still computed and reported, with no criterion. A branch with several edits beyond its
  baseline counts every horizon from its last edit, the latest the reference's equilibrium
  includes; a branch with no edit beyond its baseline counts from its fork tick (spec 14).
- D. A horizon per outcome: flow and price at ten years, output and wage at the settled horizon.

Recommendation: C, because the reference is a long-run equilibrium and P197 a long-run band, the
evidence puts the adjustment of output and wages past ten years, and the cap is where the initial
drift (ADR 0103, h = 7 years) is six half-lives faded, so the reference at the drifted
fundamentals (ADR 0594) barely moves past it. D grades two worlds against one reference; B pays
the cap where the adjustment does not need it.

Decision: C, accepted by Antonio ("Accept RFC 0441"), 2026-12-10.
Row: ADR 0606

### D2. When is the effect settled?

Options:

- A. When, for every outcome, the ratio of the ensemble mean paired effect to the reference effect
  moved by at most P197 / 4 (0.03125) since the previous checkpoint, and lies at least 1.54 times
  that move from each band edge (1 - P197, 1 + P197), so a ratio that did not move settles even on
  an edge, which ADR 0584's band includes; each checkpoint has its own reference
  at the drifted fundamentals (RFC 0437), and the ten-year checkpoint's predecessor is five years
  before it (month 84 for J2), read for this test only. An outcome whose reference effect is zero
  at the checkpoint or its predecessor has no ratio: it reads ADR 0584's verdict, which for a zero
  reference is whether the simulated interval contains zero, and counts as settled when that
  verdict is the same at both. A reference effect near zero keeps the ratio test, so its outcome
  may not settle and is then graded at the cap and marked unsettled.
- B. The same test on the simulated effect alone, relative to itself, with the reference solved
  only at the graded checkpoint.
- C. When ADR 0584's test gives the same verdict at two consecutive checkpoints.

Recommendation: A, because it measures the quantity graded; under geometric convergence at the
slowest decay the runs show (0.0083 a month, five-year factor 0.61) a five-year move of P197 / 4
leaves about 1.54 to 1.55 times that move to come in all (monthly or continuous compounding) and
at most 1.47 times it through the cap, where at most six five-year steps remain (0.046), and the margin keeps a ratio that close to a
band edge reading on, so the band verdict at a settled checkpoint is the one at the cap. It does
not bound a decay slower than the runs show, or ADR 0584's interval test, whose interval moves
with the mean. B calls an effect settled while its reference still moves with the drift; C can stop on
two failing checkpoints while the gap is still closing.

Decision: A, accepted by Antonio ("Accept RFC 0441"), 2026-12-10.
Row: ADR 0607

### D3. What is reported and shown?

Options:

- A. The graded verdict and horizon only.
- B. The two-year and ten-year ratios with no criterion, the graded horizon, each outcome's ratio
  and verdict there, and whether the cap was reached unsettled. The UI flags an outcome that does
  not agree at the graded horizon; one that agrees there but not at ten years shows
  "still adjusting" at the ten-year mark. A comparison that reaches the cap unsettled is graded at
  the cap and says so.

Recommendation: B, because the ten-year figure is the horizon the trade evidence fixes and the
user should see how long the adjustment takes, not only where it ends.

Decision: B, accepted by Antonio ("Accept RFC 0441"), 2026-12-10.
Row: ADR 0608

## Spec changes

Made in the PR that took the rows (14.7 and 17, parameters P200 to P203); the gate record and the
test follow in the implementation (#1093):

- 14.7, Equilibrium comparison: the horizon sentence (ADR 0582) becomes the settled horizon with
  its checkpoints, settledness test and cap; the ten-year and two-year effects reported with no
  criterion, every horizon counted from the branch's last edit; the UI's "still adjusting" state beside ADR 0584's flag.
- 17: P195 kept as the ten-year horizon, now reported; new parameters for the checkpoint spacing
  (60 months), the settledness tolerance (P197 / 4) and the cap (month 504).
- `tests/perf/p3-gate.md` and the `p3_reference_ci` test: run to the settled horizon, print every
  checkpoint.

## Tests

- `p3_reference_ci` on the CI pack, K = 8, same seeds, rerun once the rows land; the gate record
  states the horizon reached and every checkpoint.
- A unit test of the settledness rule on synthetic paths: geometric decay settles at the expected
  checkpoint, a path still moving at month 504 is graded at the cap and marked unsettled, a
  constant ratio exactly on a band edge (1.125 at both checkpoints) settles, and a zero reference
  effect settles when its interval verdict is the same at both checkpoints.

## Consequences

- Gate item 6 is graded at the CI pack's settled horizon; whether it then passes is not known
  (the month-504 figures predate RFC 0438, and member 3's mean wage grows after month 264, #1039).
- `ceteris explain --reference` (#1028) reads the comparison at the run's last tick (its `--ticks`) today; under C it also reads the
  graded horizon, counted from the branch's last edit, and prints the ten-year figure beside it; an outcome with a zero reference effect,
  as when the branch and baseline are the same run, prints no ratio and its interval verdict.
- The comparison costs up to 3.5 times the ticks of month 144 and up to nine reference pairs (the two-year reading, and months 84 to 504 for J2); it
  stays a nightly and Mac run.
