# Gate item 6: reading the tariff comparison where the adjustment has settled

Date: 2026-12-09. Issue #1093. Feeds RFC 0441 (proposed). Written after the graded run of RFC 0438
and the diagnostic runs at months 264 and 504 recorded in `tests/perf/p3-gate.md`; no rerun has
been made under the rule proposed here.

## Question

Gate item 6 (14.7, RFC 0434, ADRs 0581 to 0585, RFC 0437) reads the frictions-on effect of the
J2 tariff ten years after the edit (P195, ADR 0582) and flags an outcome whose effect neither
holds the reference effect in its 90% CRN interval nor lies within P197 = 12.5% of it with the
signs agreeing (ADR 0584). On the CI pack China manufacturing output is flagged at 2.007 of the
reference (format 12) and 2.112 (format 13, RFC 0438), so the item has no path to a pass (#1093).
The question is whether the horizon of the comparison is the right one for every outcome, on the
evidence, and if not, which horizon is.

## What the runs show

From `tests/perf/p3-gate.md`, sections "#1041" and "RFC 0438", CI pack, K = 8, same seeds:

- The flag is carried by the draw of P39, the wage adjustment speed kappa_w. Members with kappa_w
  below 0.03 a month read 2.5 to 3.4 of the reference on China output at month 144; members above
  0.08 read within 10%. With kappa_w held at its start value 0.1 all five outcomes agree.
- The gap closes with time: the slow members read 1.4 to 1.9 at month 264 and 1.04 to 1.12 at
  month 504; the ensemble mean reads 2.007 [1.445, 2.650], 1.317 [1.133, 1.524] and
  1.043 [1.021, 1.068] at months 144, 264 and 504. At month 504 it agrees by the band.
- The gap's decay is close to geometric. For the ensemble mean, ratio minus one falls from 1.007 to
  0.317 over months 144 to 264 (0.0096 a month) and to 0.043 over months 264 to 504 (0.0083 a
  month). For member 6 (kappa_w 0.018) the rates are 0.0087 and 0.0083 a month: about half its
  kappa_w, since the wage rule's rigidity and the inflation term (P40, P41) slow the closing.
- The trade flow and the US price agree at month 144 (1.007 and 1.010; 1.009 and 1.001 under
  format 13), inside the ten years over which Boehm, Levchenko and Pandalai-Nayar (2023) find
  trade responses reach their long run. Agreement there does not show they have stopped moving;
  the move test at month 144 is not measured (below).
- #1044 found the slow members are the ones the evidence supports: the wage-Phillips estimates
  P39 cites map to 0.01 to 0.05 a month in this rule, and the start value 0.1 sits above them until
  the E2 search sets kappa_w. A waiver or a tighter prior would flag the evidence-based members.
- Member 3 (kappa1 0.398, eta 0.110, #1039) reads 0.658, 1.086 and 2.094 on the mean wage at
  months 144, 264 and 504: one outcome of one member that moves away after the others settle.
  The ensemble mean wage at month 504 under the drifted reference was not recorded.

## What the evidence says about the horizon

- P195's citation is about trade flows. Boehm, Levchenko and Pandalai-Nayar (2023, AER 113(4))
  find trade elasticities converge in 7 to 10 years. That is the horizon of the flow and the price
  outcomes, which agree at ten years here.
- Output, employment and wages of the exposed regions adjust for longer. Dix-Carneiro and Kovak
  (2017, AER 107(10): 2908-46), on Brazil's liberalization with 25 years of matched data: the
  effect of the tariff cuts on regional earnings 20 years after liberalization was three times the
  effect after 10 years, which they attribute to imperfect interregional mobility and slow
  capital adjustment. Autor, Dorn and Hanson (2021, "On the Persistence of the China Shock",
  BPEA 2021(2); NBER w29401): the adverse effects of import competition on manufacturing
  employment in exposed commuting zones are present out to 2019, nearly a decade after the shock
  plateaued in 2010.
- So a model whose output and wages are still moving ten years after a tariff is consistent with
  the evidence, and the static reference equilibrium is the point they move toward, not where they
  are at ten years. Grading output and wages against the static reference at ten years tests the
  speed of adjustment against an instant one; ADR 0584's band was set from the long-run elasticity
  range (P197), a long-run quantity.

## The horizon's cap

The runs start at the data state with the initial drift (ADR 0103, P153): fade(t) = 1 - 2^(-t/h),
h = 7 years, so the drift is 0.70 faded at month 144 and 0.98 at month 504, six half-lives. Past
month 504 (year 42 of the run) the drifted fundamentals the reference is solved at (RFC 0437) are
within 2% of their limit, so a later horizon compares nearly the same world. Month 504 is also the
latest horizon the diagnostics ran. An edit later than month 384 would leave less than ten years
before it, so the cap is month 504 or the ten-year horizon, whichever is later.

At the slowest rate the runs show (0.0083 a month), a gap of 1.0 at month 144 is 0.05 at month 504,
inside P197. At P39's lower edge (0.01 a month, about 0.005 a month of closing by the ratio above,
an estimate) the same gap would be 0.17 at month 504: a member that slow could still be adjusting
at the cap. The rule below grades there and says so, rather than reading further.

## When is the effect settled

A rule fixed before any rerun, on the ensemble mean of each outcome over its reference effect
(the quantity ADR 0584 grades), checked every five years from the ten-year horizon (months 144,
204, ..., 504 for J2), each checkpoint with its own reference at the drifted fundamentals
(RFC 0437). The ten-year checkpoint's predecessor is five years before it (month 84 for J2),
read for this test only:

- settled at checkpoint t when, for every outcome, the ratio moved by at most a quarter of P197
  (0.03125) since the previous checkpoint, and its distance from each band edge (1 - P197 and
  1 + P197) is at least 1.54 times that move, above the move still to come through the cap at the
  slowest decay; a ratio that did not move settles even on an edge, which ADR 0584's band includes.

Why a quarter of the band: if the ratio converges geometrically with five-year factor q, the move
still to come after a five-year move d is d q / (1 - q). At the slowest decay the runs show
(0.0083 a month, q = 0.61) that is 1.541 d compounded monthly and 1.549 d continuously; through
the cap at month 504, where at most six five-year steps remain after month 144, it is at most
q (1 - q^6) / (1 - q), 1.465 d to 1.471 d. So d at most 0.031 leaves at most 0.046 to come by the
cap (0.048 with no cap), under half the band, and the margin of 1.54 d covers it. That bound alone does not keep the verdict: a ratio within 0.048 of a band edge can
still cross it (CodeRabbit's example on #1125: 1.0895, 1.12, 1.1386, converging to about 1.168,
passes the move test at 1.12 and then leaves the band). The margin condition reads such an outcome
on to the next checkpoint, so under geometric convergence at or above the slowest decay the band
verdict at a settled checkpoint is the verdict at the cap. Two limits remain: a decay slower than
any member shows, and ADR 0584's interval test, whose interval moves and narrows with the mean and
has no bound here.

Applied to the recorded means (an estimate from three points, decay interpolated at 0.0083 a
month after month 264): China output's ratio moves 0.69 over months 144 to 264, about 0.05 from
month 384 to 444 and 0.03 from month 444 to 504, so the rule would read it at month 504. The flow
and the price read 1.00 and 1.12 at month 48 and 1.007 and 1.010 at month 144; their ratios at
month 84 were not recorded, so whether they pass the move test at month 144 is not measured.

## Options

1. Keep month 144 (status quo): item 6 stays failed on the evidence-based members; P39's evidence
   and the gate disagree for as long as the E2 search sets kappa_w where the evidence puts it.
2. A waiver for China output: reserved to Antonio (#1093). It leaves a permanent flag that grows
   once E2 sets kappa_w at 0.01 to 0.05.
3. A later fixed horizon (month 504): grades the long run the reference represents; every run pays
   the full 504 months, and a fast-settling outcome is read decades after it settled.
4. The settled horizon capped at month 504, the ten-year figure still reported: grades each
   comparison where its adjustment has settled, says how long that took, and costs months only
   where the adjustment needs them. The UI says "still adjusting" for an outcome that does not
   agree at ten years but agrees where settled, and flags one that does not agree there.

Option 4 is the one the evidence supports: it keeps the ten-year reading Boehm et al. justify on
record, grades the long run against the long-run reference with the long-run band, and treats the
slow adjustment Dix-Carneiro and Kovak and Autor, Dorn and Hanson measure as adjustment, not as a
miss.

## Cost

The comparison runs each member's baseline and branch to the checkpoint where it settles, up to
month 504: 3.5 times the ticks of month 144 at the cap, plus two reference solves per checkpoint
(nine at most: the two-year reading, month 48 for J2's edit at month 24, and months 84 to 504). The graded run took 3,518 s on the CI pack at format 13 (most of it the limits
measurement, reduced by #1121); on the full pack a reference pair took 1,388 s on the Mac (#1037).
It stays a nightly and Mac run.

## Not settled here

- Whether the rerun passes: the month-504 figures above are from format 12 diagnostics; RFC 0438
  moved the month-144 figures, and member 3's mean wage grows after month 264 (#1039).
- Whether P39's prior or the E2 search changes kappa_w (#1044, E2).
