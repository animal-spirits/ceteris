# P3 gate report (specs/p3/PLAN.md, Branch J)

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

## Full pack (owner-side, not run)

Open for #205 and #171: the 100-year invariant run on the undrawn baseline (J1, gate item 5),
the tariff experiment at K = 32 with the `ceteris-reference` long-run comparison (J2, C4), and the
0234 flatness gate (item 4, `tests/perf/flatness.md`). These need the full 2000 pack on the Mac.
