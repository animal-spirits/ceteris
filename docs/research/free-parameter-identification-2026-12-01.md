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

Local sensitivity at the harness's first start, kappa2 0.05 (Brun et al. 2001: slope times box
width over the statistic's spread), central differences. Largest entry per step:

| Step (share of box) | Largest scaled slope | Typical entry |
|---|---|---|
| 5% | 32 | 1 to 30 |
| 0.5% | 557 | 5 to 560 |
| 0.1% | 1,427 | 10 to 1,430 |

### Why the slopes grow: the box leaves the stability region

The first reading of these results blamed the statistics. It was wrong. Each estimator but the
cut share is continuous in the paths, and the paths are smooth: a finite difference of the
monthly aggregates in ln kappa1 gives the same value at steps 1e-9 and 1e-10, and ledger rounding
shows only near 1e-13. What grows is the paths' sensitivity itself. The stock-flow price rule is
stable only inside the region of the trade SPEC (Stability region); at kappa1 0.05 kappa2 must
stay below 0.040 for oil and 0.048 for mining, and kappa1 below 0.110 for the theta-16.91 goods.
The generated fixture has no calibration, so neither speed is capped per market (ADR 0263 caps
kappa1 only on calibrated inputs; nothing capped kappa2), and the harness started at kappa2
0.05, outside the region (the register's start is 0, off).

Growth of the largest derivative of the monthly aggregates (unemployment, 100 ln price level,
100 ln output) in ln kappa1, step 1e-9, from month 24 to month 47, at 64 Latin hypercube points of
the box: 60 grow more than tenfold, up to 1.4e6. Three of the 4 below 10 have kappa2 below 0.03
and kappa1 near 0.08, inside the region; the fourth grows 9.5 times. A diverging run turns small parameter moves into large statistic moves, which
is the rough surface above.

Inside the region, at kappa2 0 (`KAPPA2=0`) and the start kappa1 0.05, the local matrix is
steady as the step shrinks (scaled slopes; rows parameters, columns kappa1 frequency, ln
inventory half-life, Phillips slope, cut share, Okun coefficient):

| Parameter | 0.5% step | 0.1% step |
|---|---|---|
| ln kappa1 | 2.78, -0.36, -0.06, 0, 0.68 | 2.77, -0.35, -0.07, 0, 0.69 |
| kappa_w | -0.08, -0.64, -0.09, 0, 0.39 | -0.09, -0.64, -0.09, 0, 0.39 |
| delta_w | 0.02, 0.28, 0.02, 0, -0.18 | 0.02, 0.28, 0.02, 0, -0.18 |
| eta | -0.25, 0.12, 0.01, 0, -0.53 | -0.24, 0.12, 0.01, 0, -0.53 |
| c_max | 0.00, 0.01, 0.01, 0, 0.00 | 0.00, 0.01, 0.01, 0, 0.00 |
| ln expectation gain | 0.00, 0.02, -0.02, 0, 0.02 | 0.01, 0.02, -0.02, 0, 0.02 |
| ln write-off months | 0, 0, 0, 0, 0 | 0, 0, 0, 0, 0 |

Sobol at kappa2 0 (n = 256, 2,304 evaluations) still crosses kappa1's limit in the upper part of
its box; 3 evaluations failed and void the ln kappa1 and kappa_w rows.

## Rerun on the calibrated CI pack (#905)

Date: 2026-12-01, main 76fcb4b (RFC 0406's per-market kappa2 cap built). The CI pack
(`CETERIS_PACK`), the E2 design (`Design::default`, 132 months), the US and the 20 Okun economies,
2 members. One evaluation takes about 2 minutes on 4 cores, so Sobol (thousands of evaluations) is
owner-side; this rerun does what fits: growth over the box, a screen for the spreads, the local
matrix. The full pack stays owner-side.

**Growth over the box** (32 Latin hypercube points, measure as above). With kappa2 drawn over
0 to 0.5 and capped per market, 20 of 32 points still grow more than tenfold, up to 2.0e6. With
kappa2 fixed at 0 (`KAPPA2=0`), 5 of 32 do, and all 5 have kappa_w above 0.4 (0.41 to 0.48); no
point with kappa_w below 0.4 grows, and 2 of the 7 above 0.4 do not. So two instabilities remain
on calibrated inputs:

1. kappa2 on: the per-market cap keeps each market inside its own region, but 15 points that are
   stable at kappa2 0 diverge with it on, at every kappa_w. The coupled block limit (ADR 0267) is
   computed at kappa2 0 (#908, item 2); this is the evidence that it binds.
2. kappa_w above about 0.4: the wage rule has no derived stability limit, and the upper part of
   P39's prior (0.05 to 0.5) diverges on the pack. #910 derives the condition for both.

**Spreads** (8 screen points, standard deviations, the scale of the local matrix): kappa1
frequency 0.025, ln half-life 0.34, Phillips slope 1.39, cut share 0.34, Okun 0.34. Means 0.072,
1.64, 1.59, 0.70, -1.17. No evaluation failed.

**Local matrix at the E2 start** (kappa1 0.05, kappa2 0, the register's other starts), scaled
slopes; columns kappa1 frequency, ln half-life, Phillips slope, cut share, Okun coefficient:

| Parameter | 0.5% step | 0.1% step |
|---|---|---|
| ln kappa1 | -0.31, 0, -0.02, 0, 0.21 | -1.01, 0, -0.02, 0, 0.21 |
| kappa2 | -295, -2165, 17, 0, 48 | -131, -6166, 22, 0, 50 |
| kappa_w | -0.01, 0, 3.49, 0, 5.80 | -0.01, 0, 3.49, 0, 5.80 |
| delta_w | -0.06, 0, -0.26, 0, -1.06 | -0.06, 0, -0.26, 0, -1.06 |
| eta | -4.25, 0, -0.19, 0, 0.05 | -4.61, 0, -0.19, 0, 0.05 |
| c_max | 0, 0, 0, 0, 0 | 0, 0, 0, 0, 0 |
| ln expectation gain | 0.03, 0, -0.12, 0, -0.06 | 0.03, 0, -0.12, 0, -0.06 |
| ln write-off months | 0, 0, 0, 0, 0 | 0, 0, 0, 0, 0 |

Reading of the pack rerun:

1. Inside the region the paths are smooth: the Phillips and Okun columns and the kappa_w,
   delta_w and expectation-gain rows agree to three digits across steps.
2. kappa_w is identified by the Phillips slope (3.5) and also moves Okun (5.8).
3. The kappa1 frequency column is rough: its own slope moves from -0.31 to -1.01 as the step
   shrinks, while eta moves it by -4.6. The statistic is a median of per-market half-lives, so it
   kinks when the median market changes; kappa1 is weakly identified at the start.
4. eta barely moves the Okun coefficient (0.05) on the pack; Okun is carried by kappa_w and
   delta_w. The continuous statistics give three directions for four parameters (singular values
   6.9, 4.7, 0.33; the weakest is mostly ln kappa1). The fourth would come from the cut share,
   which is locally flat at the start (a count).
5. kappa2's row is not a slope: at kappa2 0 the inventory half-life is undefined (the stock term
   is off), so its one-sided step switches the statistic on. kappa2's identification needs a start
   inside (0, cap], which needs #908 first.
6. c_max and P148 move nothing, as on the fixture.

**Recommendations from the rerun.** R5: #908 (block limit with the stock term) before E2 searches
kappa2. R6 (#910): derive the stability condition of the price and wage dynamics, including
kappa_w's, and cap or narrow P39 by it. R7: the E2 search keeps kappa2 at 0 until R5 lands; kappa1's
moment needs the full pack's many markets or a smoothed median before gradient search (#227); the
full-pack Sobol stays owner-side.

## Reading

1. **The non-identification on the fixture is instability, not the estimators.** Most of the E2
   box lies outside the price rule's stability region, and diverging runs make every statistic
   jump. Inside it the slopes are steady.
2. **Inside the region the own-moment signals show.** kappa1 moves the price frequency (2.8) and
   eta the Okun coefficient (-0.5). kappa_w barely moves the Phillips slope (-0.09) and moves the
   inventory half-life and Okun more; with four annual points (48 months) the slope is a weak
   moment for it on the fixture. delta_w leaves the cut share locally flat: a count of a handful
   of province wage changes moves in steps. The pack's design has 132 months and hundreds of wage
   changes per member, so the fixture is a lower bound on identification.
3. **write_off_months (P148) is not identified by any E2 moment**: zero local effect, Sobol
   totals at most 0.24 outside the region and 0 inside. It needs a target of its own.
4. **Global identification needs calibrated inputs.** Without a calibration nothing keeps kappa1
   inside the region, so a Sobol design over the full kappa1 box always includes diverging runs.

## Recommendations

- **R1 (#904, RFC 0406).** Cap kappa2 per market at the share P03d of its stability limit at its
  own kappa1_cell, as ADR 0263 caps kappa1, and keep the five pre-registered statistics. The
  register's P03b range when on (0.05 to 0.5) starts outside the region and becomes 0 to 0.5.
- **R2 (#905).** Rerun on calibrated inputs, where both caps apply: the CI pack here, the full
  pack owner-side.
- **R3 (#906, RFC 0407).** Hold P148 at ADR 0112's 3 months; its target waits for firm exit and
  credit (#909).
- **R4 (no action).** The 46 unwired free parameters get their identification check when their
  modules are wired (wire-or-park, ADR 0353); the harness takes a new dimension in one line.

Reproduce: `cargo run --release -p ceteris-calibrate --example identification -- sobol 256`;
`-- local 0.070 1.92 5.84 0.179 0.89 50` (steps 50, 5 and 1 per mille) with `KAPPA2=0.05` for
the first start; `-- growth 64`; `KAPPA2=0` fixes kappa2 at 0; `MEMBERS=8` for the member check;
`CETERIS_PACK=<calibrated pack>` for a pack; the pack rerun used `-- growth 32`, `-- screen 8`
and `-- local 0.0246 0.3356 1.3909 0.3419 0.3401 5` (and `1`).
