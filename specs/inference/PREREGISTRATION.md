# P9 pre-registration

Status: registered 2026-11-30, before any calibration (Branch E) or hindcast (Branch G) run.
Issue #223; covers the acceptance of #242 and #247. Rules: spec 15.6, ADR 0107 (holdout split,
Monte Carlo error), ADR 0052 (scorecard), RFC 0314 (held-out register), held-out protocol in
[docs/research/held-out-validation-sources-2026-11-04.md](../../docs/research/held-out-validation-sources-2026-11-04.md)
section 3.

No metric, tolerance, statistic or target file in this document changes after the first score
it governs. A change before that score is an ordinary PR to this file; after it, an RFC that
records the old and new value and why (development laws, Right gate). A miss goes to Antonio
with the table; it is never tuned away.

## 1. Periods

| Period | Years | Use |
|---|---|---|
| Calibration | 2000-2010 | Estimation, block calibrations, leave-one-region-out |
| Selection (S) | 2011-2018 | Structure choice, ablation, stacking (ADR 0053), every pass rule in section 4 |
| Sealed (Z) | 2019-2024 | Read only by the scorer under the sealed-gate flag; scored once per phase gate, recorded in the changelog, never used to choose (ADR 0107) |

## 2. Rules for every score

1. **Monte Carlo error.** Every reported statistic carries its Monte Carlo standard error
   (binomial for shares and probabilities, batch means for quantiles and slopes; ADR 0107), with
   common random numbers across paired branches. Ensembles are K = 32 unless stated.
2. **Edge rule.** A pass is judged on the point estimate. When a band edge lies within two
   standard errors of it, the statistic is recomputed once in the lab profile at K = 256 and
   judged on that; the K = 32 value is reported beside it.
3. **Target files.** A score reads its target from a table built by `ceteris pack build` (or,
   for a literature moment, from this file). The SHA-256 of each built target table is entered in
   section 7 by the PR that first builds it, before its first score. The scorer (#246, #739)
   refuses a target table whose hash is absent from section 7 or differs from it.
4. **Literature values.** A literature target is quoted below only where its value was read in
   the source itself; the source and place are given. A value read only in a secondary summary is
   marked "to verify" and is reported, never used as a pass bound.
5. **Shortcuts.** Where the model statistic only approximates the data statistic, the
   approximation is written next to it and counts as a marked shortcut.

## 3. Price and wage speeds (#242)

Calibrated jointly in Branch E2 on the calibration period, US markets and labour cells, on the
full pack. Test: `each_speed_parameter_hits_its_moment_within_the_pre_registered_tolerance`.
Shock design and the price gap after a permanent shift: spec 15.2, ADRs 0424 and 0425.
Series, members, pooling, the Okun country set and the search: spec 15.2, ADRs 0432 to 0436.

| Parameter | Moment (data) | Model statistic | Pass band |
|---|---|---|---|
| P03a kappa1 | Monthly frequency of regular price change. Nakamura and Steinsson (2008, QJE): consumer prices excluding sales "9%-12% per month" (introduction, p. 1416); finished-goods producer prices 10.8% in 1998-2005 (p. 1418) | Calvo-equivalent frequency f = 1 - 0.5^(1/h), where h is the half-life in months of the price gap after a permanent 1% demand shift at a 2005 tick, from paired branches; median over US (province, good) markets | f in [0.09, 0.12] |
| P03b kappa2 | None in the literature; the register's moment is price volatility and autocorrelation | Half-life of the US goods-market inventory gap after a 10% inventory shock at a 2005 tick, paired branches | Finite and at most 24 months, and kappa1's band still met. kappa2 stays 0 (off) if kappa2 = 0 meets this. Structural bound, labelled estimate |
| P39 kappa_w | Slope of the Phillips curve on unemployment. Stock and Watson (2019) as quoted by Hazell, Herreno, Nakamura and Steinsson (2022, QJE; NBER WP 28005 p. 2): 0.67 for 1960-1983, 0.03 for 2000-2019q1 | Slope of annual US CPI inflation less expected inflation on the unemployment gap, pooled over ensemble members, calibration period | Negative, magnitude in [0.03, 0.67] |
| P40 delta_w | Grigsby, Hurst and Yildirmaz (2021, AER; NBER WP 25628 p. 3), job-stayers 2008-2016: base wage cuts 2.4% of workers (1.8% hourly, 3.6% salaried); "about one-third" with no nominal adjustment in a year | Among (cell, year) observations whose annual nominal wage change is negative in the paired delta_w = 0 branch, the share still negative at the calibrated delta_w. Data analogue: cuts over (cuts + zero changes) = 0.051 to 0.098 across the hourly and salaried figures. Shortcut: the data condition on realised non-raises, the model on notional cuts, and the model has no individual stayers | Share in [0.05, 0.10] |
| P41 eta | Okun coefficient. Ball, Leigh and Loungani (2017, JMCB; NBER WP 18668): United States -0.41 (levels equation, 1948-2011) and -0.45 (pp. 1-2, 6); across 20 advanced economies "most are spread between -0.23 and -0.54" (section V.A, p. 15) | Coefficient of the unemployment gap on the output gap, annual, both HP-filtered with lambda = 100 as in the source, calibration period, pooled over members; per country | US in [-0.55, -0.30]; at least 70% of the 20 advanced economies in [-0.54, -0.23] |

Reported, not pass rules:

- Phillips slope of Hazell et al. (2022), about 0.34 on the current unemployment gap per a
  secondary reading of their section 5.4: to verify in the paper before E2's first run; reported
  as a distance only.
- Gross job gains and losses (the register's moment for eta): BLS Business Employment Dynamics,
  seasonally adjusted, 2016q1-2026q1 outside 2020, gains 5.5% to 7.7% and losses 5.4% to 6.2% of
  private employment per quarter (release of 28 October 2026, table 2). Not a pass rule: the
  model's employer unit is the enterprise cell (spec 7, ADR 0026), so within-cell reallocation is
  absent and cell flows understate establishment flows by construction.
- Share of price changes that are decreases, about one-third in Nakamura and Steinsson (2008,
  abstract): not computable for a rule that moves every price every tick.

## 4. Out-of-sample scorecard (spec 15.4, ADR 0052)

Scored on S at every phase gate from P9, and on Z once per gate. Rolling origins 2005 and 2010
(Branch D), and 2019 and 2022 for Z, built under the sealed-gate flag (RFC 0533, set 2026-12-19
before any Z score), replay off and on (ADR 0241), runs on the observed current-account path labelled
conditional.

| Target | Metric | Benchmarks | Pass rule (S) |
|---|---|---|---|
| GDP growth, CPI inflation, unemployment by country, horizons 1 to 3 years | CRPS, log score, PIT, coverage of the 90% band; relative CRPS with the cross-section test per origin and the time-block t-test across origins (RFC 0526) | Random walk, AR(1), small VAR, IMF WEO (real-time vintage), their equal-weight combination | Per series: pooled 90% coverage in [0.80, 0.97]; median relative CRPS against AR(1) below 1 at the 1-year horizon |
| Bilateral trade by sector | PPML gravity coefficients, share RMSE | Gravity-only fit | The free-moment bands of spec 15.7 (ADRs 0364, 0365), not restated here |
| Subnational output and population | Log RMSE, Spearman | Country average | Spearman at least 0.7 |
| Shipping density by sea zone (P142, RFC 0528) | Spearman over zones of ensemble-mean tonne-km with the commercial AIS counts; log RMSE on the pooled held-out folds | Each zone's sea and canal edge length, split as ADR 0654 splits tonne-km | Spearman at least 0.7 and above the benchmark's |
| Commodity prices | Volatility and co-movement | Random walk | Reported |
| Migration, spreads and crises, emissions | Flow RMSE, distribution match, path match | AR(1) where defined | Reported |
| Regimes, coups, conflict | Hazards and frequencies by region, banded counts per decade | ViEWS | Reported; never specific events |

The comparison tests of the macro row (RFC 0526) run per variable and benchmark across
countries with both scores: the cross-section test once per origin and horizon, its p-values
read with Bonferroni across those origins and horizons (six on S), and the time-block t-test per
horizon with one block per origin. Neither is a pass rule; the time-block test is reported as
low-power.

Shipping density (RFC 0528, ADRs 0833 to 0836). Data: the commercial layer of the World Bank and
IMF Global Shipping Traffic Density (AIS, January 2015 to February 2021, one aggregate raster),
cells summed to sea zones by the zone holding each cell's centre; stationary ships count, a marked
shortcut. Folds: five, by the zone's H3 base cell (bits 45 to 51 of the index) mod 5; the operator
is fitted on four folds and predicts the fifth, and the log RMSE is taken over the five held-out
predictions pooled, over zones where data and prediction are positive, with the count of zero
zones; the benchmark's operator is the same form fitted the same way on edge length. S: the
model's mean annual tonne-km over 2015-2018 against the full raster, a marked shortcut. Z: the
whole window, once per gate under the sealed-gate flag, with the operator fitted in S. Ties take
average ranks. The 0.7 bound is the subnational row's; no published zone-level figure exists for
this observable.

Z uses the same metrics and rules; its result is recorded, and a Z miss is reported to Antonio,
never used to change structure.

Ensemble-spread spike (#779, ADR 0466), registered before it runs, K = 32 members, 2000 to 2010.
Go when all three hold: (1) on the full pack, pooled 90% band coverage of annual GDP growth, CPI
inflation and unemployment by country over 2005 to 2010 in [0.80, 0.97] for each series, with the
business-cycle processes and initial-data draws on, reported beside the priors-only figure;
(2) on the CI pack, the 90% interval width across members of the kappa1 demand-shift paired
effect (section 3) at most 1.5 times its priors-only width; (3) state and journal hashes of a
shocked member bit-identical across runs and thread counts. A no-go is recorded; the processes
are not rescaled to pass.

The T0 held-out checks on the 2000 equilibrium keep the metrics and tolerances of the held-out
protocol, section 3.3 (shares: ratio in [1/1.5, 1.5] for at least 70% of countries; levels:
Spearman at least 0.7; signs of welfare responses), and are blocking from P9.

Natural experiments (spec 15.5): each episode's benchmark estimate and its 95% interval are
entered in section 7 from the paper, with page, before the episode's first run. Pass: the
model's paired effect has the benchmark's sign and lies inside its 95% interval or within 0.5x
to 2x of its point estimate. The US-China 2018 bands of spec 15.7 take precedence for that
episode.

Episode tapes (RFC 0385): each tape is built from shock-side data only and its file and SHA-256
are entered in section 7 before the episode's first run; for an episode in Z, before the seal
opens. A Z episode is scored only under the sealed-gate flag, once per gate, like every Z score.
A benchmark that is not a calibration target stays an untargeted test inside the calibration
window. Where the paper prints no interval, the pass is the 0.5x to 2x band alone.

## 5. Leave-one-region-out (spec 15.7, #247)

Regions: the seven World Bank regions the pack assigns (ADR 0098; every country's in
`econ_countries.region`, ADR 0430): East Asia and Pacific, Europe and Central Asia, Latin America
and Caribbean, Middle East and North Africa, North America, South Asia, Sub-Saharan Africa.
Runner: `ceteris-calibrate::inference::loro` (ADR 0431; inference SPEC, Leave-one-region-out
runner).

Protocol, per region r, on the calibration period:

1. Re-estimate every free parameter (the block calibrations of section 6 and the posterior of
   #224) with region r's targets removed. A moment observed only in r (the US micro moments of
   section 3 when r is North America) is held at its full-sample estimate, and the table says so.
2. Run with the leave-r-out parameters and score region r on its own moments (section 3 where
   observed, Okun per country), its T0 held-out checks and its in-window CRPS.

Pass, each over the seven regions:

- **Stability:** every free parameter's leave-r-out estimate within a factor 1.5 of the
  full-sample estimate and inside its register range, in at least 6 of 7 regions.
- **Transfer:** every moment of region r that passes under the full-sample parameters still
  passes under the leave-r-out ones, in at least 6 of 7 regions.
- **Skill:** region r's in-window CRPS under the leave-r-out parameters at most 1.2 times its
  CRPS under the full-sample parameters, in at least 6 of 7 regions.

A parameter or region that fails is flagged in the scorecard as working only where fitted
(spec 15.7), whatever the count.

## 6. Joint block check (Branch E3)

Blocks calibrated separately: trade (the free moments of spec 15.7), price and wage speeds
(section 3), the HANK reference and intertemporal MPCs (ADR 0025, #218), balanced growth (#211),
hazards fitted outside the simulation (B3), and any block added later, which registers its
moments here before its first calibration run.

At each phase gate from the gate after #242 lands, and before the first hindcast run:

1. Each block's moments are scored in its own calibration run (the other blocks at their values
   at the time).
2. One joint run sets every block's calibrated parameters together: full pack, calibration
   period, K = 32, the same seeds as the block runs.
3. Every pre-registered moment of every block is rescored on the joint run and tabled: block
   value, joint value, difference, Monte Carlo error, band.

Pass: every moment inside its band in the joint run. A moment that passes in its block run and
fails in the joint run is a break: the Right gate fails and the blocks go back to calibration,
jointly. A moment within two standard errors of a band edge follows the edge rule of section 2.

Test: `joint_block_check_reports_every_moment_and_fails_on_a_planted_break` sets one block's
parameter away from its calibrated value after the block runs and requires the check to report
every moment and fail naming that block.

## 7. Target files and benchmark values

Entered by the PR that builds the table or reads the paper, before the first score. Empty means
not built; the scorer refuses it.

| Score | Target table or benchmark | SHA-256 or value, with source place |
|---|---|---|
| Section 3 moments | This file | The commit that registers it |
| Section 4, macro series | Real-time vintages per origin (#739) | |
| Section 4, trade | BACI and ICIO targets | |
| Section 4, T0 held-out | One table per `use = "validation"` source in `sources.toml` | |
| Section 4, shipping density | Commercial AIS counts per sea zone, from `wb-shipping-density` | |
| Section 4, natural experiments | One row per 1.0 episode of spec 15.5, below | |
| Section 5 | The section 3 and T0 tables, split by region | |

Natural experiments for 1.0 (RFC 0385). Model statistic, benchmark and pass as in spec 15.5;
an empty cell is not built.

| Episode | Benchmark, source and place | Value and 95% interval | Tape and its sources | Tape SHA-256 |
|---|---|---|---|---|
| China shock 2001-2007 (#814) | Autor, Dorn and Hanson, NBER WP 18054, Table 3 column 6 specification, re-estimated with commuting zones aggregated to US states on the replication data (openICPSR 112670) | State-level: not built. Context, not a bound: commuting zones -0.596 (s.e. 0.099), p. 16; exposure rise $1,839 per worker 2000-2007, p. 19 | WTO-accession tape: China's tariff path (WTO schedule CLII, WITS TRAINS 2001-2007), textile and clothing quotas ending January 2005, US PNTR from January 2002 sized by the NTR gap of Pierce and Schott (2016) | |
| US-China 2018 | Spec 15.7 bands (RFC 0350): Amiti, Redding and Weinstein (2019); Fajgelbaum et al. (2020) | Pass-through [0.8, 1.2]; welfare [-0.1%, -0.02%] of GDP | `crates/ceteris-calibrate/tests/data/benchmark/us-china-2018.shocks` (Fajgelbaum et al. 2020, Table I) | |
| 2022 energy shock, Z (#815) | Ruhnau, Stiewe, Muessel and Hirth (2023), Nature Energy, abstract: temperature-adjusted gas savings, second half of 2022, all sectors | 23%; no interval printed, pass 11.5% to 46% | Russian pipeline gas to EU entry points, monthly 2021-2022 (ENTSOG Transparency Platform); daily file `entsog-russia-eu-entry-physical-flow-2021-2022.csv`, summed to months by the reader; Greifswald has no data on the platform | `796ee0ecf5a1f11e8df4bc3706d0faab09717e51a3161fd7670c815511ff5f85` |

## 8. Held-out V2 facts (spec 15.3, ADRs 0467, 0469, 0470)

The V2 facts the model produces and is fitted to by nothing in it. A code here never appears in
sections 3 or 6, and every held-out code of the spec 15.3 V2 table is here (`ceteris-rows
check`). Facts the model is fitted to are targets in the spec table and are not scored here.

| Code | Model statistic | Data | Pass band |
|---|---|---|---|
| V7 | Per theta class, PPML of the class's data-state pair value on the dummies of the Eaton and Kortum (2002) distance intervals but the first, exporter and importer effects, pair-clustered (`ceteris_calibrate::held_out`, econ SPEC H2 held-out check b) | The same regression on the pack's 2000 BACI flows | None: the count of model coefficients within 2 data s.e. is reported. Counts were read at earlier refits, so a band set now would follow them |
| V9 | Change from 2000 to 2020 in the OLS slope of log population on log rank over urban provinces (settlement classes, #732), ensemble mean, K = 32 | GHSL GHS-POP epochs E2000 and E2020, the same provinces, registered as a `use = "validation"` source first | Entered with the statistic's urban threshold by the PR that wires #732, before its first score; not computable until then |
| V11 | Income elasticity of each PIGL category's spending, relative to manufactures, from pops' spending and income at the 2000 data state, pooled over countries | Comin, Lashkari and Mestieri (2021, Econometrica), relative income elasticities of agriculture and services: to verify in the paper | Entered by the PR that reads the values in the paper, before the first score (rule 4); reported as a distance until then |
