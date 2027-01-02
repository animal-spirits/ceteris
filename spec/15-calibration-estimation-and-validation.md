## 15. Calibration, Estimation and Validation

Parameters are set in three layers (data, literature priors, estimation), estimated on 2000-2010 with simulation-based Bayesian inference module by module, and validated out of sample on 2011-2024, including the model's responses to well-studied natural experiments.

### 15.1 Three-layer parameterization

This follows the data-driven ABM program: Poledna, Miess, Hommes and Rabitsch (2023) built the first ABM competitive with VAR and DSGE benchmarks in out-of-sample macro forecasting by initializing agents from national accounts, input-output tables and census data; Wiese et al. (2024) extended it to all 38 OECD countries with approximate Bayesian inference and beat both that model and AR(1) benchmarks out of sample.

1. **Data-determined**: initial populations, capital stocks, input-output coefficients, balance sheets, tax rates, borders, infrastructure, institutions. Not estimated.
2. **Literature-anchored**: structural elasticities with priors from published estimates. Estimated only within prior ranges.
3. **Free behavioural**: adjustment speeds, expectation weights, thresholds. Estimated. Target fewer than 60 in total (Section 17).

### 15.2 Estimation methods

| Method | Used for | Notes |
| --- | --- | --- |
| Modular calibration | Each module against its own targets, others held at data | Essential on one laptop |
| Method of simulated moments | Moments with clear targets (trade shares, unemployment, spreads, fertility) | Common random numbers across draws |
| Neural posterior estimation / ABC-SMC | Joint posterior of behavioural parameters | Simulation-based inference for ABMs as in Dyer et al. (2024), in Rust in `ceteris-calibrate` (ADR 0113); the networks are in-tree (ADR 0427); NPE is a mixture density network trained on one round of prior simulations (ADR 0492, ADR 0493) and carrying the Kennedy-O'Hagan discrepancy (ADR 0494); an observation is checked by MMD against the training summaries before its posterior is drawn (ADRs 0649 to 0651) |
| History matching with GP emulators | Ruling out implausible regions first | A few hundred runs; past the GP's bound of 2000 design points, a deep-ensemble neural surrogate (ADR 0804) |
| Gradient-based variational inference (after 1.0, ADR 0858) | Behavioural parameters, through forward-mode derivatives of the Rust core (ADR 0096) | Revisited when the derivatives reach the full 1.0 schedule, or when NPE fails SBC or the NPE and moment budget passes about 3,000 runs at the 60-parameter ceiling; checked then by SBC and against the NPE posterior. Same code as the golden runs; in Hamid et al. (2025) gradient-based variational inference reached in 300 evaluations a loss ABC had not reached in 30,000. Quera-Bofarull et al. (2025, arXiv 2509.03303) find automatic differentiation through agent-based models non-trivial because of discrete choices and sampling, which need surrogate gradients, and run the model in forward mode, whose memory does not grow with the run's length |
| Direct structural estimation | Parameters whose estimating equation the model nests: theta\_g (pooled, with directed-pair effects on MAcMap-HS6 good-level tariffs, a research estimate; ADRs 0503 to 0505), border frictions (P05) and mode cost ratios (P04) by PPML gravity on BACI; migration dispersion (P16) by PPML on bilateral migration flows; merchant coverage (P02) as wholesale inventories over sales (ADR 0489); the sovereign spread function (P21) as a default-onset hazard and a union spread regression (ADR 0490); Koijen-Yogo demand elasticities by their instrument | Outside the simulation (ADR 0022); frees the run budget for behavioural parameters |
| Multi-fidelity emulation and inference | Low-fidelity simulators (the European slice, gateway-coarsened worlds, short horizons) explore parameter space; full-globe runs correct them (Kennedy and O'Hagan 2000) | Cuts the number of full-globe runs the overnight budget must cover |

As built, the method of simulated moments is the E2 band search: simulated statistics against pre-registered targets under common random numbers, each speed fitted by coordinate bisection (ADRs 0424 to 0436); trade shares and fertility are fitted by direct structural estimation, not by simulated moments. Gradient-based variational inference is not built: ADR 0096 builds the forward-mode derivatives (#227), which reach only worlds with the policy, population, currency and anchor mechanisms off, and 1.0 builds no inference on them (ADR 0858). Multi-fidelity emulation is #1112 (ADR 0853).

**Calm runs (RFC 0648).** Several speeds together can make a run swing by itself where each alone is inside its stability region, and the run stays finite. In each decade of a run without a shock the standard deviation of inflation over a year is therefore at most the record's, in every economy that has one (Balatti 2020, 11 economies, 1999 to 2018); a small lasting cycle is allowed (ADR 1148). The draws of a fit are held to this over 100 years before they are used, and one that breaks it is dropped; the priors stay as they are (ADR 1149). The pack CI holds one run of 20 years at the default parameters to it (ADR 1150).

**Speed shocks (Branch E2).** kappa1's shock is one branch per US good with household demand, `econ.alpha.<US>.<g>` x 1.01 at January 2005, against one baseline under common random numbers; for each US market of the shocked good the gap is d_t - d_inf, d_t the shocked-minus-baseline log price and d_inf its mean over the last 12 months to December 2010, markets with |d_inf| below 1e-6 left out and counted, and the statistic is the median half-life over all of them (ADR 0424). kappa2's shock is one branch setting every US traded market's stock to 1.1 S at January 2005; the gap is (S - S\*)/S\* in the branch less the baseline's, and the statistic is the half-life of its median over those markets (ADR 0425). Half-lives come from the AR(1) coefficient through the origin, ln 0.5 / ln rho. The other three statistics read annual country series from each run: the consumption-weighted buyer price level of system 230 in the country's own currency, unemployment 100 (1 - L/LS) over its provinces, real output as each enterprise's output at its 2000 value added per unit, and expected inflation 1200 pi^e (the world expectation, a marked shortcut); annual values are calendar-year means (output the sum), inflation is on annual-mean levels, the Phillips slope uses 2001 to 2010 and the Okun coefficient 2000 to 2010 (ADR 0432). delta_w's share compares December-to-December nominal wage changes of US provinces, 2001 to 2010, in each member's run and its delta_w = 0 branch from tick 0 (ADR 0433). A member is an ensemble seed drawing every register prior except the five calibrated speeds; statistics pool all members' observations or markets, with batch-means Monte Carlo error per member and binomial error for the share (ADR 0434). The Okun share rule counts the 20 economies of Ball, Leigh and Loungani (2017, Table 5), a country missing from the pack counting as outside (ADR 0435). Each market runs kappa1 and kappa2 at their per-market caps (ADRs 0263, 0506) and each province kappa_w at its cap (ADR 0511), so every value the search tries keeps each market and each wage rule inside its stability region; kappa_w's box is 0.01 to 0.15 (ADR 0512). The search is coordinate bisection in rounds (kappa1, kappa2 tried at 0 first, kappa_w, delta_w, eta) on band midpoints inside the priors, at most 8 steps per parameter and 3 rounds at K = 32; a band out of reach at both ends of a prior is a recorded miss, and the edge rule then applies once at K = 256 (ADR 0436). The statistics stand as defined; their jumps on the fixture came from runs outside the region (ADR 0507).

**Compute budget on the MacBook (estimate to verify in P0).** A headless 25-year run on one core is targeted at 2 to 3 minutes; running 10 to 12 in parallel gives roughly 250 to 350 runs per hour, about 3,000 overnight. Calibration is planned around that number: emulators and modular steps first, joint inference last.

### 15.3 Validation ladder

| Level | Test | Pass criterion |
| --- | --- | --- |
| V0 | Accounting invariants, determinism, null-branch identity | Zero violations in CI |
| V1 | Equilibrium nesting: frictions off, ABM steady state vs analytical GE; long-run neutrality of a permanent nominal shock | Prices and flows within 1% where the uniqueness condition holds (ADR 0022); real allocations unchanged in the long run: with every bank's inflation target two points higher from month 24 on, every country makes within 1% of what it made without, twenty years later (ADR 1336); from P5, impulse responses to rate and transfer shocks as in the sequence-space HANK reference (ADR 0025): to a payment, within a tenth of what the model's own households give alone, with a lasting rise spent as surveys find; to a rate rise, in signs and timing (ADRs 1128, 1129 and 1134 to 1136) |
| V2 | Stylized facts | The held-out facts of the V2 table below, each within the band PREREGISTRATION.md section 8 registers; facts the model is fitted to are listed there as targets and are not validation (ADR 0467) |
| V3 | Out-of-sample 2011-2024 | See 15.4 |
| V4 | Natural-experiment replication | See 15.5 |
| V5 | Expert face validity | Structured review of baseline runs by economists and political scientists |

**V2 table (ADRs 0467, 0469, 0470).** Each stylized fact is one kind: a target (fitted or built in,
so not a test), a held-out test (produced by the model, fitted by nothing in it, scored under
PREREGISTRATION.md section 8), or not computable in 1.0. `ceteris-rows check` fails when a
held-out code is missing from section 8, or appears in a calibration section (3 or 6) there.

| Code | Fact | Kind | Basis |
| --- | --- | --- | --- |
| V6 | Gravity distance elasticity near -0.9 (Disdier and Head 2008) | target | Fitted per theta class through the epsilon scale s_c (ADR 0415); a free-moment gate (15.7) |
| V7 | Gravity distance profile over the six Eaton and Kortum (2002) intervals | held-out test | ADR 0415: the class's pair value on interval dummies, model against data |
| V8 | Zipf's law for city sizes | not computable | Cities are not agents in 1.0; the province is the finest population unit (23, settlement generation) |
| V9 | Change in the rank-size slope of urban provinces, 2000 to 2020 | held-out test | The 2000 distribution is an input (GHSL E2000), so only the change is held out; the settlement classes run behind `section.settlement`; the statistic is #2107 |
| V10 | Engel curves | target | Built in: PIGL with the pooled parameters of Alder, Boppart and Mueller (2022), weights inverted to data shares (ADR 0021) |
| V11 | Income elasticities by PIGL category against Comin, Lashkari and Mestieri (2021) | held-out test | Different form and sample from the PIGL source; weak as a model test, since the elasticities follow mostly from borrowed parameters |
| V12 | Pareto firm-size tails within cells (ADR 0026) | target | An input: the shape k of the entry-exit kernel (ADR 0202), behind `section.entry_exit` |
| V13 | Okun's law | target | P41 eta, PREREGISTRATION.md section 3 |
| V14 | Phillips-curve slope | target | P39 kappa_w, PREREGISTRATION.md section 3 |
| V15 | Beveridge curve | not computable | No vacancies in 1.0: matching (ADR 0177) is in 1.x (RFC 0207); u* is an ILOSTAT wedge |

### 15.4 Out-of-sample targets (2011-2024)

| Target | Source | Metric |
| --- | --- | --- |
| GDP growth, inflation, unemployment by country | National accounts, IMF and World Bank series | Rolling-origin forecasts vs AR(1) and VAR (as in Poledna and Wiese) |
| Bilateral trade by sector | BACI, ICIO | PPML gravity coefficients, share RMSE |
| Subnational output and population | Subnational output data, gridded population | Log RMSE, rank correlation |
| Shipping density by sea zone | World Bank and IMF Global Shipping Traffic Density, commercial layer (AIS, 2015 to February 2021) | Rank correlation against a network edge-length benchmark, log RMSE on five blocked folds of zones by H3 base cell; S on 2015-2018 model traffic (ADRs 0833 to 0836) |
| Commodity prices | Commodity price series (oil, food, metals) | Volatility and co-movement |
| Migration stocks and flows | UN migrant stock, flow estimates | Flow RMSE |
| Sovereign spreads, defaults, banking crises | Market data, crisis databases | Distribution match |
| Emissions and temperature | National inventories, observational records | Path match |
| Regime indices, coups, civil conflict | V-Dem, coup data, UCDP GED | Frequencies and hazards by region, not dates |

Forecasts are scored with proper scoring rules (CRPS) and interval coverage: a 90% ensemble band should contain the realized series about 90% of the time. A country's joint forecast of GDP growth, inflation and unemployment, all in percent, is also scored by the energy score and the variogram score of order 0.5, read side by side: the energy score sees the forecast's location and barely its dependence, the variogram score its dependence and not a bias shared by all three (ADR 0647). Both are fair ensemble estimators like the CRPS (ADR 0648; `ceteris_score::metrics`); the variogram score's is the U-statistic in place of the ensemble mean inside the square, so its expectation does not depend on the member count (ADR 0832). The log score, `-ln f(y)`, is reported beside the CRPS and is never a pass rule; an ensemble's comes from a Gaussian kernel density of its members with the rule-of-thumb bandwidth of R's `bw.nrd`, the members first rescaled about their mean so that the density keeps their mean and variance (ADR 0792). The benchmarks of the macro targets are Gaussian predictive distributions scored in closed form: a random walk, its mean the last value and its variance `h` times the mean squared first difference with nothing else estimated, and an AR(1) and a VAR(1) of the three headline variables fitted by OLS, with their estimates' uncertainty added to the forecast variance, each on the vintage the origin may read (ADR 0793); the IMF WEO point, given the root mean square of the WEO's past real-time errors at that horizon as its standard deviation, with the point's absolute error reported beside (ADR 0794); and the equal-weight mixture of these four (ADR 0795; `ceteris_score::benchmark`). BeforeIT.jl, the model of Poledna et al. (2023) under AGPL-3.0, is run apart from the workspace for Austria and Italy at each origin its data cover, and only its annual values on these definitions are kept, one row per member (ADR 0827; `ceteris_score::external`); its ensemble is scored by the model's own estimators beside the benchmarks, flagged as latest-vintage, and is never a pass rule (ADR 0828). Wiese et al. (2024) publish no forecasts, so they are cited and not scored (ADR 0826). The VAR's joint forecast of the three is scored beside the model's by the energy score, its two expectations taken over one fixed set of standard normal draws common to every forecast (ADR 0819), and by the variogram score with each pair's absolute moment in closed form (ADR 0820). The model's losses are compared with each benchmark's, per variable and horizon, across countries: per origin by the cross-section test of Qu, Timmermann and Zhu, whose null is equal expected loss given that year's common shocks, with Bonferroni across a variable's origins and horizons (ADR 0829), and across origins by their time-block t-test, one block per origin, reported as low-power and never a pass rule (ADR 0830; `ceteris_score::compare`). On one long loss series the tests are Diebold-Mariano with the small-sample correction of Harvey, Leybourne and Newbold against Student's t (ADR 0817) and Giacomini-White on a constant and the last known loss differential (ADR 0818); neither is on the scorecard, whose countries have two or three losses each (ADR 0831). Each test is refused where its variance is not positive. Political and military targets are scored on hazards and frequencies, never specific events. Validation also uses rolling origins: packs for 2005 and 2010, built by the code that builds the 2000 calibration pack, each run forward and are scored on S, so performance is judged across several starting points rather than one, as pre-registered (ADR 0849); packs for 2019 and 2022, built under the sealed-gate flag from what was released by 1 January of their year, give the sealed window its forecasts at horizons 1 to 3 years, scored by the same rules (ADRs 0845, 0846). A run's start year equals its pack's; a mismatch is refused (ADR 0813).

A forecast is scored against the first release of its outcome, with the score against the latest release reported beside it (ADR 0460). A run from an origin reads only releases dated on or before 1 January of the origin year, and the real-time benchmark is the last IMF WEO published by then (ADR 0462). Each origin pack takes the origin year's headline aggregates (GDP, prices, unemployment) from that year's real-time vintage where an open source holds it (OECD Original Release Data and Revisions Database, ALFRED for the US); the rest stay latest-vintage, are flagged, and are reported apart (ADR 0461). Targets in the sealed window 2019 to 2024 are read only under the sealed-gate flag, whose opening writes a changelog entry (ADR 0107; `ceteris_score::sealed`).

Runs on the observed current-account path (ADR 0100, S22) take the 2000 to 2024 imbalances as given, so their scores are conditional forecasts and are labelled so.

### 15.5 Natural-experiment replication

Each episode runs as a subset of replay (ADR 0241): the model is fed the historical shock and its response is compared with the published empirical estimate, at the model's resolution against a benchmark brought to it (ADR 0442). A tape is built from shock-side data only and frozen, with its hash, in the pre-registration before its first run; an episode in the sealed window is scored only under the sealed-gate flag (ADR 0443):

| Episode | Release | Model test | Empirical benchmark |
| --- | --- | --- | --- |
| China shock (2001-2007) | 1.0 | Cross-state slope of manufacturing employment per working-age person on import exposure per worker, US states, WTO-accession tape; national effect reported beside it | Autor, Dorn and Hanson (2013) re-estimated with commuting zones aggregated to states; Adao, Arkolakis and Esposito (2019) |
| 2018-19 US-China tariffs | 1.0 | Aggregate import-price pass-through and welfare (bands of 15.7) | Amiti, Redding and Weinstein (2019); Fajgelbaum et al. (2020) |
| 2022 energy shock | 1.0 | German natural-gas use, July to December 2022, against the run without the Russian supply tape | Ruhnau et al. (2023) |
| 2008 financial crisis | 1.x | Trade collapse and credit-crunch propagation; needs ADRs 0170, 0172, 0173 | Great Trade Collapse literature |
| COVID 2020 | 1.x | Sector output collapse and recovery, supply-chain shortages; needs ADR 0169 | Sector data 2020-2022 |

The financial sanctions of 2022 are P7 (2.0).

### 15.6 Guarding against overfitting

Targets, holdout periods and natural experiments are fixed in a pre-registration file before estimation; every tuned parameter is in the register; models with more free parameters must beat simpler variants on holdout scores, not in-sample fit.

A held-out file, one of a validation source classed H or R, is opened only by the scorer's library code, `ceteris_score::files`, through `heldout::open`, which checks the register, an H source's pre-registration and the pinned sha256; the checks that read such files are the scorer's tests; the econ checks score a scratch build by the revision's own builder (ADR 0796). `check-sources` fails when a held-out file's `read_by` lies outside `crates/ceteris-score/src/` (ADR 0797). A validation file whose source has no class, such as the gravity estimator's tariff input, is not held out (ADR 0798).

### 15.7 Accuracy and anti-overfitting

Accuracy comes first from how the model is fed and judged, second from targeted additions, and never from mechanisms that cannot prove their value out of sample.

**Free-moment gates.** From the P4 gate, the free moments of RFC 0350 are hard gates with fixed pass bands (ADRs 0364, 0365): H2 distance in [-1.1, -0.7], the PPML coefficient with exporter and importer fixed effects (like-for-like value -0.84, Yotov et al. 2016); UK welfare under hard and soft Brexit within 0.5x to 1.5x of Dhingra et al. (2017), like for like: the shock carries their future-integration term and is measured against an EU28 that keeps integrating, and a factor that would take a crossing below tau 1 stops it at 1 (ADRs 0549, 0551); Japan and EU27 welfare negative under costlier borders; ACR-IO with no wrong sign, median in [0.8, 1.25] and correlation at least 0.9; openness per class within 1.5x of ICIO; border x10 survives 1,500 ticks with index at most 1.07 and welfare within 0.5x to 2x of the ACR prediction, the index the world price index in the numeraire over its tick-0 value at its maximum over every tick (ADR 0765) and the welfare test the ACR-IO row's with the median ratio in [0.5, 2] (ADR 0766); US-China 2018 pass-through in [0.8, 1.2] into the US tariff-inclusive border price of Chinese goods (Amiti, Redding and Weinstein 2019: 0.995), not buyer prices, and welfare per unit of the case's Harberger scale H (US imports from China over US income at the base, times the US tariff change) in [-0.17, +0.30], the hull of Fajgelbaum et al. (2020) and Ju et al.'s (2023) wave 1, each with retaliation and divided by its own H, with the US buyer loss on goods from China and the change in US tariff revenue on them, per unit of H, in [0.60, 2.40] and [0.41, 1.62], 0.5x to 2x of Fajgelbaum et al. (ADRs 0842, 0843, 0844); PPML theta class spread at least 3; short-run trade elasticity in [0.5, 1.5] at the one-year horizon after the tariff change (Boehm, Levchenko and Pandalai-Nayar 2023: 0.76; the impact value is not the object), with long-run over short-run at least 1.5, from the gate after #200; the model's value is its own run of their projection (annual ex-tariff values, importer-good and exporter-good effects, top-10 partners dropped) after discriminatory tariff draws of half-width P199, paired against the baseline (ADR 0587), at one rate rho for every class (P53) set where the one-year over ten-year ratio equals theirs, P198 (ADRs 0586, 0588, 0589); S12 turns on only past this moment on the full pack and the gates of a default change (ADR 0590). S12 is off: at instant adjustment the full pack reads 7.835 at one year (main 2b546b1, 2026-12-06, #200), and the level is filed against P01, which keeps its sources (ADR 0637). Each band names its comparator (ADR 0517); the pass-through is scored on the border price, with the buyer-price proxy reported beside it (ADR 0518). A band moves only by RFC. Beside the gate results, the flagship report carries the tick map's stability radius at the calibrated state for the run's switch set (free-run perturbation of ln p over at most 600 ticks, with its resolution, the standard error of the mean log growth of the 40-tick windows of the second half; its sign, mode by good and country, and the share and ablation of each price-rule term, the ablations over 120 ticks) and a tick-length check (half the gains over twice the ticks, from 120), reported and not scored (ADRs 0471, 0472, 0572).

**Methods (no new mechanisms)**

- **Data assimilation.** For 1.0 every rolling origin starts from its origin pack's data state, a full re-initialisation, so forecasts start from data-consistent states and no state carries over from an earlier run (ADR 0482). Sequential filtering between origins, an ensemble Kalman or particle filter (sequential Monte Carlo for ABMs, as in Lux 2018) with each analysis step projected through the consistency solver (23.2) onto the invariants of 4.6, is 1.x; it returns when the 1.0 scorecard shows a metric degrading from the 2000 to the 2005 to the 2010 origin beyond its ensemble standard error.
- **Posterior ensembles.** Ensemble members draw parameters from the posterior, so reported uncertainty includes parameter uncertainty, not only shock noise.
- **Model discrepancy.** Calibration includes an explicit discrepancy term (Kennedy and O'Hagan 2001) so parameters do not absorb structural error.
- **Stacking across structural switches.** Plausible module alternatives (17.2) run side by side and are weighted by out-of-sample skill (Bayesian stacking).
- **Two-way scorecard.** Validation runs from each origin with replay off (unconditional) and on (conditional); replay with and without its policy family separates economic-mechanism error from policy-rule error (ADRs 0210, 0241).

**Targets: micro facts over macro paths**

Many independent, well-identified moments constrain the model better than a few aggregate series. Targets span several scales at once, following pattern-oriented modelling (Grimm et al. 2005), and a moment used as a target is never also a test. Each micro moment is one kind (ADR 0468):

| Moment | Kind | Basis |
| --- | --- | --- |
| Price-change frequency | target | P03a kappa1 on consumer and producer prices (PREREGISTRATION.md section 3); the frequency of posted export prices is the input P266 (ADR 1103) |
| Intertemporal marginal propensities to consume out of transfers | target | The HANK reference block (ADR 0025, #218; PREREGISTRATION.md section 6) |
| Job-finding and separation rates | not computable | No matching in 1.0 (ADR 0177 in 1.x, RFC 0207) and no source registered |
| Firm entry and exit rates | not computable | Until the BDS and Eurostat tables are in the pack, P219 is checked against Canada's 2000 to 2008 alone (10.8% new and 9.0% closed a year; ADR 1199): the kernel runs (RFC 0590) and the target is then of P219 and P220, a year's entrants and closures over the mean of its opening and closing firm counts, the BDS denominator; sources registered: Census BDS, Eurostat business demography, OECD SDBS business demography as complement (ADR 0495) |
| Survey inflation expectations | held-out test | The Coibion-Gorodnichenko coefficient of area expectations, 2011 to 2018, inside the Philadelphia Fed and ECB SPF coefficient's 90% interval (ADR 0487); the gain is fitted to the surveys over 2000 to 2010 only (ADR 0486); report-only until P9 (ADR 0496) |
| Exchange-rate pass-through by invoicing currency | report-only | The posted prices of 8.8 (ADR 1103), on the CI pack by `ceteris-calibrate`'s `pass_through` test, beside Gopinath (2015); a pass band waits for variable markups (P59) |

**Targeted additions**

- Wealth distribution per pop from distributional national accounts (World Inequality Database), for realistic spending heterogeneity and policy transmission.
- Competitive speculative storage for commodities (Deaton and Laroque), refining merchant inventories so food and energy price spikes are realistic.
- Cross-border bank claims (BIS locational banking statistics) to initialize foreign financial exposures.

**Benchmarks**

- Macro forecasts are scored against IMF World Economic Outlook forecasts as well as AR(1) and VAR baselines.
- Conflict hazards are scored against the ViEWS early-warning system (Hegre et al. 2019).

**Guardrails**

- **Ablation.** Every phase switches each module off and measures the change in out-of-sample skill; a mechanism that neither improves holdout scores nor passes a falsification test stays off by default.
- **Leave-one-region-out calibration.** Parameters are re-estimated without each world region and tested on it; parameters that only work where fitted are flagged. The regions are the World Bank's seven, which the pack records for every country (ADR 0430); the runner counts each pass rule over exactly those seven and reports a run with fewer as incomplete (ADR 0431).
- **Parameter freeze.** 2011-2024 data stays unseen until scoring.
- **Fuzz testing.** Random interventions and extreme shocks must never break invariants or produce non-finite values.
- **Documentation.** The model is described in the ODD protocol (Overview, Design concepts, Details; Grimm et al. 2020) so outsiders can review it. The user guide, methods and developer guide are one book under `docs/book/` (ADR 0476); `ceteris-rows check` fails on a missing page or a broken link in it (ADR 0477), and each library crate's count of undocumented public items only falls (ADR 0478).

**Excluded as bloat**

Named firms or individuals, sub-province geography, daily financial markets, power-grid dispatch, per-agent optimization, more sectors than the input-output tables, and LLM agents: each adds parameters faster than accuracy.

