# The tariff experiment against the reference equilibrium: what to compare, when, and the pass criterion

Date: 2026-12-06. Issue: #1020 (P3 gate item 6, #171; `specs/p3/PLAN.md` C4 and J2). Main 2b3d031.
Stage: Right. No run was made before this study: every number below is fixed in advance.

## Question

Design 14.7 asks that a tariff branch be compared with the dynamic hat-algebra reference solved
from the same initial data, and that the UI flag the gap where the two diverge. #1020 asks for the
comparison on the J2 experiment (US +25 points on manufactured imports from China at month 24) and
for its pass criterion in an RFC before any run. Four questions: which outcomes, at which horizon,
what counts as agreement, and what to do where the reference's labour closure binds.

## What exists

- `ceteris explain --reference` (`ceteris-cli`, `reference_gap`) solves the baseline's and the
  branch's tariff logs in `ceteris-reference` from one `ceteris export` and prints, for the two
  ensemble outcomes (world price index, mean wage), the reference's long-run effect, the simulated
  effect at the run's last tick and their difference. It has no outcome in real terms, no
  criterion and no flag, and the J2 outcomes are not among its outcomes.
- `p3_gate_ci` (gate items 1 to 3) declares four J2 outcomes: US and China manufacturing output at
  tick-0 prices, the China to US manufactured flow over the 12-tick window at origin prices, and
  the population-weighted mean log US manufactured buyer price. All are nominal.
- The reference has every quantity they need: `supply`, `consumer_price` (q_d, tariff included),
  `flows_by_country_pair_good` (origin value), and `price_index`, normalised to 1 with the weights
  `EconWorld::price_index_weights` uses, so V1 deflates run and reference alike.
- The benchmark harness (ADRs 0200, 0207) runs a calibrated pack frictionless from its steady
  state under a `tariff IMPORTER EXPORTER GROUP ADD` shock, to the V1 horizon, with a
  last-50-ticks price drift check.
- The reference's floor closure (RFC 0428, ADRs 0566 to 0568) and the agent model's matching floor
  (#996; frictions on, RFC 0429) are merged, so #993's missing equilibrium is closed: the
  reference solves border x3 to x10 on the CI pack, and a 25-point tariff on one pair is a much
  smaller shock.

## Evidence on horizon and tolerance

- **How long the long run takes.** Boehm, Levchenko and Pandalai-Nayar (2023, AER 113(4),
  861-905; NBER w27064): the tariff-exclusive trade elasticity is about -0.76 in the year after a
  tariff change and -1.75 to -2.25 in the long run, and "it takes 7-10 years to converge to the
  long run". Caliendo, Dvorkin and Parro (2019, Econometrica 87(3)) give no settling time; their
  working paper reports the China shock's manufacturing employment effect "after 10 years". J2's
  horizon, month 48, is two years after the edit: by this evidence the trade response there is
  roughly 0.34 to 0.43 of its long-run size (0.76 over 1.75 to 2.25, at one year), so a gap at
  month 48 is expected and is not a defect. The long-run reading needs 10 years after the edit.
- **What the evidence cannot tell apart.** The long-run elasticity's published range, -1.75 to
  -2.25, is 12.5% either side of its midpoint. A long-run gap between the agent model and the
  reference smaller than that is inside the spread of the estimate either would be judged against.
- **Tolerances the project already uses.** V1 (ADR 0022, `p2_acceptance`): the frictionless run
  reaches the reference within 1% on levels (prices and wages over the world index, flows). The
  toy zoo (`zoo_statics.rs`, #474): an agent comparative static graded against its closed form to
  2% at a 1% shock and 10% at a 10% shock, the first-order miss growing with the shock. Neither is
  a tolerance on the effect of a 25-point tariff on one pair with frictions on.
- **Convergence of the frictions-on model to the reference root.** #997 (RFC 0429): on the P2
  fixture with one province's A cut to a fifth, the frictions-on run reaches the reference root to
  1.28e-5 at 1,200 ticks and 9.8e-9 at 2,400. So by construction the model's rest points are the
  reference's equilibria, with frictions on as well as off; a long-run gap is either incomplete
  adjustment, a different rest point (hysteresis: floors, inventories, the money anchor), or a
  defect, and the channel shutdown of 14.7 is the tool that tells them apart.

## Options

### Outcomes

1. The two ensemble outcomes only (world price index, mean wage): what `reference_gap` prints;
   nominal, and blind to the trade response the experiment is about.
2. The four J2 outcomes as declared: nominal, so a move of the agent model's price level (the
   reference's index is 1 by normalisation) reads as an effect.
3. The four J2 outcomes deflated by the world price index of the same state (V1's normalisation):
   output as supply at the base prices over the base index, the flow at origin prices over the
   index, the price as ln(q / I). Comparable in both models, and the same quantities the gate
   already reports in nominal terms. Plus the two ensemble outcomes, the wage over the index.

### Horizon

1. Month 48 (J2's horizon): two years after the edit, before the long run by the evidence above.
2. Month 24 + 120: ten years after the edit, the upper end of Boehm et al.'s 7 to 10 years.
3. Run until the paired effect stops moving: a stopping rule chosen during the run.

### Criterion

1. The reference effect inside the 90% CRN interval of the simulated mean paired effect: a
   coverage test, but at K = 8 the interval is a sampling statement about the agent model alone
   (its width on the price outcome was 0.09 of the mean at month 48), so any non-zero long-run
   difference fails, however small against the evidence.
2. A relative band only: |simulated - reference| <= b |reference|, with b from the evidence.
3. Sign agreement and the band of 2, or the reference effect inside the interval of 1, whichever is
   wider: the band carries the evidence's own resolution, the interval covers outcomes whose
   reference effect is near zero, where a relative band is too tight to be met by noise.
4. Two checks with different jobs: a nesting check, frictionless from the calibrated steady state,
   graded as the toy zoo grades a large shock (10%), which tests the comparison and the model's
   statics; and the gate's check, frictions on, at ten years, by 3 with b = 0.125.

### Labour closure

1. Exclude provinces where the reference's floor binds (#1020's fallback).
2. Keep them: both models now take the same floor, so a province at the floor is a valid cell of
   both equilibria; report the number at the floor in each reference equilibrium, and fail the
   comparison if the reference does not solve.

## Recommendation

Outcomes 3, horizon 2 (with month 48 reported beside it, with no criterion, as the short run),
criterion 4, closure 2. The deflated outcomes are the only ones both models measure in the same
units; ten years is where the evidence puts the long run; criterion 4 separates a defect (the
frictionless check, which should hold whatever the frictions do) from economics (the frictions-on
gap, flagged in the UI when criterion 3 fails and attributed by channel shutdown); and with both
models on the same floor nothing needs excluding.

The 0.125 band is Boehm et al.'s long-run range over its midpoint; the 10% nesting band is the toy
zoo's large-shock tolerance. Neither was chosen after seeing a result: none has been computed.

## Not measured

The runs. They follow the RFC: the frictionless check and the K = 8 comparison on the CI pack in
`scripts/pack-ci.sh` (report-only, as gate items 1 to 3), the full pack at K = 32 owner-side.
