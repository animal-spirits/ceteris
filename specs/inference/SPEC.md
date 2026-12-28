# Inference SPEC

Status: draft (Branch B2, the ABC-SMC, SBC, stacking, causal-validation and NPE parts of B1, the E2 moment statistics and the leave-one-region-out runner built; the rest specified for Branches A to G)
Phase: P9
Design sections: [15.2, 15.4 to 15.7](../../spec/15-calibration-estimation-and-validation.md), [19.4](../../spec/19-technology-stack-performance-and-repository.md); ADRs 0052, 0053, 0096, 0107, 0111 (accepted, RFC 0375), 0065 in part (RFC 0375 D3), 0113, 0236, 0241; plan `specs/p9/PLAN.md`; metrics and pass rules in [PREREGISTRATION.md](PREREGISTRATION.md)

## Purpose

Calibration and validation tooling, all of it outside the tick loop:

- `ceteris-calibrate::inference`: emulators, history matching, Sobol indices, ABC-SMC,
  simulation-based calibration checks, path-signature summaries, Bayesian stacking, the
  causal-validation runner and regime scans (ADR 0053). They call a simulator closure, own no
  state, are never called by a run and add no kernel (ADR 0353 does not apply).
- `ceteris-core::real`: the `Real` trait with `f64` and `Dual<N>` (ADR 0096). Release builds
  instantiate `f64` only; `Dual<N>` exists in calibration builds.
- `ceteris-calibrate::speeds`: the moment statistics of PREREGISTRATION.md section 3 (gap
  half-life and Calvo-equivalent frequency, HP-filtered Okun and Phillips slopes, realised
  notional-cut share) with their pass bands; the E2 harness that feeds them is #755.
- `ceteris-calibrate::inference::loro`: the leave-one-region-out runner of PREREGISTRATION.md
  section 5 (ADR 0431; Leave-one-region-out runner, below).
- `ceteris-calibrate::face`: the V5 face-validity files, the run's annual country series and
  the blinded review set (protocol in [V5.md](V5.md), #782).
- Parameter lanes (ADR 0107): per-member draws of literature parameters at world construction.
- The hindcast protocol (Branches D and G): which runs are made, from which origins, and what
  each may read.

Not here: the scorer, its metrics and the held-out readers (`specs/score/SPEC.md`,
`ceteris-score`); metrics, tolerances and target hashes (PREREGISTRATION.md); published
statistics and S21 (ADR 0065's published layer, 2.0+ per RFC 0375 D3).

## State components

None in run state. `Dual<N>` carries N tangents on prices, quantities and parameters in
calibration builds: the float state of the econ world and the trade markets is generic over
`Real`, `f64` by default (ADR 0475). Parameters take tangents through a seed list naming up to N
of them by their edit-path names, slot j for the j-th (`real::Seeds`, ADR 0474); `EconParams`
stays `f64`. Ledger balances stay fixed-point i64 without tangents (ADR 0096); their tangents,
in numeraire units, live in a shadow posted with each flow, every entry of value exactly 0, so a
balance read through it keeps the ledger's value bit for bit (`real::BalanceTangents`,
ADR 0473). Goods holdings, which the ledger keeps as values with no tangent, have a shadow of
the same kind per account and good (`real::GoodsTangents`, ADR 0479). Tool results are values
with a SHA-256 digest of their floats.

## Equations


- **Design.** Uniform and Latin-hypercube points in a box (McKay et al. 1979). Draw `i` at stage
  `s` of tool `t` is the Philox stream `Seed(seed).stream(s, SystemId(t), Kind(0), EntityId(i))`.
- **Emulator** (`gp`). Inputs scaled to the unit cube, output standardised. Matern 5/2 kernel
  (ADR 0805) `k(a, b) = sf2 (1 + r + r^2 / 3) exp(-r)`, `r = sqrt(5 sum_i ((a_i - b_i) / l_i)^2)`,
  plus nugget `sn2` on the diagonal.
  Hyperparameters maximise the log marginal likelihood (Rasmussen and Williams 2006, alg. 2.1)
  by Nelder-Mead from three fixed starts, in the box `ln l in [-4.6, 2.3]`,
  `ln sf2 in [-6.9, 6.9]`, `ln sn2 in [-23, 0]`. Prediction: mean `k*' alpha`, variance of a
  run `sf2 - |L^-1 k*|^2 + sn2` (the nugget carries the simulator's own roughness, #737), both
  in output units.
- **History matching** (`history`). `I(x) = max_k |z_k - E_k(x)| / sqrt(V_em,k(x) + V_obs,k + V_md,k)`;
  `x` is ruled out when `I(x) > 3` (Pukelsheim 1994). A wave keeps the non-implausible points of
  a Latin-hypercube candidate set. `E_k` and `V_em,k` come from any emulator giving the mean and
  the variance of a run at `x` in output units: the GP, or the neural surrogate below (ADR 0803).
- **Sobol** (`sobol`). Matrices A, B of `n` uniform draws and A_B^j (column `j` from B).
  Outputs are centred on their mean over A and B (Sobol 2001). `V` = variance of f over A and B; `S_j = mean(f(B) (f(A_B^j) - f(A))) / V` (Saltelli et al.
  2010); `ST_j = mean((f(A) - f(A_B^j))^2) / (2V)` (Jansen 1999). Cost `n (d + 2)`.
- **ABC-SMC** (`abc`). Uniform prior on a box. Generation 0 draws from the prior. Generation
  `g` takes tolerance `eps_g` = the `quantile` of generation `g - 1`'s distances, proposes from
  the weighted population with a diagonal Gaussian of variance `2 Var_w` (Beaumont et al. 2009),
  rejects proposals outside the prior, accepts at distance `<= eps_g`; weight
  `1 / sum_j w_j K(theta | theta_j)`. Distance: Euclidean on summaries divided by `scale`.

- **Real** (`ceteris-core::real`, ADR 0096). Operations: `+ - * /`, `exp`, `ln`, `pow`,
  `sqrt`, `max` and `min`, whose tangent is the chosen side's (held at its primal outcome, like
  a discrete event); `mul_add` joins when a kernel needs it. The `f64` methods are the
  `libm` calls the kernels made before, so the `f64` instantiation is the release code bit for
  bit. `Dual<N>` is a primal `v` and tangents `d[0..N]`, `N <= 16`, contiguous; each operation
  applies the chain rule to every tangent. `pow` adds the exponent's term `v ln(base) d_e` only
  where the exponent carries tangents, so a zero base with a constant exponent stays finite.
  `clamp` holds a binding bound as a constant (zero tangents). Parameter `j` of a gradient run
  starts with `d[j] = 1`. Generic kernels so far: PIGL final demand (`demand::PiglAt<T>`,
  parameters in `PiglKnobs<T>`); the wage step (`labour::wage_step_at`, kappa_w P39 and
  delta_w P40 as inputs); the clearing wage (`labour::clearing_wage_at`), whose value is the
  `f64` root and whose tangents follow the implicit function theorem at it,
  `dw = -w dF / (dF/d ln w)`, `F = demand - supply`, the slope by the solver's central
  difference; a search that found no root is held (zero tangents); the price step of one cell
  (`ceteris_trade::market::price_step_at`, gain kappa1_cell, kappa2 and coverage as inputs, the
  Q_eff and S*_eff floor held); CES value added, its inverse, its marginal product and the
  labour target (`production`, sigma_FL P08 as an input). At the Cobb-Douglas switch
  (`|rho| < 1e-9`) the value is the Cobb-Douglas form and the rho tangent is that of the CES
  form at rho = 0, `d ln(out) / d rho` from its second-order expansion, carried by a factor whose
  value is exactly 1, so sigma_FL = 1 keeps its tangent. The province markets
  (`ceteris_trade::market::Markets<T>`, ADR 0475): storage, origin and local clearing, the
  rationing fill ratios and both price rules, each branch (unrationed or short, rationing class,
  floor, clip) held at its primal outcome; trade parameters enter as constants until read
  through the seed list. Destination sourcing (`ceteris_trade::Sourced<T>`, the origin
  weights, origin access, price index and buyer price, the backward split, `dispatch` and
  `arrivals`): tangents follow prices, spending and fills, the kernel is constant, every
  branch on a value; the rounding bounds are of the values, the binary scale is exact
  (`Real::scalbn`), and a gradient run recomputes the weights and access on every call
  rather than reuse them. The lane variants stay `f64`. The econ world (`ceteris_econ::EconWorld<T>`, ADR 0475): a gradient
  run starts from a release world lifted, every float a constant and both shadows empty
  (`EconWorld::lift`), which refuses a world with any mechanism whose state stays `f64` on
  (demography, migration, settlement, labour segments, monetary, fiscal and energy policy, state
  cells, capital, currencies, disease, the price anchor, partial adjustment); T4 repricing and
  the expectation update are generic, and so is E1: the labour targets under the input cap,
  read through the goods shadow, the wage rule or the frictionless clearing wage, the
  employment allocation and notional employment. Fixed-order sums keep their values bit for bit
  and add the tangents in order (`Real::fixed_sum`). E2 is generic: output capped by
  capacity and traded stocks, the same-tick chain, and the province tasks' sales, wages,
  input use and local draws. Each task records its money, goods and income tangents and posts
  them to the shadows after every task, in province order. A quantity whose value release
  computes another way (a ledger difference, a floor rounded down) keeps those bits and the
  tangents of its formula (`Real::with_value`). The chain's fills are those of the values. Their
  tangents come from the implicit function theorem on the pieces at the fills
  (`local::fill_tangents`): each fill strictly between 0 and 1 is tight (its users' uncovered
  need equals the output left for it, within `local::TIGHT`). A fill that stops above its
  balance, where an earlier step left it, and a tight set whose Jacobian is singular take
  their tangents from the passes that set the fills instead: the chain replays them, each
  step's root by the implicit function theorem at that step, each fixed point (a jump to a
  limit, a settle, the capped outputs) jointly, and each jump ahead as its cycle's affine map
  raised to the jump's cycles (#854). A wage bill's
  split among pops carries tangents in proportion to effective labour. The price index
  refresh, E3 demand and its credit scaling, T2 sourcing, T3 clearing, T2b dispatch with the
  sales payout, and E4 distribution are generic: each good's or province's task records its
  money and goods tangents (`world::Post`) and posts them after the ledger, in task order. A
  split of a rounded total into parts (gateway legs, pools, transfers, the write-off) gives
  each part the tangent of total times weight over the weights' sum, its rounding held, the
  carriers kept in numeraire values since a product's tangent reads its factors' values.
  E0 (drift and the kernel step, its origin-price smoothing over `Real`) and T1 deliveries are
  generic: each good's deliveries draw the transit holding with its tangents, the largest
  taking that holding less the goods still in flight. A shut channel's path enters as
  constants. With these, the econ tick from E0 to E4 is generic (T4 by `reprice_rule`).
- **Calibration-build smoothing** (ADRs 0096, 0530, 0533, 1209). With `Markets::smooth = Some(tau)`
  every step clip `clip(x, -c, c)` (the wage rule, the price rule and the anchored price rule)
  becomes the soft clamp `smax(-c, smin(c, x))`, `smin(a, b) = -tau ln(e^(-a / tau) +
  e^(-b / tau))`, `smax(a, b) = -smin(-a, -b)`, and `Priority` and `Mixed` rationing fill
  `f = smin(1, A / D_int)` of intermediate orders and `smin(1, (A - f D_int) / D_hh)` of
  household orders (`Rationing::fill_soft`), so no more than `A` is sold. The full cost of a short
  market (`section.full_cost`) takes the same soft forms over ratios: stock above target and the share
  of orders unfilled over the orders, the rise to the cost over the price, and labour over normal
  labour (RFC 0672). `tau` is the largest
  of 1e-2, 1e-3 and 1e-4 at which posted prices and wages after 12 ticks of the P2 golden
  scenario from tick 24 stay within 1e-3 relative of the release build (first run: 1e-2, gap
  8.0e-5; with `section.full_cost` on 6.3e-4). Every other branch (the downward wage rigidity, the wage gain cap, the `max(0)`
  floors, the clearing test, `Proportional` rationing) and the discrete events (default, entry,
  exit) keep their primal outcome and gradients are conditional on that path. The setting is
  not state (never encoded, `None` on decode); `None` is the release build. Negative result,
  RFC 0417: ADR 0096's `c tanh(x / c)` missed the budget at every `tau` (1.62e-3), its bias
  being independent of `tau`.
  Each posterior mean is re-run in a release build before it is reported.
- **Gradient check.** Central differences under common random numbers,
  `(f(theta + h e_j) - f(theta - h e_j)) / 2h`, `h = 1e-6 max(1, |theta_j|)`.
- **Simulation-based calibration** (`sbc`, Talts et al. 2018). For `r = 1..R`: draw
  `theta_r` from the prior, simulate data, draw `L` posterior samples, record the rank of
  `theta_r` among them per coordinate. Ranks are counted in `B` equal bins; uniformity by the
  chi-square statistic on `B - 1` degrees of freedom. The rank is the number of draws below
  `theta_r`; trial `r`'s prior, simulator and posterior draws use stages 0, 1 and 2 of its stream.
- **Path-signature summaries** (`signature`, ADR 0053 "learned summary statistics"). For a
  series `x_t` of `c` channels with time as an added channel, the level 1 and 2 signature terms
  `S^i = x^i_T - x^i_0` and `S^ij = sum_t (x^i_t - x^i_0)(x^j_{t+1} - x^j_t)`, computed on the
  series standardised by the prior-predictive mean and sd. They are added to the hand-picked
  moments, not used instead of them. The sum runs over `t = 0..T-1` for points `0..T`; the time
  channel is `t / T` and comes last. Output: the `c + 1` level-1 terms, then the `(c + 1)^2`
  level-2 terms row by row.
- **Prior predictive** (`prior_predictive`). Mean and variance of each summary over `n` prior
  draws, each simulated on its own Philox stream; used to standardise signatures and to set
  `V_md,k`.
- **Discrepancy** (Kennedy and O'Hagan 2001; ADR 0053's misspecification-robust variant).
  Each summary `k` carries a model-discrepancy variance `V_md,k`, used in history matching (above)
  and in the ABC distance scale `scale_k = sqrt(V_obs,k + V_md,k)` (`Target::scale`). `V_md,k` is
  set before the first run as a stated fraction of the prior-predictive variance and recorded
  with the run.
- **Bayesian stacking** (`stacking`, Yao et al. 2018). For model variants `m = 1..M` and
  selection-period targets `y_t` (2011-2018 only, ADR 0107), `p_m(y_t)` is a Gaussian kernel
  density over the K members with Silverman's bandwidth. Weights maximise
  `sum_t ln sum_m w_m p_m(y_t)` on the simplex, by softmax parameters and Nelder-Mead from the
  uniform start. Lanes the data cannot weigh (ADR 0036) are excluded and reported separately.
  Monte Carlo SE of each weight: its sd over Bayesian-bootstrap replicates of the targets
  (Rubin 1981), target weights Dirichlet(1) from a Philox stream.
- **Causal validation** (`causal`, ADR 0053). For an episode of spec 15.5, paired branches with
  and without the shock give the model's true effect per unit; the empirical estimator of the
  literature (difference in differences, synthetic control, or shift-share with exposure
  shares) is run on the simulated panel. Reported: estimate, standard error, true effect, bias.
  Difference in differences: two-group pre/post means (two-way fixed effects under block
  adoption), SE clustered by unit. Synthetic control (Abadie et al. 2010) for the mean treated
  series: simplex weights on control units minimising pre-period squared error (FISTA,
  2 x 10^4 iterations), SE the sd of the estimate over 200 unit bootstraps (Arkhangelsky et al.
  2021, algorithm 2; units drawn with replacement, redrawn without a treated unit or 3 controls). Shift-share
  (Bartik 1991): OLS slope of the outcome on `x_i = sum_s share_is g_s` with intercept, HC1 SE.
  The effect counts as recovered when it lies within 2 SE of the estimate.
- **Regime scan** (`regime`, ADR 0053; Gualdi et al. 2015). A run is crisis-prone if a crisis or
  clip-binding count exceeds a threshold per decade, else cyclical if the spectral peak of
  detrended real output between 2 and 12 years exceeds a share of the variance, else stable.
  The thresholds are fixed in the PR that builds the scan, before its first run. Posterior mass
  within one design spacing of a regime boundary is flagged.
  Fixed thresholds: crisis-prone above 1 crisis or clip-binding episode per decade. Detrending:
  OLS line on log real output. Spectrum: periodogram `I(f_j)` at the Fourier frequencies
  `f_j = j / n`, `j = 1..floor(n/2)`. Cyclical when the largest ordinate with period `1 / f_j`
  in [2, 12] years, as a share of the sum of all ordinates (Fisher's g, Fisher 1929), exceeds
  the 1 percent critical value `1 - (0.01 / m)^(1 / (m - 1))`, `m = floor(n/2)`. Near a boundary:
  the box of half-width one design spacing around a particle holds design points of two or more
  regimes; the flagged mass is the sum of those particles' weights.
- **Parameter lanes** (ADR 0107). Each literature parameter with a register range draws, for
  member `k`, the `k`-th point of an Owen-scrambled Sobol sequence over all such parameters,
  scrambled from the run seed, mapped to the range. A switch fixes every lane at its centre for
  golden tests.
- **Monte Carlo error** (ADR 0107). Probability `p` from K members: `sqrt(p (1 - p) / K)`.
  Quantiles and slopes: batch means over 8 batches of K/8 members, `sd(batch values) / sqrt(8)`.
  Paired comparisons use common random numbers and report the error of the difference.

## Networks (RFC 0379)

NPE, summary networks and neural surrogates (ADR 0053) use an in-tree network in
`ceteris_inference::inference::nn` (ADR 0427): dense layers, activations, losses and Adam with
hand-written backward passes, `libm` only. Each layer's backward pass is tested against central
differences of its forward pass. Sums run in a fixed serial order; parallelism is only over
independent units (members, simulations, folds), combined in index order. Initial weights and
minibatch order come from named `ceteris_core::rng` streams. The choice is reopened by RFC when
a layer would take the module past 2,000 lines, with candle as the default candidate (ADR 0428).

### Neural posterior estimation (`npe`; ADR 0492, ADR 0493; #764)

A mixture density network (Bishop 1994) estimates `p(theta | x)` from one round of simulations
drawn from the uniform prior (amortised; Papamakarios and Murray 2016, without their proposal
correction since the proposal is the prior).

- **Head.** The network's output gives, for `K` components in `d` dimensions, `K` logits, `K`
  means and, per component, the upper triangle of `U` with precision `U'U`, its diagonal stored
  as a logarithm; `ln q(theta | x) = logsumexp_k (ln softmax_k + ln N(theta; mu_k, (U_k'U_k)^-1))`,
  `ln N = -d/2 ln 2 pi + sum_i ln U_ii - |U (theta - mu)|^2 / 2`.
- **Data.** `N` simulations; draw `i`'s parameters and simulator use stages 0 and 1 of the `NPE`
  stream, index `i`. Summaries and parameters are standardised by their mean and sd over all `N`
  (a coordinate with sd 0 is only centred).
- **Training.** The last `round(0.1 N)` simulations are held out. Each epoch shuffles the rest
  (stage 3, index = epoch) and takes Adam (Kingma and Ba 2015; 0.9, 0.999, 1e-8) steps on
  minibatches of 200 of the mean negative log density. Training stops after 20 epochs without a
  lower held-out loss, or at 1000, and keeps the weights of the lowest. Initial weights: Glorot
  uniform from stage 2, biases 0. Defaults are the `sbi` package's for its MDN: two hidden layers
  of 50, 10 components, rate 5e-4.
- **Discrepancy** (ADR 0494). With `noise`, each simulated summary `k` gains a Gaussian error of sd
  `sqrt(V_obs,k + V_md,k)` (`Target::scale`, the ABC distance scale) before standardising, drawn
  from stage 4, index `i`: the posterior is then the Kennedy-O'Hagan one with that known
  discrepancy (ADR 0053's robust variant).
- **Draws.** From the mixture at `x`, mapped back to parameter units; draws outside the prior box
  are rejected, and fewer than 1 in 1000 inside is an error.
- **Misspecification check** (`mmd`; ADRs 0649 to 0651; #1103). Before posterior draws are used, the observed
  summaries are tested against the training summaries, noise included, both standardised by the
  training mean and sd (Schmitt et al. 2023; the `sbi` package's `calc_misspecification_mmd`).
  The statistic is the biased squared MMD between the one observation and `M` simulations,
  `1 + mean k(y, y') - 2 mean k(x, y)`, with the Gaussian kernel
  `k(a, b) = exp(-|a - b|^2 / (2 h^2))` and `h` the lower median of the distances from the
  observation to the `M` (Garreau et al. 2018). Its null: 1000 draws of the same statistic with
  a training simulation in the observation's place, each from `M + 1` rows drawn without
  replacement (stream `MMD`, stage 0, index = draw); the observation is compared with `M` rows
  from stage 1, index 0. `M` is 1000, or all but one simulation when fewer. One null serves
  every observation. `p = (1 + #{null >= mmd}) / (1 + 1000)`; `p < 0.05` flags the summaries as
  outside what the model produces, and `sample_checked` then refuses to draw. A pass does not
  show the model is right: with one observation the test has little power against small
  discrepancies (Schmitt et al. 2023), which the Kennedy-O'Hagan noise covers.

### Neural surrogates (`surrogate`; ADRs 0802 to 0804; #764)

A deep ensemble (Lakshminarayanan, Pritzel and Blundell 2017) emulates one output, as the GP does.

- **Members.** `M` networks with a Gaussian head: output `(mu, s)`, variance
  `softplus(s) + 1e-6`, both in standardised output units. Each is trained on the negative log
  likelihood `ln(var) / 2 + (y - mu)^2 / (2 var)`. Inputs are scaled to the unit cube, the output
  standardised by its mean and sd over all points.
- **Training.** The last `round(0.1 n)` points are held out. Member `m`'s initial weights (Glorot
  uniform, biases 0) come from stage 0 of the `SURROGATE` stream, index `m`; its epoch `e` order
  from stage `1 + m`, index `e`. Adam (0.9, 0.999, 1e-8) on minibatches of 200; a member stops
  after 20 epochs without a lower held-out loss, or at 1000, and keeps the weights of the lowest.
  Members train in parallel, each serially, and are combined in member order (ADR 0803).
  Defaults: `M = 5` and rate 1e-3 (the paper's), two hidden tanh layers of 50 (ADR 0802).
- **Prediction.** The mixture's mean `m = mean_j mu_j` and variance
  `mean_j (var_j + mu_j^2) - m^2` (floored at 1e-6), in output units: the members' variances carry
  the simulator's jitter, their spread the emulator's own error.
- **Which emulator** (ADR 0804). The GP within its bound, `n <= 2000`; the ensemble past it, or
  where the caller chooses it. On the spike (study of 2026-12-17) the GP's mean was twice as
  accurate at `n = 2000` and the ensemble fit 44 to 195 times faster.

## Hindcast protocol (Branches D and G)

- **Origins.** Packs for 2005 and 2010 built with the same code (ADR 0241: only initial
  conditions differ); 2000 is the calibration origin. Each runs to 2024, replay off and on.
- **Reads.** A run from origin `o` reads only data released by `o` (vintages, ADR 0052); the
  loader refuses a pack table keyed by a calendar date after tick 0.
- **Periods.** Calibration 2000-2010; selection 2011-2018; sealed 2019-2024, scored by
  `ceteris-score` under its sealed-gate flag once per gate (ADR 0107).
- **Ensembles.** K = 32 per origin and switch setting, lanes as above; any question about an
  event below 10% runs at K >= 256 or is reported unresolved.
- **Validation runs.** Leave-one-region-out and the joint block check per PREREGISTRATION.md
  sections 5 and 6; natural experiments per spec 15.5 with the causal-validation runner.

## Leave-one-region-out runner (ADR 0431; #247)

`loro::run(codes, regions, names, bounds, fit, score)`. Regions are the pack's
`econ_countries.region` (ADR 0430, `benchmark::regions`), taken in name order; a country with no
region (the CI pack's rest of world) is never left out and is listed. `fit(kept)` estimates every
parameter from the targets of the kept countries and says which it held at the full-sample value
(a moment observed only in the left-out region); `score(params, members)` returns each moment's
pass, judged by the caller under PREREGISTRATION.md section 2, and the in-window CRPS. Per region:

- **Stable**, per parameter: held, or within a factor 1.5 of the full-sample estimate and inside
  its register range (`Bounds`).
- **Transfer:** no moment that passes under the full-sample parameters fails under the leave-out
  ones (the failing ones are listed as lost).
- **Skill:** leave-out CRPS at most 1.2 times the full-sample CRPS.

Verdict: Pass when every parameter is stable and transfer and skill hold, each in at least 6
regions; Fail otherwise; Incomplete unless exactly 7 regions were scored, so a pack with fewer
regions (the CI pack) never passes. Every parameter unstable in a region and every region that
loses transfer or skill is flagged, whatever the count. Refused: lengths that disagree, a
non-finite estimate, a held full-sample parameter, a full-sample estimate of 0 (no factor band),
a CRPS that is not positive, a moment missing under the leave-out fit. The report is a text table
and JSON (`Report::report`, `Report::json`). Fits run one region after another; the caller
parallelises inside a fit.

## System order

One step touches a run: the parameter-lane draw at world construction, before tick 0. The tools
have no systems.

## Invariants

| Invariant | Statement | Tolerance | Checked where |
|---|---|---|---|
| Release unchanged | The f64 instantiation of the generic kernels reproduces the golden hashes | bit for bit | `f64_instantiation_reproduces_golden_hashes_bit_for_bit` |
| Dual primal | The primal of a `Dual<N>` run equals the f64 calibration-build run | exact | `dual_primal_equals_the_f64_calibration_build` |
| Gradients | Dual tangents match central differences under CRN on the P2 golden scenario: posted prices and wages after one tick at step 3 (ADR 0529) | 1e-6 relative | `dual_gradients_match_central_finite_differences_under_crn_to_1e_6` |
| Gradients, 12 ticks | On the smoothed build, every price and wage after 12 ticks resolved on the h ladder; unresolved rounded outputs reported (ADRs 0532, 0534) | ladder, 1e-6 plus e(h) | `smoothed_build_gradients_over_12_ticks_match_the_h_ladder` |
| Smoothing bias | Smoothed 12-tick prices and wages against the release build at the chosen `tau` (ADRs 0530, 0533) | 1e-3 relative | `smoothed_build_has_a_temperature_within_the_bias_budget` |
| Reference gradient | `econ.sigma_fl` tangents of the frictionless long-run log prices and wages against the reference equilibrium's central difference (ADR 0531) | 1% of the block's largest, signs above 10% | `sigma_fl_tangents_of_the_long_run_state_match_the_reference` |
| Reproducible | Digests of every tool result are equal across runs and at 1 and 4 threads | exact | `results_reproduce_their_digests_across_runs_and_thread_counts` |
| Fixed-slot reductions | Parallel maps collect in index order; float reductions use `fixed_sum` | exact | review, `clippy.toml` |
| Weights | ABC and stacking weights sum to 1 | 1e-12 | construction |
| Lanes | Lanes off reproduces the golden hashes; lane draws depend only on seed and member | exact | `lanes_off_reproduce_the_goldens` |
| No look-ahead | No pack table read after tick 0 is keyed by a calendar date | exact | `no_pack_table_read_after_t0_is_keyed_by_calendar_date` |

## Parameters

None new in the register. Lanes draw the existing literature ranges of Section 17. Tool and
build settings (design sizes, particles, quantile, cutoff 3, `tau`, `R`, `L`, `B`) are per call
and recorded with the result.

## Equilibrium nesting

n/a: no model equations. The gradient check runs against `ceteris-reference` as well as the P2
golden scenario (ADR 0096 amendment).

## Bounds (ADR 0236)

No run-state table grows. `Dual<N>` multiplies the float state of a calibration build by at most
17; release builds are unchanged. Tool outputs are bounded by their call: an emulator stores its
`n` design points (`n <= 2000`, O(n^2) memory), a neural surrogate its `M` members' weights
(independent of `n`), an ABC posterior `particles x d`, a hindcast
`origins x switch settings x K x series x months to 2024`. Nothing scales with simulated time
past 2024, so the size at 2150 is the size at 2024.

## Test plan

Pass numbers fixed before the first run.

Built (Branch B2, ABC-SMC):

- `sobol_indices_match_the_analytic_values_of_the_ishigami_function` (PLAN.md's
  `sobol_indices_match_the_analytic_values_of_a_toy_function`): `n = 2^16`, every S and ST
  within 0.02 of the analytic values.
- `sobol_indices_do_not_depend_on_the_output_mean`: Ishigami plus 1000, same tolerance (added
  after uncentred estimates exceeded 1 on the toy price index; outputs are now centred).
- `abc_smc_recovers_the_conjugate_normal_posterior`: mean within 0.03, sd ratio in [0.85, 1.2].
- `history_matching_keeps_the_truth_and_rules_out_most_of_the_box`.
- `results_reproduce_their_digests_across_runs_and_thread_counts`.
- `emulator_reproduces_held_out_toy_world_outputs_within_tolerance` (PLAN.md's
  `emulator_reproduces_held_out_simulator_outputs_within_tolerance`): 30 training runs of the
  two-country toy world (tariff, freight cost), 10 held out; RMSE at most 0.1 of the held-out sd.
  First run: RMSE 4.0e-7 against sd 1.6e-3.
- `emulator_variance_covers_held_out_toy_world_outputs`: at least 8 of 10 inside 2 emulator sd.
  First run: 7 of 10 with the latent variance alone, a miss. The toy world is rough at about
  1e-7 (second differences of the output along each input); the fitted nugget has sd 1.5e-7.
  With the nugget in the predictive variance: 9 of 10 (#737). After the data state's start moved
  (#1506): 5 of 10 with the squared-exponential kernel (0.82 of 100 held-out runs), 10 of 10
  with the Matern 5/2 kernel (0.98 of 100; RFC 0516, #1511). RMSE 8.4e-4 of the held-out sd.
- Unit tests: Nelder-Mead on Rosenbrock, emulator interpolation and off-design prediction
  (each of 20 points within 0.04, moved from 0.02 with the kernel, RFC 0516, ADR 0806; at least 18
  inside 3 sd), simplex projection and least squares on the simplex.

Built (B1 diagnostics, #754, `tests/diagnostics.rs`): the SBC, stacking and causal tests of
Branch B below (first runs: SBC p 0.282 and 0.248; stacking weight 1.0 on the true variant;
DiD 1.002 (SE 0.014), synthetic control 1.010 (SE 0.179), shift-share 0.786 (SE 0.014) against
0.8), and:

- `sbc_flags_an_overconfident_posterior`: the same model with the posterior sd halved; p-value
  below 1e-6 in each coordinate. First run: p 4e-216 and 5e-238.
- `stacking_recovers_the_weights_of_a_mixture`: 2000 targets from 0.3 N(-2, 1) + 0.7 N(2, 1),
  variants N(-2, 1) and N(2, 1) of 400 members each; each weight within 0.03 of (0.3, 0.7), each
  SE in (0, 0.05) over 50 replicates. First run: (0.297, 0.703), SE 0.013.
- `causal_runner_standard_errors_are_informative`: the toy panel with effect 0.5 and a
  shift-share toy (300 regions, 12 sectors, slope 0.8, noise sd 0.1); difference in differences
  and shift-share SE at most a quarter of the effect. First run: DiD 0.502 (SE 0.014),
  shift-share 0.786 (SE 0.014).
- `synthetic_control_standard_error_is_informative`: the same bound for synthetic control. First
  run, SE from in-space placebos: 0.179 against 0.125, a miss. A 5x pre-MSPE placebo screen
  (Abadie et al. 2010) kept 0 of 20 placebos, a negative result: the treated mean fits far tighter
  than any single unit. With the unit bootstrap (#763): estimate 0.510, SE 0.016, a pass; the
  bound did not move.
- `diagnostics_reproduce_their_digests_across_runs_and_thread_counts`: SBC ranks and stacking.

NPE (#764, `tests/npe.rs`, `nn` unit tests). Toy: `theta` uniform on [-3, 3]^2,
`x = (theta_1, theta_1 + theta_2) + 0.3 e`; posterior mean `(x_1, x_2 - x_1)`, sd `(0.3, 0.3
sqrt 2)`, correlation `-1 / sqrt 2` away from the edges. Training: 5000 simulations, hidden
(32, 32), 2 components, rate 1e-3, at most 300 epochs, seed 1.

- `mlp_backward_matches_central_differences`, `mixture_gradient_matches_central_differences`:
  every gradient entry within 1e-6 of the central difference (relative to max(1, |fd|)).
- `npe_recovers_the_linear_gaussian_posterior`: at five noise-free observations, 4000 draws;
  each mean within 0.25 posterior sd, each sd ratio in [0.8, 1.25], correlation within 0.1.
- `npe_passes_simulation_based_calibration`: `R = 300`, `L = 99`, `B = 20`, p at least 0.01 in
  each coordinate.
- `npe_reproduces_across_runs_and_thread_counts`: digest and draws equal on 1 and 4 threads.

- `npe_with_discrepancy_noise_widens_to_the_known_posterior`: the toy with `noise` 0.4 per
  summary; posterior sd `(0.5, 0.5 sqrt 2)`; the same five points and bounds as above.
- `discrepancy_noise_restores_calibration_under_misspecification`: data from the toy plus an
  unmodelled N(0, 0.4^2) error per summary, `R = 300`, `L = 99`, `B = 20`. NPE with `noise` 0.4:
  p at least 0.01 in each coordinate. NPE without it: p below 1e-3 in each coordinate.

MMD check (#1103), on the trained toy, null of 1000 draws with `M = 300`, seed 6:

- `mmd_check_holds_its_size_on_data_from_the_model`: 200 observations simulated from the
  prior; at most 20 flagged (the level 0.05 expects 10; P(more than 20) is about 0.001).
- `mmd_check_flags_summaries_the_model_cannot_produce`: (6, 6), (-6, -6), (3, -6), (-3, 6)
  and (0, 9), each at least 3 (10 noise sd) from any noise-free summary of the box; every one
  flagged.
- `sample_checked_refuses_flagged_summaries`: an error at (6, 6), 100 draws at (0.5, 0).
- `mmd_null_reproduces_across_runs_and_thread_counts`: null digest equal on 1 and 4 threads.
- `mmd` unit tests: the statistic equals its kernel sums by hand within 1e-15; too few rows,
  tied rows and bad observations are refused.

First run (2026-12-11): 8 of 200 model observations flagged (4 percent, smallest p 0.008); the
five impossible points flagged with p 0.001 to 0.002, squared MMD 0.63 to 0.69.

First run (2026-11-30): training stopped at epoch 160, best 139. Mean errors 0.02 to 0.20
posterior sd (largest at (-1.5, 0.5)), sd ratios 0.91 to 1.06, correlations -0.69 to -0.74; SBC
p 0.403 and 0.020, the second near its bound. With `noise` 0.4: stopped at epoch 234, best 213;
mean errors 0.00 to 0.09 posterior sd, sd ratios 0.88 to 1.10, correlations -0.68 to -0.75. Under
the unmodelled error, SBC p 0.134 and 0.094 with `noise`, 1.3e-29 and 3.3e-29 without.

Neural surrogates (#764), on `sin(3 x1) + x2^2 - 0.5 x3 + 0.05 e` on [0, 1]^3, default settings,
a Latin-hypercube design of 2000 points (gates fixed before the spike of 2026-12-17):

- `surrogate_covers_and_tracks_held_out_runs`: 500 fresh runs; at least 95 percent within 3
  predictive sd, RMSE of the mean against the noise-free output at most 0.10.
- `history_matching_on_the_surrogate_keeps_the_truth_and_rules_out_half`: truth (0.4, 0.6, 0.3)
  has implausibility at most 3; a wave of 4000 candidates rules out at least half.
- `surrogate_reproduces_across_runs_and_thread_counts`: digest equal on 1 and 4 threads and
  across runs (500 points).
- `surrogate_refuses_bad_designs`; unit tests: the Gaussian head's gradient within 1e-7 of central
  differences, the mixture variance at least the members' spread.

First run (2026-12-17): share 0.996, RMSE 0.0142, members stopped at epochs 140 to 222; truth
implausibility 0.005, 75.6 percent ruled out.

Branch A (#227):

- `f64_instantiation_reproduces_golden_hashes_bit_for_bit`.
- `dual_primal_equals_the_f64_calibration_build`.
- `dual_gradients_match_central_finite_differences_under_crn_to_1e_6` (P2 golden scenario and
  `ceteris-reference`). Step 3 (ADR 0529): seeds `econ.kappa_w`, `econ.delta_w` and `econ.eta`
  (the first entries of the seed list), one generic tick (`systems::gradient_tick`) from tick 24,
  posted prices and wages, 1e-6 relative to `max(1, |fd|)`; each seed moves some output. First
  run: worst gap 4.6e-8 (prices), 1.4e-8 (wages). Negative result, recorded in RFC 0415: at
  `h = 1e-6` the rounded outputs miss (income up to 3.1e-1 after one tick) because the difference
  resolves the 1e-4 money rounding the tangent holds at derivative 1, and over 12 ticks prices
  and wages reach 2.1e-5; the check over every output and 12 ticks is step 4's, against the
  smoothed build, its criterion fixed on #227 before the run.
- Step 4 (RFCs 0416 to 0418), criteria fixed before the first smoothed run:
  `smoothed_build_has_a_temperature_within_the_bias_budget` (ADR 0530's `tau`: 1e-2, gap 8.0e-5
  after the tanh clip's negative result, RFC 0417);
  `smoothed_build_gradients_over_12_ticks_match_the_h_ladder` (ADRs 0532 and 0534; seeds
  `econ.kappa_w`, `econ.delta_w`, `econ.eta`, `econ.sigma_fl`, 12 ticks from tick 24; first
  run: no price or wage unresolved; unresolved rounded outputs per seed: employment 0, 1, 0, 2
  of 177, output 0, 1, 0, 1 of 177, sales 0, 0, 0, 7 of 177, income 1, 1, 5, 4 of 75, employed
  none; negative result, RFC 0418: 55 wages missed the single step at `h = 1e-6`, up to
  2.2e-5, and all resolve on the ladder); and, in `ceteris-calibrate`,
  `sigma_fl_tangents_of_the_long_run_state_match_the_reference` (ADR 0531; the frictionless
  fixture over V1's horizon in `Dual<1>`; first run: worst gap 4.0e-6 of the largest price
  derivative 0.72, 3.8e-6 of the largest wage derivative 0.53). The first reference run found
  NaN tangents of the CES at zero labour (`value_added` and `labour_for_value_added` at 0, an
  infinite derivative times a zero tangent); both return the release values with finite
  tangents.
- Criterion benchmark of `Dual<10>` against f64; its ratio sets the calibration-build budget,
  recorded here, and decides the storage switch's timing (RFC 0375 D6).
- `re_storage_off_equals_status_quo` (ADR 0111; the switch is specified by RFC 0419, ADRs 0535 to
  0542, in the trade SPEC Storage loop; the solver is built, the wiring follows on #227).

Spike (law 6; go/no-go numbers fixed on #227 before the run), 2026-11-30: PIGL demand generic
over `Real`. Built: `dual_gradients_of_pigl_demand_match_central_differences` (f64 kernel equal
to the release kernel bit for bit; `Dual<10>` tangents on six parameters and four prices within
1e-6 of each good's largest), `ceteris-core::real` unit tests, and the workspace and release
goldens unchanged. Benchmark `ceteris-econ/benches/derivatives.rs`, one province and pop over
the ten P2 goods, 4-core cloud host under load 1.8 to 2.9: f64 0.86 to 0.92 us, `Dual<10>`
2.30 to 2.42 us, ratio 2.6 to 2.7 against the go number of 11 (break-even with forward
differences). Verdict: go.

- **Calibration-build budget:** a `Dual<10>` tick costs at most 11 times the release tick
  (the go number); a kernel over it is a regression.
- **Storage switch (D6, plan O3):** built in P9 (A2). Estimate, labelled: the spike converted
  about 40 `f64` sites of the PIGL kernel with its test and benchmark in about one agent-hour;
  the P2 tick path holds about 830 more (`ceteris-econ` systems, world, labour, production and
  `ceteris-trade`), about 21 hours of conversion, doubled to quadrupled for the state threading,
  the smoothed clip and rationing and the golden-scenario test: 40 to 80 agent-hours, 1 to 2
  owner-weeks at 40 hours each. That is inside ADR 0096's 3 owner-week share of ADR 0207's P9
  upper end (18 over six ADRs), so RFC 0313's 1.0 upper bound does not move.

Branch B (#224):

- `sbc_on_a_toy_model_with_known_posterior_has_uniform_ranks`: conjugate normal, `R = 1000`,
  `L = 99`, `B = 20`, chi-square p-value at least 0.01.
- `signature_terms_match_the_closed_form_on_a_linear_path`: two channels with slopes 0.5 and
  -2 over 10 steps, standardised; every term within 1e-12 of `b_i b_j T (T - 1) / 2` (level 2)
  and `b_i T` (level 1), `b` the standardised slopes and `1 / T` for time.
- `prior_predictive_matches_the_analytic_moments`: N(theta, 1) data, theta uniform on [0, 2],
  4000 draws; mean within 0.05 of 1, variance within 0.1 of 4/3. First run: mean 1.008, variance 1.302.
- `target_scale_adds_observation_and_discrepancy_variance`.
- `regime_scan_classifies_planted_paths`: 100 years annual; 15 crises gives crisis-prone; trend
  times exp(0.05 sin(2 pi t / 8)) plus noise sd 0.005 gives cyclical; trend plus noise sd 0.01
  (seeded) gives stable. First run: Fisher's g 0.404 on the cyclical path and 0.086 and 0.079
  on the stable ones, against the critical value 0.160 (m = 50).
- `regime_scan_flags_posterior_mass_near_a_boundary`: design spacing 0.1 on [0, 1], stable below
  0.5 and cyclical above; particles at 0.2 and 0.48 with weights 0.6 and 0.4 give 0.4.
- `stacking_puts_most_weight_on_the_true_model_in_a_toy_mixture`: two Gaussian variants, data
  from the first, weight on it at least 0.9 with 200 targets.
- `causal_validation_runner_recovers_a_planted_effect_in_a_toy_panel`: difference in
  differences on a toy panel with effect 1, estimate within two standard errors. Toy panel: 40
  units (20 treated) over 20 periods (10 pre), unit and period effects, a common factor with
  loadings in [0.5, 1.5], noise sd 0.1. Synthetic control and shift-share are held to the same
  rule.
- `fitted_hazards_reproduce_their_published_benchmarks_within_se` (B3).
- `lanes_off_reproduce_the_goldens`.

Branch C (#246, `specs/score/SPEC.md`):

- `scorer_reproduces_published_views_benchmark_scores_on_the_challenge_data`.
- `a_2010_origin_forecast_reads_only_data_released_by_then`.
- `scorer_refuses_2019_2024_targets_without_the_sealed_gate_flag_and_the_flag_writes_a_changelog_entry`.
- `bernoulli_toy_at_k_32_reports_a_standard_error_within_10_percent`.

Branch D (#226):

- `year_relabel_keeps_the_golden_hash`.
- `no_pack_table_read_after_t0_is_keyed_by_calendar_date`.

Branch E (#241, #242):

- `each_speed_parameter_hits_its_moment_within_the_pre_registered_tolerance`.
- `joint_block_check_reports_every_moment_and_fails_on_a_planted_break`.

Branch G (#225, #247):

- `replay_all_reproduces_observed_lever_paths_exactly`.
- `two_branches_differing_in_an_edit_that_misses_a_hazard_share_every_event`.

Built (#247, `tests/leave_one_region_out.rs`, ADR 0431):
`a_parameter_fitted_on_one_region_is_flagged_and_the_count_still_passes`,
`a_parameter_unstable_in_two_regions_fails`,
`an_estimate_outside_its_register_range_is_unstable`,
`fewer_than_seven_regions_is_incomplete_and_unassigned_countries_are_never_left_out`,
`a_parameter_held_at_its_full_sample_estimate_is_reported`,
`transfer_and_skill_are_judged_per_region`, `inconsistent_inputs_are_refused`, and
`the_runner_covers_every_ci_pack_country_once` (with `CETERIS_PACK`). The leave-out fits
themselves are the block calibrations of Branch E and the posterior of #224, on the full pack,
owner-side.

Branch H (published statistics) is 2.0+ (RFC 0375 D3); its tests leave this plan.

## Open questions

- Synthetic-control SE with few treated units: the unit bootstrap needs many; Arkhangelsky et al.
  (2021) use random-group placebos then, which need more control than treated units.
- Shift-share SE: HC1 ignores correlation across regions with similar shares; the exposure-robust
  SE of Adao, Kolesar and Morales (2019) is the candidate for the China-shock episode.
- Sobol indices on Philox draws rather than a low-discrepancy sequence: simpler, slower to
  converge; revisit if emulator-based indices need fewer evaluations. Lanes use a scrambled
  Sobol sequence because their points are few.
