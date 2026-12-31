# Score SPEC

Status: draft
Phase: P9 (Branch C1, first part; #246)
Design sections: [15.3, 15.4, 15.6, 15.7](../../spec/15-calibration-estimation-and-validation.md); RFC 0314 (held-out register and guard); plan `specs/p9/PLAN.md` Branch C

## Purpose

`ceteris-score` is the one library reader of held-out files, those of sources registered
`use = "validation"` and classed H or R (ADRs 0796, 0798), and the home of the scoring metrics.
It owns no simulation state, is never called by a run and adds no kernel (ADR 0353 does not
apply). No crate but `ceteris-cli` depends on it, so the pack
build and calibration cannot link a held-out reader (RFC 0314 D2, option C as the end state).
Its one dependent is `ceteris scorecard` (**Scorecard** below; #1486, ADR 0782).
Scores are report-only until P9 (RFC 0314 D3): a miss is a row in the report, never an error.

Real-time vintages (ADR 0052 as amended by ADRs 0460 to 0462, RFC 0390), the sealed
2019-2024 gate flag and Monte Carlo standard errors (ADR 0107) are here; both ADRs are accepted
(RFC 0375). The benchmarks and the log score are here too (RFC 0511); the scorecard does not use
most of them yet (#2093). Origin packs from real-time vintages are
built in the pack pipeline (#226).

## State components

None. A `Register` is read from `crates/ceteris-pack/config` (`sources.toml`,
`validation.toml`, `prereg.toml`).

## Equations

- **Open** (`heldout`). A file opens when its source has `use = "validation"`, the file is in
  `validation.toml` with a sha256, an H source has a `prereg.toml` entry with that sha256, and
  the cached copy's sha256 equals it. Only H scores are independent passes; R scores are
  cross-checks (research protocol, rule 5).
- **Held-out files** (`files`, ADR 0796). Each file of an H or R source is named only here and
  opened only by its reader, through **Open**, then parsed with the pack's reader of its format:
  `wdi_ppp` (WDI GDP at PPP, R), `wid` (WID wealth and income shares, H), `adb_mrio` (R) and
  `hmd` (named members of the HMD zip, R). `files.rs` is each one's `read_by`, and
  `check-sources` fails on a held-out `read_by` outside `crates/ceteris-score/src/` (ADR 0797).
- **CRPS** (`metrics::crps`), fair ensemble form (Ferro 2014), `m >= 2` members `x`, value `y`:
  `mean_i |x_i - y| - sum_ij |x_i - x_j| / (2 m (m - 1))`, the pair sum taken over sorted
  members as `2 sum_i (2i - m + 1) x_(i)`.
- **Variogram score** (`metrics::variogram_score`, ADRs 0648, 0832), fair ensemble form, order
  `p`, `m >= 2` members: per ordered pair `(i, j)`, `w_ij (a^2 - 2 a mean_k u_k + (S1^2 - S2) /
  (m (m - 1)))`, `a = |y_i - y_j|^p`, `u_k = |x_ki - x_kj|^p`, `S1 = sum_k u_k`,
  `S2 = sum_k u_k^2`, members sorted first. Unbiased for `sum w_ij (a - E U)^2` at any `m`; may
  be negative.
- **Quantile**: linear between order statistics (Hyndman and Fan 1996, type 7). The central
  `level` band is the `(1 - level) / 2` and `(1 + level) / 2` quantiles.
- **Interval score** (Gneiting and Raftery 2007): `(u - l) + (2 / alpha) (l - y)^+ +
  (2 / alpha) (y - u)^+`, `alpha = 1 - level`. **Coverage**: share of values inside their band,
  bounds included.
- **PIT**: mid-rank, `(#{x < y} + #{x = y} / 2) / m`.
- **Vintages** (`vintage`). A series is every release `(period, released, value)`, read from a
  CSV with header `period,released,value`; two releases of one period on one date are refused.
  `as_of(origin)` gives each period's last release dated on or before the origin (ADR 0462);
  `outcome(period)` gives the first release, scored, and the latest, reported (ADR 0460).
- **Sealed window** (`sealed`, ADR 0107). A period in 2019 to 2024 is refused by `as_of` and
  `outcome` without a `SealedGate`; `SealedGate::open` is the only constructor and first writes
  `### Sealed gate: <gate> (<date>)` at the top of the changelog's Unreleased section.
- **Monte Carlo error** (`metrics`, ADR 0107). Probability: `sqrt(p (1 - p) / K)`. Any other
  statistic: batch means, the statistic on 8 batches of K/8 members in seed order,
  `sd(batch values) / sqrt(8)`, K a multiple of 8.
- **Comparison tests** (`compare`, RFC 0521). Losses in time order, `d_t = model_t -
  benchmark_t`. Diebold-Mariano (ADR 0817): `V = g_0 + 2 sum_{k=1}^{h-1} g_k`,
  `g_k = sum_{t > k} (d_t - dbar)(d_{t-k} - dbar) / T`; statistic `dbar / sqrt(V / T)` times
  `sqrt((T + 1 - 2h + h (h - 1) / T) / T)`, two-sided p-value from Student's t with `T - 1`
  degrees of freedom. Giacomini-White (ADR 0818): `z_s = (d_s, d_{s-tau} d_s)` for `s > tau`,
  `n = T - tau`; `Omega = G_0 + sum_{j=1}^{tau-1} (1 - j / tau)(G_j + G_j')` with uncentred
  `G_j = sum_{s > j} z_s z_{s-j}' / n`; statistic `n zbar' Omega^-1 zbar`, p-value
  `exp(-W / 2)` (chi-square, 2 degrees of freedom). Each refuses a variance that is not
  positive (definite), a horizon of 0 or past the series, unequal lengths and a non-finite loss.
  Across countries (RFC 0526), `d_i = model_i - benchmark_i` in the caller's country order.
  Cross-section (ADR 0829; Qu, Timmermann and Zhu 2023, `Q^e`): `sqrt(n) dbar / sqrt(sum_i
  (d_i - dbar)^2 / n)`, two-sided p-value from the standard normal, `erfc(|s| / sqrt 2)`; refused
  below 10 countries. Time-block (ADR 0830; Qu, Timmermann and Zhu 2024): block `j` gives
  `R_j = sqrt(n_j) dbar_j`; statistic `sqrt(K) Rbar / s`, `s^2 = sum_j (R_j - Rbar)^2 / (K - 1)`,
  two-sided p-value from Student's t with `K - 1` degrees of freedom; refused below two blocks
  and for an empty block. Each refuses a variance that is not positive.
- **Joint Gaussian benchmark** (`benchmark::JointNormal`, RFC 0522). Energy score (ADR 0819):
  `mean_k ||mu + L z_k - y|| - (sqrt 2 / 2) mean_k ||L z_k||` over `m = 2^14` standard normal
  draws `z_k` from Philox at one fixed seed, `L` the covariance's Cholesky factor; a covariance
  that is not positive definite is refused. Variogram score (ADR 0820):
  `sum w_ij (|y_i - y_j|^p - E|X_i - X_j|^p)^2`, the expectation in closed form,
  `abs_moment(mu, s, p) = s^p 2^(p/2) Gamma((p + 1)/2) / sqrt(pi) e^-x M((1 + p)/2, 1/2, x)`, `x = mu^2 / (2 s^2)`, and above `x = 700`
  `|mu|^p sum_{k <= 8} C(p, 2k) (2k - 1)!! (s / mu)^(2k)`.
- **T0 checks** (RFC 0314 D3): per-country ratio model/data in `[1/1.5, 1.5]` for at least 70%
  of countries, with median, p10 and p90; Spearman on mid-ranks at least 0.7; log RMSE reported.
- **IO check** (`t0::io_check`, #500): per economy named by both, the foreign share of the use
  of the traded goods 0 to 6 (intermediate and final, `1 - home / total`, the pack's
  `HomeUse`) takes the ratio check; input coefficients `io[k][g]` (`CountryIo::io`), pooled over
  paired economies where both are finite, take Spearman. It passes when both pass.
- **MRIO reader** (`mrio`): a WIOD 2013 layout table (35 sectors `c1` to `c35`, final demand
  `F1` to `F5` per economy) summed onto the 10 goods. Labels are found, not taken at fixed
  offsets: the header row is the first with all 35 sector codes, economy labels carry across
  their block and down their rows, rows without a sector code are skipped, and a sheet without
  the header is refused. Mining (`c2`) counts in full for goods 1 and 2, as in the SEA reader.
  Output of a sector is its row sum over the intermediate and final columns. ADB economy codes
  that are not ISO map through `mrio::ADB_ISO`.

- **Scorecard** (`scorecard`, `ceteris scorecard`; spec 15.4, PREREGISTRATION.md sections 1, 2 and
  4; #1486). `ceteris scorecard --ensembles FILE --source ID [--cache DIR] [--sealed-gate NAME
  --date YYYY-MM-DD] [--out FILE]` scores the model's ensemble forecasts of the three headline
  variables and writes the report of **Report** (Markdown, to `--out` or standard output); it exits
  0 on a miss (RFC 0314 D3). `--ensembles` is a long CSV in the format of `external`
  (`origin,country,variable,year,member,value`), K members each. The outcome of a country and
  variable is the held-out file `<ISO3>_<variable>.csv` of source `--source` (`variable` as written
  in `--ensembles`), a vintage CSV, opened through **Open** from `--cache` (default the pack cache);
  a target that does not open is one miss row naming the refusal, and its forecasts are not scored
  (rule 3 of section 2). A forecast has horizon `h = year - origin + 1` and is scored when `h` is 1
  to 3 and its year is in S (2011 to 2018), or in Z (2019 to 2024) under `--sealed-gate`, which
  opens **Sealed window** for the gate named on `--date`. Z's forecasts at horizons 1 to 3 come
  from the 2019 and 2022 origins (RFC 0533, ADRs 0845, 0846); until their packs exist Z is empty.
  Per window and variable: coverage of the central 90% band, pooled over countries, origins and horizons, against the first
  release, with its binomial standard error and count, pass in [0.80, 0.97]; the median over
  forecasts at `h = 1` of the CRPS against the first release over the CRPS of the AR(1) benchmark
  fitted on the origin's vintage (`benchmark::ar1` on the run of consecutive periods of
  `as_of(origin)` that ends at its last period, forecasting the outcome year from that period),
  pass below 1; and, reported with no pass rule, the mean CRPS against the first and against the
  latest release and the mean PIT. A forecast whose year has no release is a miss row, and so is a forecast whose
  AR(1) cannot be fitted, for the relative CRPS only.

## System order

n/a: no systems.

## Invariants

| Invariant | Statement | Tolerance | Checked where |
|---|---|---|---|
| One reader | No crate but `ceteris-cli` depends on `ceteris-score` | exact | `tests/heldout.rs` |
| Register | Every held-out file in `validation.toml` resolves; a pack source is refused | exact | `tests/heldout.rs` |
| Scorer reads | Every held-out `read_by` is in `crates/ceteris-score/src/`, and no other file names a held-out file | exact | `ceteris-calibrate/tests/holdout_guard.rs`, `ceteris-pack/tests/check_sources.rs` |
| Order-free | Metrics sort members before summing, so member order does not change a score; batch means take seed order by design | exact | construction |
| No look-ahead | A run from an origin reads no release dated after it | exact | `tests/vintage.rs` |
| Sealed | No 2019-2024 value is read without a gate whose opening is in the changelog | exact | `tests/vintage.rs` |

## Parameters

None in the register. Tolerances are RFC 0314 D3's, also written in `prereg.toml`.

## Equilibrium nesting

n/a: no model equations.

## Test plan

Pass numbers fixed before the first run.

- `crps_of_a_uniform_ensemble_matches_the_closed_form`: 2000 grid members, within 1e-4.
- Quantile, interval score, coverage (90% band covers 0.9 within 0.01), PIT, ratio check at 70%,
  Spearman with ties, log RMSE: exact or within 1e-12 of hand values.
- MRIO and IO check (`tests/mrio.rs`): a two-economy table in the ADB layout gives the hand
  values of uses and coefficients exactly; a sheet without sector codes and a sector row
  before any economy are refused; a table against itself passes with ratio 1 and Spearman 1.
- Register: refusals for a non-validation source, an H file without pre-registration, a file
  outside `validation.toml`, a moved digest and a missing file; R is never independent; a miss
  renders as a row.
- Held-out checks (ADR 0796): `econ_heldout.rs` (real GDP against WDI at PPP, P160 and the
  pinned figures of the econ SPEC; wealth proxy against WID, report-only; both on a scratch build
  of the econ tables by the current builder), `hmd_life_tables.rs` (the source data),
  `mrio_adb.rs` (the built pack's `countries.arrow`). Each skips without its inputs and fails on
  any other refusal.
- `a_2010_origin_forecast_reads_only_data_released_by_then`: 2008 as revised by October 2009,
  nothing later; a release on the origin day counts; first and latest outcome.
- `scorer_refuses_2019_2024_targets_without_the_sealed_gate_flag_and_the_flag_writes_a_changelog_entry`:
  every sealed year refused as outcome and as origin input; the entry text exact.
- `tests/compare.rs`: both tests within 1e-12 (p-values 1e-10) of an independent numpy and
  scipy computation of the same formulas, Diebold-Mariano at `h` 1 to 3 and Giacomini-White at
  `tau` 1 to 3 (at `tau = 1` it equals `n R^2` of the uncentred regression of ones on `z`); a
  negative truncated variance and a singular moment variance refused; size at 5% under iid
  normal losses, 4000 replications, Diebold-Mariano at `T = 40` in [0.035, 0.065] and
  Giacomini-White at `T = 100` in [0.03, 0.08]. First run: 0.0473 and 0.0443. The panel tests
  (RFC 0526) within the same tolerances of the same computation, the cross-section test on 10 and
  12 countries and the time-block test on two and three blocks of unequal size; fewer than 10
  countries, one block, an empty block and a variance that is not positive refused; size at 5%,
  4000 replications, cross-section on 50 iid normal differentials and time-block at `K` 2 and 3
  of 50 countries each with a common shock per block as large as a country's noise, each in
  [0.035, 0.065]. First run: 0.0535, 0.0495 and 0.049.
- `tests/joint_benchmark.rs`: `abs_moment` within 1e-12 of mpmath on both branches, orders 0.5
  and 1.5; the variogram score of a correlated three-variable Gaussian within 1e-12 of mpmath;
  the energy score within 0.02 of the CRPS at one variable (sd 2), within 5e-3 of the closed
  form for `N(0, I_3)` at the origin, within 1% of a 4e7-draw simulation for the correlated
  Gaussian, bit-identical on repeated calls, and refused for a singular covariance.
- `tests/scorecard.rs`: on a register and cache built in the test, two countries and three
  variables, a hand computation of every row of one variable (coverage, relative CRPS, both
  mean CRPS, mean PIT) to the four decimals the report prints; a forecast with no release and a target outside the register
  each a miss row; a forecast outside horizons 1 to 3 or outside S not scored.
- `bernoulli_toy_at_k_32_reports_a_standard_error_within_10_percent`: p = 0.3, K = 32, 20 000
  replications; mean reported SE within 10% of the empirical sd, binomial and batch means.

## Open questions

- ADB MRIO's real file is not yet pinned (#758; its hosts are not reachable from the cloud
  sessions): the reader's layout, the economy codes and the 62-economy grid are verified at the
  first owner-side fetch.
- Closed (ADRs 0793 to 0795 and 0827): which benchmarks land in this crate and which run outside
  it (BeforeIT.jl is AGPL and never embedded).
