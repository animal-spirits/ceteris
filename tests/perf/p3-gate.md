# P3 gate report (specs/p3/PLAN.md, Branch J)

**Passed by Antonio on 25 December 2026** (#171), with two known limits:

1. ~~Payouts to owners (`distribute`) at 45 goods at 1.26 times their baseline against a limit of
   1.2 (item 5).~~ Cleared on 26 December 2026: 1.16 after #1851, below.
2. Ten years after the tariff, China's manufacturing output effect is 27% larger than the
   reference's (ratio 1.272). It agrees at the graded horizon, 42 years into the run (1.023), and
   that run reached its 504-month cap without settling (item 6).

The figures behind the verdict are in the section after next. Later sections are the earlier runs.

## Full pack, item 5's speed limits after #1851 (Mac, 26 December 2026, #1832)

`mac-p3-payouts.sh` at 8015a091, same Mac and pack as below, load 1.7 to 2.0 at each start. All 27
comparisons and all seven budgets are within. A default run and the tariff branch (seed 0, 60 months)
end in the same state hash with the same outcomes as at f8538b1b, the commit before #1851. The hash is
also 5dcf87a2's. Flatness and the thread check did not run again.

One thread, baseline to measured, ms, limit 1.2:

| System | 10 goods | 20 goods | 45 goods |
|---|---|---|---|
| deliver | 30.54 to 27.26, 0.89 | 68.09 to 63.72, 0.94 | 203.19 to 186.57, 0.92 |
| labour | 31.20 to 23.79, 0.76 | 74.50 to 49.02, 0.66 | 307.50 to 117.33, 0.38 |
| produce | 15.28 to 12.48, 0.82 | 40.84 to 33.78, 0.83 | 191.23 to 129.73, 0.68 |
| consume | 11.66 to 10.86, 0.93 | 24.38 to 24.82, 1.02 | 75.86 to 82.92, 1.09 |
| source | 9.61 to 9.50, 0.99 | 20.29 to 20.21, 1.00 | 53.86 to 52.66, 0.98 |
| clear | 1.96 to 2.12, 1.08 | 8.83 to 8.88, 1.01 | 45.53 to 47.32, 1.04 |
| dispatch | 68.89 to 71.22, 1.03 | 142.32 to 136.39, 0.96 | 414.90 to 394.66, 0.95 |
| reprice | 0.31 to 0.27, 0.88 | 0.57 to 0.48, 0.84 | 1.24 to 1.01, 0.81 |
| distribute | 1.11 to 0.94, 0.85 | 1.40 to 1.41, 1.01 | 2.01 to 2.33, 1.16 |

Budgets, 14 threads, ms: tick at 45 goods 152.26 of 160, tick on the pack 32.14 of 35, consume 1.46 of
10, labour and produce 4.90 of 12, deliver, source and dispatch 20.00 of 30, `source_dispatch_parallel`
7.59 of 8, `clear_reprice` 0.22 of 2.

## Full pack, the runs behind the verdict (Mac, 25 December 2026, #171)

Mac (14 cores). Pack: flagship run `run-20261219T150318Z`, calibration `d655fa0b475462fb`. Items 1 to
3, 6 and the 100 years ran on main b85b0413 (#1810). The speed limits, flatness and the thread check
ran again on 5dcf87a2, after the speed fixes #1833 and #1835. A default run and the tariff branch
(seed 0, 60 months) end in the same state hash with the same outcomes at both commits, so the
b85b0413 results hold at 5dcf87a2.

| Check | Threshold | Result | Verdict |
|---|---|---|---|
| Item 1, null intervention | parent's hash at month 48, at 1, 3 and 14 threads | identical, members 0 and 1 | pass |
| Item 2, year relabel | same run and state hash | identical | pass |
| Item 3, tariff, K = 32 | CRN interval narrower on every declared outcome | narrower on all four | pass |
| Item 4, flatness, 1 thread | median CPU per tick, years 96 to 100 within 25% of years 1 to 5 | 160.83 then 161.67 ms, ratio 1.005 (`flatness.md`) | pass |
| Item 4, decade row counts | within each table's bound | ledger accounts 56,170 every decade, snapshots one a year | pass |
| Item 5, 100 years | 1,200 ticks, no violation | none, world price index 0.943 | pass |
| Item 5, budgets (19.2) | below | all seven within | pass |
| Item 5, 20% gate per system | 1.2 times the baseline | 26 of 27 within, `distribute` at 45 goods 1.26 | passed with a known limit, cleared by #1851 |
| V0, 1 against 8 threads | same hashes, 120 ticks | 11 of 11 | pass |
| Item 6, against the reference, K = 32 | ADRs 0584, 0606 | all five outcomes agree at month 504, cap reached unsettled | pass |

Item 3, seeds 0 to 31 (baseline, CRN) and 32 to 63 (independent):

| Outcome | CRN mean | CRN width | Independent mean | Independent width | Ratio |
|---|---|---|---|---|---|
| US manufacturing output | 2.850e8 | 2.979e8 | 2.751e8 | 1.144e9 | 0.26 |
| China manufacturing output | -1.419e8 | 2.120e8 | -3.012e8 | 3.983e8 | 0.53 |
| China to US manufactured flow | -1.1908e9 | 3.167e6 | -1.1916e9 | 6.890e6 | 0.46 |
| US manufactured price index | 4.554e-3 | 4.287e-4 | 4.845e-3 | 1.072e-3 | 0.40 |

Item 6, ratio of the simulated mean effect to the reference's, pass range 0.875 to 1.125 at the
graded horizon (`P3_GATE_K=32`, 4,169 s, #1702):

| Outcome | Month 504, graded | Month 144, ten years, not graded |
|---|---|---|
| US manufacturing output | 1.0185 | 1.5838 |
| China manufacturing output | 1.0227 | 1.2716, does not agree |
| China to US manufactured flow | 0.9998 | 0.9985 |
| US manufactured price | 0.9988 | 0.9879 |
| Mean wage | 0.9770 | 0.8817 |

China's output agrees at every month read from 204 on. The reference solves at all nine months with
no province at a wage floor, and the frictionless check misses by less than 0.00005 on every outcome.

Item 5, budgets, 14 threads, load 1.8 to 1.9 at each start:

| Line | Budget, ms | b85b0413 | 5dcf87a2 |
|---|---|---|---|
| Tick at 45 goods | 160 | 221.16 | 154.56 |
| Tick on the pack | 35 | 38.51 | 32.35 |
| consume | 10 | 1.49 | 1.46 |
| labour and produce | 12 | 6.22 | 4.94 |
| deliver, source and dispatch | 30 | 23.60 | 20.04 |
| `source_dispatch_parallel` | 8 | 8.47 | 7.70 |
| `clear_reprice` | 2 | 0.37 | 0.27 |

Item 5, the 20% gate at 5dcf87a2, one thread, baseline to measured, ms. The baselines are 342847b's
rows in `history.csv` and labour's of a182def (ADRs 0601 to 0605):

| System | 10 goods | 20 goods | 45 goods |
|---|---|---|---|
| deliver | 30.54 to 27.47, 0.90 | 68.09 to 62.73, 0.92 | 203.19 to 180.80, 0.89 |
| labour | 31.20 to 24.03, 0.77 | 74.50 to 49.22, 0.66 | 307.50 to 118.23, 0.38 |
| produce | 15.28 to 12.66, 0.83 | 40.84 to 34.17, 0.84 | 191.23 to 130.20, 0.68 |
| consume | 11.66 to 10.89, 0.93 | 24.38 to 24.84, 1.02 | 75.86 to 80.41, 1.06 |
| source | 9.61 to 9.52, 0.99 | 20.29 to 19.81, 0.98 | 53.86 to 52.49, 0.97 |
| clear | 1.96 to 2.35, 1.20 | 8.83 to 9.38, 1.06 | 45.53 to 49.20, 1.08 |
| dispatch | 68.89 to 73.50, 1.07 | 142.32 to 141.34, 0.99 | 414.90 to 398.09, 0.96 |
| reprice | 0.31 to 0.28, 0.90 | 0.57 to 0.49, 0.86 | 1.24 to 1.01, 0.81 |
| distribute | 1.11 to 1.05, 0.95 | 1.40 to 1.57, 1.12 | 2.01 to 2.52, **1.26** |

`clear` at 10 goods is within before rounding (1.199). Peak memory of the flatness run is 3.1 GB.
The bench rows are in `~/ceteris-logs/p3-speed/history.csv` on the Mac, not in the committed history.

## CI pack (gate items 1 to 3)

Run 2026-11-30 on main 46e53b4 with the `p3_gate_ci` test of this report's PR, Linux cloud host
(4 threads). Pack: `tests/fixtures/pack-ci` (31 countries and ROW), calibrated by
`ceteris calibrate --no-epsilon-fit` as `scripts/pack-ci.sh` does (2 min 7 s from an empty fit
cache). Test: `crates/ceteris-calibrate/tests/p3_gate_ci.rs`, 87 s for all three items. The
`pack-ci` job runs it on every PR it triggers, report-only.

1. **Null intervention.** A branch that sets the US tariff on Chinese manufactures to the value
   it has, at month 24, reproduces the parent's state hash at month 48 for members 0 and 1, at
   1, 3 and 4 threads. Pass.
2. **Year relabel.** The pack with its manifest year 2000 relabelled 2100, under a scenario with
   `start_year` 2100, gives the run hash and the month-48 state hash of the 2000 pack. Pass.
3. **Tariff experiment, CRN against independent seeds.** US +25 points on manufactured imports
   from China (tariff group 1) at month 24, horizon month 48, K = 8 per arm: baseline and CRN
   branch on seeds 0 to 7, the independent branch on seeds 8 to 15. 90% percentile bootstrap of
   the mean paired difference (1000 resamples, seed 7). Pass on every declared outcome:

| Outcome | CRN mean | CRN width | Independent mean | Independent width | Ratio |
|---|---|---|---|---|---|
| US manufacturing output (supply at tick-0 prices) | -3.40e8 | 2.45e8 | -1.57e9 | 1.53e9 | 0.16 |
| China manufacturing output | -6.0e7 | 6.05e8 | 2.90e8 | 9.36e8 | 0.65 |
| China to US manufactured flow (12-tick window, origin prices) | -2.153e9 | 2.02e7 | -2.148e9 | 4.47e7 | 0.45 |
| US manufactured price index (population-weighted mean log) | 6.78e-3 | 6.01e-4 | 1.44e-2 | 2.97e-2 | 0.02 |

China's output effect is not sign-robust at K = 8 under either design (its CRN interval spans 0);
the gate asks for narrower intervals, not a signed effect.

No CI-pack golden: the CI job calibrates the pack from the code under test, so its run hashes move
with any change to calibration, and a golden move must be a reviewed event. The fixture golden
(`tests/golden/p3-workbench.txt`, fork, tariff edit, edit by query, 4 members) is the golden
scenario of J1. Month-48 state hashes of this run, for the record: member 0
`87009d730169e726195dc8de61f612a13c4cc8b63c5894eca54821d730a1e909`, member 1
`28e002fc2e6a604f7c5019e9178e6e9a8211921657a64f930f5314426ee1afb0`.

## CI pack, gate item 6: the tariff experiment against the reference (C4)

Run 2026-12-06 on main 9f2cb85 with the `p3_reference_ci` test of #1020's PR, Linux cloud host
(4 threads), on the CI pack calibrated at 0ae2aa4 as `scripts/pack-ci.sh` does. Criteria fixed by
RFC 0434 before the first run (ADRs 0581 to 0585). The reference is solved at the calibration's
own point, border friction and distance cost (`write::read_reference` of the pack's data state);
both reference equilibria have 21 provinces at the wage floor.

Nesting check (ADR 0583), frictionless from the steady state, 1,200 ticks, effect within 10% of
the reference's: **pass**. Largest |d ln p| over the last 50 ticks 5.8e-11 (baseline), 6.8e-8
(branch).

| Outcome (over the world price index) | Simulated effect | Reference effect | Relative miss |
|---|---|---|---|
| US manufacturing output | +1.3930e8 | +1.3929e8 | 0.0000 |
| China manufacturing output | -3.3261e8 | -3.3256e8 | -0.0001 |
| China to US manufactured flow | -2.3557e9 | -2.3557e9 | 0.0000 |
| US manufactured price (mean ln q/I) | +5.1304e-3 | +5.1305e-3 | 0.0000 |
| Mean wage | -0.62289 | -0.62362 | +0.0012 |

Frictions on, K = 8 under CRN (seeds 0 to 7, 90% bootstrap of the mean paired effect, seed 7),
the long run ten years after the edit (month 144, ADR 0582) graded by ADR 0584: **4 of 5 agree,
the mean wage is flagged**, so gate item 6 fails on the CI pack. Month 48 is the short run,
reported with no criterion.

| Outcome | Month 48 / reference | Month 144 interval | Month 144 / reference | Gap | Agrees |
|---|---|---|---|---|---|
| US manufacturing output | 3.14 | [+1.18e8, +1.29e8] | 0.884 | -0.116 | yes (band) |
| China manufacturing output | 2.59 | [-4.11e8, -2.24e8] | 0.937 | +0.063 | yes (interval) |
| China to US manufactured flow | 0.95 | [-2.139e9, -2.126e9] | 0.905 | +0.095 | yes (band) |
| US manufactured price | 1.09 | [+4.841e-3, +4.860e-3] | 0.945 | -0.055 | yes (band) |
| Mean wage | 0.81 | [-0.416, -0.351] | 0.620 | +0.380 | no: flagged |

Diagnostic runs past the RFC's horizon (months 264 and 504, not graded) show the gap does not
close: China's output falls to 0.49 and 0.35 of the reference effect, the flow to 0.87 and 0.86,
the wage stays at 0.52 and 0.60. The frictionless check rules out a defect of the comparison or of
the model's statics; the frictions-on dynamics settle elsewhere. Attribution by channel shutdown
(14.7) is #1030. `scripts/pack-ci.sh` runs this test in the nightly (about 7 minutes here); the
PR job already runs near its 45-minute limit.

### Attribution of the mean-wage gap (#1030)

Run 2026-12-06 on main 1d7189f, CI pack recalibrated at format 12 on that commit, Linux cloud host,
with a scratch copy of the month-144 comparison that shuts one channel per run (K = 8, same
seeds, same reference; scratch code not merged). The base run reproduces the table above exactly.
Ratio of the simulated mean effect to the reference effect:

| Run | US output | China output | Flow | US price | Mean wage |
|---|---|---|---|---|---|
| As graded (drift on, prior draws) | 0.884 | 0.937 | 0.905 | 0.945 | 0.620 |
| Wage floor off (z = 0) | 0.883 | 0.937 | 0.905 | 0.945 | 0.618 |
| Write-off off (M infinite) | 0.884 | 0.937 | 0.905 | 0.945 | 0.619 |
| Default parameters, no draws | 0.635 | 0.447 | 0.912 | 0.952 | 0.634 |
| No draws, delta_w 0, eta 1 | 0.712 | 0.539 | 0.913 | 0.950 | 0.644 |
| No draws, frictionless | 0.776 | 0.524 | 0.913 | 0.941 | 0.718 |
| Initial drift off (S23), draws | 0.881 | 1.419 | 1.000 | 0.998 | 0.847 |
| Drift off, no draws | 0.744 | 1.002 | 1.000 | 1.005 | 1.003 |
| Drift off, no draws, frictionless | 0.873 | 1.015 | 1.000 | 0.993 | 1.050 |
| Drift off, no draws, month 504 | 0.994 | 1.001 | 1.000 | 1.000 | 0.995 |
| Drift off, no draws, frictionless, month 504 | 1.001 | 1.000 | 1.000 | 1.000 | 0.999 |
| Drift off, draws, month 264 | 0.747 | 1.118 | 1.000 | 1.002 | 0.763 |

The price anchor is off by default and storage is off on the pack with kappa2 0, so neither
carries anything here. Transfers off is refused at a calibrated start (structural).

Attribution:

1. The initial drift (S23, ADR 0103) carries most of the gap. The model runs with each
   country's A and F growing and fading from the first tick, and the reference is the static
   equilibrium at the data state: the comparison sets a growing world's effect against an
   economy with no growth. With drift off and the default parameters, the frictions-on model
   reaches the reference root: every outcome within 0.6% at month 504 (as #997 found on the P2
   fixture), and at month 144 all but US manufacturing output within 0.5%.
2. US manufacturing output adjusts slowly: 0.744 at month 144 with drift off and no draws (0.873
   frictionless), 0.994 at month 504.
3. The prior draws (P39 kappa_w, P41 eta, P03a, P03d) set the adjustment speed of each member.
   With drift off at month 264 the members with kappa_w 0.018 to 0.027 sit at a wage ratio of
   0.78 to 0.83; one member (kappa1 0.398, gain share 0.310, kappa_w 0.081, eta 0.110) has the US
   output and wage effects of the opposite sign (-0.26 and -0.18 of the reference).
4. The wage floor, the write-off and the wage rule's rigidity are not the cause.

No model defect is shown for the drift channel: it is a mismatch between the experiment and the
reference. Whether the comparison should hold the drift off, or solve the reference at the
drifted fundamentals, changes the experiment registered by RFC 0434 and goes through an RFC
(#1038). The reversed member is #1039. The pass criterion (ADR 0584, P197) is unchanged and gate
item 6 stays failed on the CI pack.

### Against the reference at the drifted fundamentals (RFC 0437, #1038)

Run 2026-12-06 with the `p3_reference_ci` test of #1038's code PR, on main 3be19b1 plus that PR,
the CI pack calibrated at format 12 on 1d7189f (same code as main for the pack), Linux cloud host.
RFC 0437 solves both reference equilibria at the drifted fundamentals of the tick read (ADRs 0594,
0595), after the runs above; ADR 0584, P195 and P197 are unchanged. The nesting check is unchanged
(its harness runs drift off): **pass**, the same figures as above. The reference has 26 provinces
at the floor at month 48 and 29 at month 144, baseline and branch alike.

Frictions on, K = 8, same seeds: **4 of 5 agree, China manufacturing output is flagged**, so gate
item 6 still fails on the CI pack.

| Outcome | Month 48 / reference | Month 144 interval | Month 144 / reference | Gap | Agrees |
|---|---|---|---|---|---|
| US manufacturing output | 3.25 | [+1.178e8, +1.292e8] | 0.949 | -0.051 | yes (interval) |
| China manufacturing output | 3.61 | [-4.11e8, -2.24e8] | 2.007 | -1.007 | no: flagged |
| China to US manufactured flow | 1.00 | [-2.139e9, -2.126e9] | 1.007 | -0.008 | yes (band) |
| US manufactured price | 1.12 | [+4.841e-3, +4.860e-3] | 1.010 | +0.010 | yes (band) |
| Mean wage | 1.04 | [-0.416, -0.351] | 1.008 | -0.008 | yes (interval) |

The simulated effects are the ones above; the reference moved. The mean wage now agrees; China
output's reference effect is half the static one (-1.55e8 against -3.33e8), and the simulated
effect is twice it. Without the prior draws China output reads 0.958 (study, #1038), so the draws
carry this gap: #1041.

### Attribution of the China output gap (#1041)

Run 2026-12-06 on main 172c8e4 (RFC 0437 merged), the same CI pack, with a scratch copy of the
comparison that prints each member's effect over the drifted reference and draws one prior at a
time (scratch code not merged). The base run reproduces the table above exactly. Ratio of each
member's effect to the reference effect on China manufacturing output, and the graded result:

| Member | kappa_w | Month 144 | Month 264 | Month 504 |
|---|---|---|---|---|
| 6 | 0.018 | 3.446 | 1.863 | 1.119 |
| 4 | 0.021 | 3.139 | 1.650 | 1.083 |
| 2 | 0.022 | 2.881 | 1.566 | 1.040 |
| 0 | 0.027 | 2.541 | 1.382 | 1.061 |
| 3 | 0.081 | 0.954 | 1.014 | 1.020 |
| 1 | 0.082 | 1.007 | 1.023 | 1.007 |
| 5 | 0.098 | 1.088 | 1.019 | 1.009 |
| 7 | 0.134 | 1.002 | 1.018 | 1.008 |
| Ensemble mean (interval) | | 2.007 [1.445, 2.650] | 1.317 [1.133, 1.524] | 1.043 [1.021, 1.068] |

| Run at month 144 | US out | CN out | Flow | US price | Wage | Agree |
|---|---|---|---|---|---|---|
| All four draws (graded) | 0.949 | 2.007 | 1.007 | 1.010 | 1.008 | 4 of 5 |
| kappa_w at its start 0.1, other draws | 1.018 | 1.095 | 1.009 | 1.007 | 0.927 | 5 of 5 |
| kappa_w drawn alone | 0.814 | 1.873 | 1.013 | 1.016 | 1.110 | 3 of 5 |

Attribution:

1. The draw of P39 (kappa_w, the wage adjustment speed, prior 0.01 to 0.15 per month) carries the
   gap. Every member with kappa_w below 0.03 reads 2.5 to 3.4 at month 144; every member above
   0.08 reads within 10%. Holding kappa_w at its start value and drawing the other three priors
   passes all five outcomes; drawing kappa_w alone fails China output.
2. The gap is adjustment still under way, not a different long run: the low-kappa_w members fall
   to 1.4 to 1.9 at month 264 and 1.04 to 1.12 at month 504, and the ensemble passes at month 504.
   With slow wages China's lost export demand falls on output and employment before wages, and ten
   years is not enough at those speeds. This is the disequilibrium of 14.7: the flag is raised
   where it should be.
3. No model defect is shown. The pass criterion (ADR 0584, P197), the horizon (P195) and P39's
   prior are unchanged, and gate item 6 stays failed on the CI pack. The slow members are the
   ones the evidence supports: the estimates P39 cites map to 0.01 to 0.05 a month in this wage
   rule (`docs/research/wage-rule-stability-2026-12-01.md`, "Evidence on kappa_w"; #1044), and the
   start value 0.1 sits above them until the E2 search sets kappa_w. So under evidence-based wage
   speeds the model does not reach the reference's long run for China output ten years after
   the edit.
4. Member 3 (kappa1 0.398, eta 0.110, #1039) reads 0.658, 1.086 and 2.094 on the mean wage at
   months 144, 264 and 504: its wage effect grows after the others settle.

### Block limits at the run's own parameters (RFC 0438, #1053)

Run 2026-12-06 on main 9d08052 (calibration format 13: each run measures its blocks' limits at its
own drawn parameters, ADRs 0596 to 0598), the CI pack calibrated at that commit, Linux cloud host,
4 threads. The nesting check: **pass**, the same figures as above (its harness runs at the
calibration's parameters).

Frictions on, K = 8, same seeds: **4 of 5 agree, China manufacturing output is flagged**, so gate
item 6 still fails on the CI pack.

| Outcome | Month 48 / reference | Month 144 interval | Month 144 / reference | Gap | Agrees |
|---|---|---|---|---|---|
| US manufacturing output | 3.26 | [+1.172e8, +2.462e8] | 1.261 | +0.261 | yes (interval) |
| China manufacturing output | 3.36 | [-4.18e8, -2.43e8] | 2.112 | -1.112 | no: flagged |
| China to US manufactured flow | 1.00 | [-2.143e9, -2.129e9] | 1.009 | -0.009 | yes (band) |
| US manufactured price | 1.15 | [+4.712e-3, +4.872e-3] | 1.001 | +0.001 | yes (band) |
| Mean wage | 1.05 | [-0.403, -0.238] | 0.882 | +0.118 | yes (interval) |

Against the run at format 12 above, the members' own limits move US output from 0.949 to 1.261,
China output from 2.007 to 2.112 and the mean wage from 1.008 to 0.882; the flag stays the one
attributed to the slow kappa_w draws (#1041). The pass criterion (ADR 0584, P197) is unchanged.

The test took 3,518 s, against about 7 minutes before #1053: each member now measures its blocks'
limits at its drawn parameters, and ADR 0598 checks every block on 16 steps, including a block
already within its margin (#1055).

### Graded at the settled horizon (RFC 0441, ADRs 0606 to 0608, #1134)

Run 2026-12-10 on branch `claude/1134-settled-horizon` at 5cea329 (main f2b55eb plus #1134), the CI
pack calibrated at that commit (`--no-epsilon-fit`, 1,425 s), Linux cloud host (Intel Xeon
2.10 GHz), 4 threads. The nesting check: **pass**, the same figures as above.

Frictions on, K = 8, same seeds, edit at month 24. The checkpoints are months 84 (read for the
settledness test only), 144 (ten years), then every 60 months to the cap at 504. No checkpoint
settles: at 504 US manufacturing output still moved 0.032 in ratio since 444, above P201 = 0.03125.
So the comparison is **graded at month 504, cap reached unsettled**, where **all 5 outcomes agree**:
gate item 6 passes on the CI pack under ADR 0606.

Ratio of the simulated mean effect to the reference effect at each checkpoint (agreement as ADR 0584):

| Outcome | 48 | 84 | 144 | 204 | 264 | 324 | 384 | 444 | 504 |
|---|---|---|---|---|---|---|---|---|---|
| US manufacturing output | 3.26 | 1.32 | 1.26 | 0.67 (no) | 1.01 | 0.88 | 0.94 | 0.95 | 0.98 |
| China manufacturing output | 3.36 (no) | 3.02 (no) | 2.11 (no) | 1.56 (no) | 1.36 (no) | 1.20 (no) | 1.13 (no) | 1.08 | 1.05 |
| China to US manufactured flow | 1.00 | 1.02 | 1.01 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 |
| US manufactured price | 1.15 (no) | 1.02 | 1.00 | 1.02 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 |
| Mean wage | 1.05 | 1.31 (no) | 0.88 | 1.00 | 0.87 (no) | 0.94 | 0.94 | 0.98 | 1.00 |

At the graded horizon (month 504):

| Outcome | Interval | Ratio | Agrees | Ten-year ratio | Still adjusting at ten years |
|---|---|---|---|---|---|
| US manufacturing output | [+1.220e8, +1.270e8] | 0.983 | yes (band) | 1.261 | no |
| China manufacturing output | [-1.188e8, -1.128e8] | 1.051 | yes (band) | 2.112 | **yes** |
| China to US manufactured flow | [-2.024e9, -2.019e9] | 0.997 | yes (band) | 1.009 | no |
| US manufactured price | [+4.674e-3, +4.680e-3] | 1.000 | yes (band) | 1.001 | no |
| Mean wage | [-0.333, -0.325] | 0.995 | yes (band) | 0.882 | no |

The month-144 figures are those of the run above at 9d08052, so the members are unchanged; only
the horizon moved. China output converges to the reference from above as #1041's slow kappa_w draws
predicted, and agrees from month 444. The pass criterion (ADR 0584, P197) and the settledness
numbers (P195, P200 to P203) were fixed by RFC 0441 before this run.

The test took 4,009 s for 504 months against 3,518 s for 144 months: measuring the members' block
limits (#1053) still dominates. With the calibration, the nightly `reference` part's two longest
steps take about 91 minutes on this host, inside its 120-minute limit (#1089).

## Full pack (Mac, 2026-12-05, #171)

Run on main 518f34a, Mac (Darwin arm64, 14 cores). Pack: the 2000 full pack of flagship run
`run-d2a-967`, its econ tables rebuilt and its steady state recalibrated at 518f34a from that run's
epsilon fit. Default run, no anchor override. Results also on #171.

| Check | Threshold | Result | Verdict |
|---|---|---|---|
| Item 4, flatness (0234), 1 thread | median CPU per tick, years 96 to 100 within 25% of years 1 to 5 | 184.17 then 185.83 ms, ratio 1.009 (`tests/perf/flatness.md`) | pass |
| Item 4, decade row counts (0236) | within each table's bound | ledger accounts 58,713 every decade; snapshots one a year | pass |
| Item 5, 100 years (`hundred_years_without_violation`) | 1,200 ticks, no violation, prices and wages finite and positive | no violation; world price index 1.0301 | pass |
| V0, `full_pack_one_vs_eight_threads` | identical hashes, 1 vs 8 threads | 11 of 11 identical, 120 ticks | pass |
| Item 1, null intervention | parent's hash at month 48, at 1, 3 and 14 threads | identical, members 0 and 1 | pass |
| Item 2, year relabel | same run hash and month-48 state hash | identical (both manifest year fields relabelled) | pass |
| Item 3 / J2, K = 32 (`P3_GATE_K=32`) | CRN interval narrower on every declared outcome | narrower on all four | pass |
| J2, long-run effect against `ceteris-reference` (C4) | RFC 0434 | built (#1020; CI pack below); full pack at `P3_GATE_K=32` not run | open |
| Item 5, budgets (19.2 per 0235), 20% regression gate | per spec | not measured in this run; labour's rebased baseline below (2026-12-09) | open |

Item 3 at K = 32, seeds 0 to 31 (baseline, CRN) and 32 to 63 (independent):

| Outcome | CRN mean | CRN width | Independent mean | Independent width | Ratio |
|---|---|---|---|---|---|
| US manufacturing output | 3.06e8 | 2.50e8 | 9.00e7 | 7.62e8 | 0.33 |
| China manufacturing output | -3.74e8 | 1.80e8 | -1.98e8 | 1.08e9 | 0.17 |
| China to US manufactured flow | -1.1306e9 | 5.96e6 | -1.1307e9 | 1.10e7 | 0.54 |
| US manufactured price index | 4.46e-3 | 3.44e-4 | 4.84e-3 | 7.42e-3 | 0.05 |

The US output effect is positive under CRN on the full pack (interval [1.80e8, 4.31e8]), negative
on the CI pack at K = 8; China's is sign-robust here ([-4.60e8, -2.81e8]). The gate scores widths
only. Month-48 state hashes, item 1: member 0
`e2b53fd508aa8f7e68683fbeba0d88902f4403c81e548a99d7bc63bae9e125ac`, member 1
`9931d0ef73a59033ed895a0496ea0c74017ebaa2d2fe21fdab8553021bcf8400`.

## Item 5, labour's rebased baseline (Mac, 2026-12-09, #1092)

Labour's cost rose 3.4 to 6.4 times between 2026-11-12 and #1127, all of it from RFC 0408's wage
gain cap (#916) and RFC 0423's same-tick local chain (#977), which ADR 0600 keeps. ADRs 0601 to
0605 move labour's 20% baseline to the first quiet Mac full-pack run on main with #1127, checked
against 1.2 times the 2026-11-12 baseline (`tests/perf/history.csv`, 342847b) times the product of
the two steps' cost ratios. This records that run; the bisection and the run are on #1092.

Run on main a182def (contains #1127), Mac (14 cores), one thread (`RAYON_NUM_THREADS=1`),
`scripts/bench_quiet.sh`, criterion median, synthetic goods worlds (`goods_pack/labour`). Pack: the
full pack of `run-d2a-967`, rebuilt with `pack build --econ-only` and recalibrated at a182def (496
s). Host load 2 to 3 at the start of each bench, up to 7 during one step bench.

Cost ratio of each implementation step (ADR 0604), fixture worlds on the same Mac, step commit over
its parent:

| Step | Commit over parent | 10 goods | 20 goods | 45 goods |
|---|---|---|---|---|
| RFC 0408 (#916) | 6efe3b0 / 55cfc1a | 1.42 | 1.46 | 1.33 |
| RFC 0423 (#977) | 68a8a17 / a1e7bee | 2.37 | 2.90 | 4.79 |
| Product | | 3.36 | 4.24 | 6.37 |

Check (ADR 0603):

| Goods | 2026-11-12 baseline | Cap (1.2 x baseline x product) | Measured at a182def | Share of cap | Verdict |
|---|---|---|---|---|---|
| 10 | 9.51 ms | 38.3 ms | 31.2 ms | 82% | pass |
| 20 | 19.63 ms | 99.8 ms | 74.5 ms | 75% | pass |
| 45 | 60.75 ms | 464 ms | 307.5 ms | 66% | pass |

Labour's baseline is now 31.2 / 74.5 / 307.5 ms at 10 / 20 / 45 goods; a later rise over 20% of
these blocks. `econ_pack/labour` on the real 10-goods pack is 30.6 ms. The step ratios are single
runs on a host with some load, so they are noisy; the margins to the cap are 18% to 34%. The bench
rows of this run are in the Mac bench worktree's `tests/perf/history.csv` (logs in
`~/ceteris-logs/labour-baseline/`), not yet in the committed history. The other eight systems keep
the 2026-11-12 baseline and are not measured here, so item 5 stays open.
