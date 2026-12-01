# Identification of the free parameters on the CI fixture

Date: 2026-12-01. Issue: queue study S2 (#224, #242, #805). Harness:
`crates/ceteris-calibrate/examples/identification.rs` at this commit, P2 fixture
(`ceteris_econ::fixture::small_world`), 48 months, window fork 12 and 36 months, 2 members.

## Scope

The degrees-of-freedom register (spec 17) has 55 free behavioural parameters in 1.0, not the 72 of
the queue entry: #805 cut them to the cap of 60 (RFC 0399). Nine of the 55 reach a run today, and
eight of them reach the fixture:

| Parameter | Row | Range used (register prior) |
|---|---|---|
| trade.kappa1 | P03a | 0.05 to 0.5, log scale |
| trade.kappa2 | P03b | 0 to 0.5 |
| econ.kappa_w | P39 | 0.05 to 0.5 |
| econ.delta_w | P40 | 0 to 1 |
| econ.eta | P41 | 0.1 to 1 |
| trade.c_max | P03c | 0.05 to 0.2 |
| trade.expectation_gain | P45 | 0.004 to 0.65, log scale |
| econ.write_off_months | P148 | 1 to 24, log scale |

The ninth, trade.gain_share (P03d), is drawn per member as in the E2 ensemble; on the fixture no
market's stability limit binds, so its draw changes nothing (the statistics are identical with 2
and 8 members). P153 drift half-life does nothing on the fixture, which carries no drift inputs.
The other 46 belong to modules with no path from a run yet (demography, migration, fiscal,
settlements, sovereign debt, housing, energy) and cannot be identified until they are wired.

Outputs: the five E2 statistics of `speed_search::Moments` (kappa1 Calvo frequency, ln kappa2
inventory half-life, kappa_w Phillips slope, delta_w cut share, eta Okun coefficient).

## Results

Sobol indices, n = 256 (2,560 ensemble evaluations, none failed, 9 minutes on 4 cores). Rows are
parameters; each cell is first-order / total.

| Parameter | kappa1 freq. | ln kappa2 h.l. | Phillips | cut share | Okun |
|---|---|---|---|---|---|
| ln kappa1 | -0.01 / 0.83 | -0.09 / 0.86 | 0.07 / 1.73 | -0.08 / 0.76 | -0.01 / 0.61 |
| kappa2 | 0.03 / 0.75 | 0.11 / 0.93 | 0.01 / 0.78 | -0.04 / 0.73 | 0.01 / 0.59 |
| kappa_w | -0.03 / 0.60 | -0.05 / 0.62 | 0.06 / 0.38 | -0.00 / 0.45 | -0.00 / 0.80 |
| delta_w | -0.05 / 0.62 | -0.09 / 0.54 | 0.05 / 0.45 | 0.06 / 0.71 | -0.10 / 0.27 |
| eta | 0.10 / 0.75 | -0.08 / 0.87 | 0.04 / 0.90 | -0.02 / 0.58 | 0.03 / 0.58 |
| c_max | 0.01 / 0.56 | -0.08 / 0.89 | 0.02 / 0.30 | -0.01 / 0.52 | 0.05 / 0.33 |
| ln expectation gain | -0.13 / 0.68 | -0.06 / 0.73 | 0.08 / 0.93 | -0.07 / 0.61 | -0.03 / 0.46 |
| ln write-off months | -0.04 / 0.06 | 0.02 / 0.24 | 0.01 / 0.10 | -0.00 / 0.06 | -0.01 / 0.02 |

A first run at n = 512 (5,120 evaluations, one failure, which voids the kappa1 row) gives the same
pattern: first-order indices within 0.2 of zero, totals 0.1 to 1.0.

Local sensitivity at the E2 start (Brun et al. 2001: slope times box width over the statistic's
spread), central differences. Largest entry per step:

| Step (share of box) | Largest scaled slope | Typical entry |
|---|---|---|
| 5% | 32 | 1 to 30 |
| 0.5% | 557 | 5 to 560 |
| 0.1% | 1,427 | 10 to 1,430 |

Slopes grow by about the step ratio, so the statistics jump between nearby parameter values.

## Reading

1. **On the fixture no parameter is identified by these moments.** First-order indices are zero
   within estimator error and the totals sum to 3.7 to 5.7 per statistic (1 for an additive function); the
   output varies, but only through jumps and interactions. The two own-moment signals are weak:
   kappa2 on its half-life (first-order 0.11 at n = 256, 0.13 at n = 512) and delta_w on the cut
   share (0.06 and 0.17).
2. **The statistics are discontinuous**, and on the fixture that, not the model, decides the
   result. The cut share counts signs; the price half-life is a median over markets whose AR(1)
   fit qualifies or not; Okun and Phillips slopes come from four annual points (48 months). The
   pack design has 132 months (11 annual points) and members that differ, so this is a lower
   bound on identification, not a verdict on the pack.
3. **write_off_months (P148) is not identified by any E2 moment**: zero local effect, totals at
   most 0.24. It needs a target of its own.
4. **Consequence for #227.** A common-random-numbers gradient of a step function is zero almost
   everywhere, so gradient calibration of E2 needs continuous statistics. The A1 gradient test on
   the P2 golden (step 3) should use smooth outputs, as RFC 0392 plans.

Redundancy (two parameters with collinear effects) cannot be judged from a surface this rough;
with five statistics at most five of the eight can be identified locally in any case.

## Recommendations

- **R1 (#904; RFC).** Continuous estimators for the five E2 statistics, with the same
  pre-registered targets: a pooled AR(1) coefficient for the price and inventory half-lives,
  a smoothed cut share, monthly Okun and Phillips slopes. Test: slopes stable as the step
  shrinks. Before #227's gradient calibration and #224's emulators use these moments.
- **R2 (#905; owner-side).** Run the harness on the CI pack and the full pack with
  `Design::default` once R1 lands, where members differ and the gain share binds.
- **R3 (#906).** Give P148 its own target or record it as weakly identified with its default.
- **R4 (no action).** The 46 unwired free parameters get their identification check when their
  modules are wired (wire-or-park, ADR 0353); the harness takes a new dimension in one line.

Reproduce: `cargo run --release -p ceteris-calibrate --example identification -- sobol 256`;
`-- local 0.070 1.92 5.84 0.179 0.89 50` (steps 50, 5 and 1 per mille); `MEMBERS=8` for the member
check.
