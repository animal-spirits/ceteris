# Research index

Every study behind a decision is listed here, newest first, the day it is written. A study may
live outside the repository (in the owner's private notes); the row is what
makes it findable. `cargo run -p ceteris-rows -- check` fails when `spec/` or `rfcs/`
links a study file under `docs/research/` that is not in this table. Studies outside the repository are listed here without a link.

Outcome names the rows the study fed. Rows before 2026-11-01 were rebuilt from agent memory at
the migration: the outcome lists the ADRs that memory mentions next to the study, which is a
superset of what the study decided.

| Date | Study | Outcome |
| --- | --- | --- |
| 2026-12-11 | [Capital by asset class: which classes, how long they take to build and how fast they wear out](capital-asset-classes-2026-12-11.md) | #534; the ten goods separate structures (Construction) from equipment; Koeva (2000) and Del Boca et al. (2008) give 24 and 6 months to build, PWT 2% and 15% a year depreciation; permit lag 0 until Doing Business is in the pack (#1186); on the CI pack `section.capital` keeps output within 0.25% and prices within 2.9% over ten years; RFC 0450, ADRs 0617, 0618, P204 to P208 |
| 2026-12-11 | [A cheaper block stability check: an Arnoldi screen before the power measurement](block-radius-krylov-screen-2026-12-11.md) | #1090; 13,490 radius passes of eight CI-pack members: shorter power runs and Arnoldi alone change decisions, a two-sided screen fails once on a non-normal map's Ritz overstatement (5.2e-2), a one-sided screen at 60 steps and a 0.015 band keeps every decision and reproduces the stored limits, 4.35 s against 90.2 s at the defaults; RFC 0447, ADR 0612 |
| 2026-12-11 | [Capital that pays for its goods: who buys the pipeline's inputs, and how big is the order](capital-stock-flow-2026-12-11.md) | #534; stock-flow closure from Godley and Lavoie and the agent-based SFC models: enterprises buy and finance the pipeline's goods, pops save the investment share; rescaling the other demanders raised prices 10%, a money-only order deflated 10%; money plus wages split by surplus keeps the toy world's output within 0.3% and prices within 2.4% over 20 years; RFC 0449, ADRs 0615, 0616 |
| 2026-12-11 | [P4 gate item 1: which UN vintage and which urban definition](p4-gate-un-targets-2026-12-11.md) | #1096; ADR 0335 names WPP 2022 while the pack reads WPP 2024, and names no urban definition; WUP 2025 grids the Degree of Urbanisation from GHSL inputs consistent with WPP 2024 totals (CC BY 3.0 IGO per its FAQ), the definition behind the model's settlement classes (ADR 0074; Dijkstra et al. 2021); proposes WPP 2024 and WUP 2025's cities plus towns and semi-dense areas, national-definition share reported; RFC 0446, ADRs 0610 and 0611 |
| 2026-12-10 | [Where the equilibrium comparison is written](reference-comparison-table-2026-12-10.md) | #1028; ADRs 0584 and 0608 flag outcomes in the UI and RFC 0434 has the CLI print them, but no workbench table holds the comparison, which analysis reads only through Arrow IPC; one row per (outcome, horizon, month) with the reading and ADR 0584's verdict, the ratio left to the reader, the unsettled state in the graded row's horizon and "still adjusting" in the ten-year row's verdict; RFC 0445, ADR 0609 |
| 2026-12-09 | [Gate item 6: reading the tariff comparison where the adjustment has settled](c4-settled-horizon-2026-12-09.md) | #1093; China output's flag (2.007 of the reference at month 144) closes geometrically, 1.317 at month 264 and 1.043 at 504; P195's ten years are the trade-elasticity horizon (Boehm, Levchenko and Pandalai-Nayar 2023), regional earnings and employment adjust longer (Dix-Carneiro and Kovak 2017; Autor, Dorn and Hanson 2021); proposes grading at the first five-yearly checkpoint where every ratio moved at most P197 / 4 and sits clear of the band edges, capped at month 504 (six half-lives of the initial drift), ten-year figure reported, UI "still adjusting"; RFC 0441, accepted by Antonio 2026-12-10, ADRs 0606, 0607 and 0608 |
| 2026-12-09 | [Labour's per-system cost since 2026-11-12: where it comes from and what lowers it](labour-cost-bisect-2026-12-09.md) | #1092; labour +278% to +448% over the 20% gate; bisect finds two steps, RFC 0408's central-difference slope (three target evaluations) and RFC 0423's local chain in each; callgrind: the chain is 90% of labour; rebuilding the province per call removed bit-identically by #1127 (labour -6.5% a call at 45 goods); the rest is intended; RFC 0442, ADRs 0600 and 0601; the steps measured on the cloud host do not carry to the Mac full pack (0.79 to 1.28 of the expected labour cost), so RFC 0443 measures a rebase's decision ratio on the gate's host, ADRs 0602 and 0603; RFC 0444 takes it per implementation step, ADRs 0604 and 0605 |
| 2026-12-09 | [The reference solver's Newton step: which line search](newton-line-search-2026-12-09.md) | #1037; the tatonnement fallback's base map diverges on the CI pack, so the baseline must come from Newton; monotone Armijo (scipy's default) stalls a reference test at 7e-8; nonmonotone Armijo (GLL 1986, memory 10) passes every reference test and solves the full pack's baseline by Newton (75 steps, its logged max-norm residual climbing from 3.95 to 5.28 first) and its tariff branch (28), where the step without a line search failed; RFC 0440, ADR 0599 |
| 2026-12-06 | [A block's gain scale where its stable range is not one interval](block-scale-stable-segment-2026-12-06.md) | #1050; at member 3's draws on the CI pack the block of cell 20 leaves the region between 0.45 and 1.15 of its gains and comes back, ADR 0267's bisection finds the upper boundary and the run sits at radius 1.0041; the first exit from 0 fails a money-anchored block at the defaults; the bisection's edge checked stable from the run's gains keeps every stored limit and brings member 3 to 1.0018; RFC 0439, ADR 0598 |
| 2026-12-06 | [Coupled-block limits off the default parameters: the prior members outside the region](block-limits-at-run-parameters-2026-12-06.md) | #1047, #1039; ADR 0267's limit is measured at the default kappa1 (the prior's lower end) and eta, so two of eight C4 members sit at block radius 1.031 and 1.025 on the CI pack, and member 3 runs a 34-month wage cycle (drift off, the tariff starts it from rest; its effect +2.2, reversed); measured at its own parameters the cycle goes (effect -0.53, the reference's sign); a finite default limit for every block is too tight (the edge there is the per-market one); RFC 0438, ADRs 0596, 0597 |
| 2026-12-06 | [The tariff comparison against a reference with no drift: what to hold equal](c4-drifted-reference-2026-12-06.md) | #1038; the initial drift (ADR 0103) carries the C4 mean-wage gap (0.620); drift off or a reference at the drifted fundamentals takes it to 0.85 or 1.008; without draws both agree within 1.1% at month 504; the drifted reference moves the failure to China output under the draws (2.007, #1041); RFC 0437, ADRs 0594, 0595 |
| 2026-12-06 | [The origin gain's block cap under the money-anchored rule](anchored-block-gain-cap-2026-12-06.md) | #1017; ADR 0562 caps a_o at the stock-flow block map's limit, which binds in 153 cells (default) and 1,456 (frictionless) on the CI pack; the anchored rule's own block map (ADR 0575) binds in no block there; E3 radius 1.0004 x/ 1.0009 with the old caps, 0.9996 x/ 1.0008 with the anchored ones; RFC 0436, ADRs 0591 to 0593 |
| 2026-12-06 | [How fast sourcing adjusts to a tariff: taking rho from the evidence](short-run-trade-elasticity-2026-12-06.md) | #200; the BACI fit fails because the trade war breaks Boehm, Levchenko and Pandalai-Nayar's design; rho by indirect inference in the model against their one-year over ten-year ratio 0.76 / 2.12 (theta-free), on their projection run on the model's flows, one rate for every class, S12 on only past 15.7's free moment on the full pack; RFC 0435, ADRs 0586 to 0590 (P198, P199) |
| 2026-12-06 | [The tariff experiment against the reference equilibrium: what to compare, when, and the pass criterion](tariff-reference-gap-criterion-2026-12-06.md) | #1020; outcomes over the world price index (V1); long run ten years after the edit (Boehm, Levchenko and Pandalai-Nayar 2023: 7 to 10 years); a frictionless nesting check at the toy zoo's 10%; frictions on, the reference effect in the CRN interval or the gap within 12.5% (the long-run elasticity range over its midpoint) with signs agreeing; floor provinces kept; RFC 0434, ADRs 0581 to 0585 (P195 to P197) |
| 2026-12-05 | [The stock term's stability region under the anchored rule and in coupled blocks](anchored-stock-term-region-2026-12-05.md) | #908; the anchored rule's single-market map is the stock-flow one at the cell's own gain, so its uniform kappa2 (SVN fuel alternates at 0.005) is fixed by the per-market cap; the cap does not bound the world in either rule: CHN fuel's block mode (same sign) starts between K 0.05 and 0.1 under the stock-flow rule and between 0.02 and 0.05 under E3; RFC 0432, ADRs 0573 to 0575 |
| 2026-12-05 | [Critical inputs: which input shortages cut output](critical-inputs-2026-12-05.md) | #1018; Pichler et al. (2022) survey shares (14.8% critical, 11.3% important of 3,230 WIOD pairs, electricity critical for 60%) applied at the ICIO industry grid by cost share, since at ten goods a threshold drops electricity; ten-good weight phi the flow-weighted mean rating, affine so the local chain keeps its solve; nests bit for bit when nothing is short; RFC 0433, ADRs 0576 to 0580 |
| 2026-12-05 | [The stability radius over 120 ticks: what it can resolve](stability-radius-window-2026-12-05.md) | #1012, #1013; the E3 CI-pack mode (local goods of LVA, SVN, MLT) grows 1.0004 a tick over 600 ticks and ends at 0.84 of its start; the off rule's 0.9996; 40-tick window means spread by sd 3.1e-3 (E3) and 6.2e-3 (off), so the 120-tick radius's standard error is 2.5e-3 to 5.1e-3, above P157 (2e-3); RFC 0431, ADR 0572 |
| 2026-12-05 | [E3 at border x1.1 on the full pack: the credit line on traded input orders](e3-credit-line-border-2026-12-05.md) | #999; cause: import-dependent provinces reach the line, output swings period 2 and stops at 0, and the stopped cells climb without bound (ledger overflow at f1e695fa; EU27 -2317.6% and G3 corr -0.653 before the wage floors); without the line x1.1 settles, G3 0 wrong, median 1.161, corr 0.985, EU27 -2.151%, and the fixture x10 ensemble keeps 31 of 32; RFC 0430, ADR 0571 |
| 2026-12-04 | [The wage floor with frictions on](frictions-on-wage-floor-2026-12-04.md) | #997; RFC 0429, ADRs 0569, 0570: the floor bounds ADR 0019's wage step after the clip and the rigidity, a rise to it unclipped; on the fixture with one province's A cut to a fifth the frictions-on run reaches the reference's root (1.3e-5 at 1,200 ticks, 1.56 without the floor) |
| 2026-12-04 | [The reference's labour closure where value added cannot pay a wage](labour-closure-nonemployment-2026-12-04.md) | #993; RFC 0428, ADRs 0566 to 0568 (P192): a floor at the value of non-employment, 0.47 of the base wage in local consumer prices (Chodorow-Reich and Karabarbounis 2016), with unemployment above the natural rate where it binds; on the CI pack the reference now solves border x3, x5 and x10 (384, 500, 531 of 1,340 provinces at the floor, unemployment concentrated in small open economies) |
| 2026-12-04 | [The reference solver past border x2.2: continuation, and where the branch ends](reference-border-continuation-2026-12-04.md) | #992; continuation with a tangent predictor and block-preconditioned corrector passes x2.2 and stops at x2.262 to x2.267 for x3, x5, x10; the branch ends near x2.28 where one Slovenian province's value added per unit and wage reach zero under the natural-rate closure (ln w fit exponent 1.0, not a fold); no equilibrium at x3, x5, x10; closure question #993; RFC 0427, ADR 0565 |
| 2026-12-04 | [E3 on the CI pack: the anchored gains past their stability limits](e3-anchor-gain-limits-2026-12-04.md) | #976; kappa_b and a_o uncapped past their J2 edges (kappa_b edge 2 / J_g, 0.173 to 0.352; measured 0.21 to 0.255); capped at P03d of their limits the E3 radius falls from 4.19 to 0.998 and x1 holds; x1.1 and x10 are E3's credit line (#985); RFC 0426, ADRs 0562 to 0564 |
| 2026-12-04 | [Border x10, anchor off: where the excess demand's money comes from](x10-anchor-off-money-2026-12-04.md) | #975; cause: market losses on unsold exports pass to pops as negative dividends, indebted pops stop spending and the counterpart money tracks the index (2,135 M0 against 1,917 at tick 460); three spikes (market overdraft, pop share capped, pay on sales) move the debt and still overflow; E1 completes with output 0; no 1.0 change, x10 stays a P5 criterion (ADR 0090) and becomes the A9 credit-limit acceptance run (#985) |
| 2026-12-03 | [The rational-expectations storage switch: model, shock size and solver accuracy](re-storage-switch-2026-12-03.md) | #227 A2; agriculture shock 0.021 annual (Gouel and Legrand, Table 2), 0.0727 a tick; no sd found for oil, coal or copper, so goods 1, 2 and 5 are computed at pack build; EGM with 32 nodes and 200 points: worst Euler residual 8.1e-4 (Gouel's 20-node reference 1.2e-3), ln E interpolation 8.0e-4; speculative stock 0.02 to 0.09 months against 1 to 3 months of cover; RFC 0419, ADRs 0535 to 0542; RFC 0421, ADRs 0546 to 0548 (the table and series of the pack-build sigma, #960) |
| 2026-12-03 | [Wage grid parameters: skill premium and sector switching](wage-grid-parameters-2026-12-03.md) | #733; 2000 premium tertiary over the rest 1.6 for high-income countries (EAG 2000 E5.1, eight countries, lane 1.33 to 1.83), about 2.2 elsewhere (estimate); ACM (2010) matched on gross outflow and long-run semi-elasticity: m 1, cost 3.48, omega 0.574 at 10 sectors; the side state cannot give sector incidence; RFC 0412, ADRs 0519 to 0524 |
| 2026-12-01 | [Stability of the wage rule, and why the #905 box diverges at high kappa_w](wage-rule-stability-2026-12-01.md) | #910; cause is the monthly wage rule overshooting past kappa_w Lambda_i = 2 (Lambda up to 7.6 on the CI pack, limit about 0.26; coupled block limit 0.236 at the defaults), not the price rule or the calibration; written proof; wage Phillips estimates give kappa_w 0.01 to 0.05 a month; RFC 0408, ADRs 0510 to 0513 (condition, per-province gain cap at P03d, P39 0.01 to 0.15, sawtooth detector) |
| 2026-12-01 | [Identification of the free parameters on the CI fixture](free-parameter-identification-2026-12-01.md) | Queue S2, #224, #805 (55 free in 1.0, 9 reach a run); on the fixture the E2 box mostly leaves the price rule's stability region and diverging runs make the statistics jump; inside it slopes are steady. RFC 0406 (per-market kappa2 cap, statistics kept), RFC 0407 (P148 held, target with finance). CI-pack rerun (#905): with the cap, kappa2 on still diverges at 20 of 32 points (block limit, #908), and kappa_w above 0.4 diverges (#910) |
| 2026-12-01 | [What players and critics value in economic and grand-strategy sims](economic-sim-player-research-2026-12-01.md) | Queue S3; spec 20 explainer, branch manager and Pedia confirmed; gaps filed: nested tooltips #899, goods balance view and exports #900, first divergence and edit preview #901, watch conditions and no headline score #902 |
| 2026-12-01 | [Comparable models against the RFC 0350 bands](comparable-model-benchmarks-2026-12-01.md) | Queue S1; no surveyed macro ABM validates trade; bands kept except US-China welfare, whose sign the literature does not settle (+0.02% to -0.14%): #896 (RFC, post-result, feeds RFC 0372); comparators named per band and pass-through scored on the border price, RFC 0411 (ADRs 0517, 0518, #897); ex-post sector benchmark #898 |
| 2026-11-30 | [Good-level tariffs for the direct theta per class: source and estimator](theta-tariff-source-2026-11-30.md) | #806; MAcMap-HS6 2001 the only open bilateral applied source with preferences (CC BY-NC-SA, fetch only, estimation only); pooled PPML with directed-pair effects; simple means of HS lines; RFC 0405, ADRs 0503 to 0505 |
| 2026-11-30 | [Cutting 1.0 free parameters to the cap: evidence for P02 and P21](free-dof-cut-2026-11-30.md) | #805; Census wholesale inventories over sales and EIA stocks for P02; BoC-BoE default onsets and De Grauwe-Ji union spreads for P21; RFC 0399, ADRs 0489 to 0491 |
| 2026-11-30 | [Inflation expectations per currency area: rule, gain and survey sources](expectations-per-area-2026-11-30.md) | #778; ECB SPF reusable with attribution, Philadelphia Fed SPF all rights reserved (closed-source-only), BLS CPI public domain; RFC 0398, ADRs 0484 to 0488 |
| 2026-11-30 | [Network-crate spike: burn, candle or an in-tree network](network-crate-spike-2026-11-30.md) | #764; all three deterministic across runs and 1/3/4 threads, licences pass; ranking (crates, build, lines) picks in-tree: 1 crate vs 152 (burn) and 129 (candle); RFC 0379, ADRs 0427, 0428 |
| 2026-11-30 | [Balanced-growth spike: labour step against the moving reference](balanced-growth-spike-2026-11-30.md) | #211; path solver broke Walras (pops paid 1/(1+n)^t of wages), fixed; after the fix tau 2 ticks frictionless, lag 0.5% at 0.25%/month: go; RFC 0376, ADR 0421 |
| 2026-11-30 | [Border x10 on the fixture is a knife-edge](x10-knife-edge-2026-11-30.md) | #673, #694 run 3; 7 of 18 neighbouring fixture states pass E3 x10, 1 money unit flips it; cause: dust at the island's dead markets (ADR 0341 trap) sets the E3 gap to +/-2; PPP spike 10 of 18; x10 numbers need an ensemble |
| 2026-11-30 | [HANK reference: spike and published checks](hank-reference-spike-2026-11-30.md) | #218, ADR 0025; go (four published checks pass, 1.1 s at 7 x 500 x 300); RFC 0374, ADR 0420 (difference step 1e-6) |
| 2026-11-30 | [Section switches with no path from a run](switch-inventory-2026-11-30.md) | #629, RFC 0373, ADRs 0417 to 0419; all 12 EconWorld switches are test-only (11 kernels unwired against a cap of 3); wiring issues #729 to #734 |
| 2026-11-30 | [US-China 2018 welfare sign: economics, not accounting](us-china-welfare-sign-2026-11-30.md) | #709, RFC 0370 D1; trade envelope (no income read) also gives a US gain: long-run optimal-tariff terms of trade, 70% third-country; no rebate bug; first-order residual open, below the sign (CI pack) |
| 2026-11-30 | [Hard and soft Brexit band misses at the #684 fit](brexit-band-misses-2026-11-30.md) | RFC 0370 (accepted, ADRs 0549 to 0551); shock omits the integration term, gap is services and base year; outcome 2026-12-03 (#560): both in band against the integrating baseline (#944), the "still miss" estimate wrong |
| 2026-11-30 | [Border x10: why output does not restart](x10-restart-2026-11-30.md) | #216; cause: clip asymmetry of ADR 0106 (0.1 non-storable vs 0.3 storable) keeps local goods at VA < 0, Leontief chain stops their users; one clip recovers output, no panic in 200 ticks (CI pack); RFC 0371 accepted, ADRs 0543, 0544 (A and A, Antonio, 2026-12-03) |
| 2026-11-30 | [Border x10 ledger panic, trace](x10-ledger-panic-2026-11-30.md) | #216; cause: tick-0 VA < 0 shuts import-dependent sectors, default rule then clips up 1.35x per tick at Q = 0 until i64 overflow (tick 56); why output does not restart at VA > 0 open |
| 2026-11-29 | [Held-out per-class H2 at the d5e2 fit](h2-held-out-classes-2026-11-29.md) | #700; RFC 0369, ADR 0415 (D1 per-class s_c); classes 0 to 2 one-epsilon compromise, class 4 capped by its share |
| 2026-11-30 | [ADR 0228 x10 collapse mechanism](p5-bop-collapse-mechanism-2026-11-30.md) | per-currency anchor breaks the layer; world anchor restores baseline; island zero output (ADR 0341) blocks the gate |
| 2026-11-28 | [ADR 0228 gate run](p5-bop-gate-2026-11-28.md) | no-go twice: own-past anchor output 0.8867 < 0.9 (index 1.0522 passes); PPP anchor (RFC 0367) index 1.4946, mainland collapse after tick 340 |
| 2026-11-26 | [P5a external-balance price spike](p5-bop-price-spike-2026-11-26.md) | no-go for the proxy tested; RFC 0365 not built |
| 2026-11-24 | [RFC 0350 bands at the fitted epsilon and theta_2](rfc0350-bands-fitted.md) | #668; Brexit, US-China welfare and x10 miss; E3 run not scorable |
| 2026-11-16 | [Non-commercial data audit for any paid build](paid-build-licence-audit-2026-11-16.md) | #231; verdicts in sources.toml |
| 2026-11-12 | [Electricity generation by country after Ember](electricity-source-after-ember-2026-11-12.md) | RFC 0348 (accepted); ADR 0358 |
| 2026-11-10 | [P5 E3: island money sink at x10](p5-e3-island-money-sink-2026-11-10.md) | RFC 0341 (accepted, spike no-go) |
| 2026-11-10 | [P5 E3: spike of RFC 0341 D1 and D2](p5-e3-d1d2-spike-2026-11-10.md) | no-go; RFC 0341 not built |
| 2026-11-10 | [P5 E3: why the mainland dies at x10 under the credit limit](p5-e3-mainland-deflation-2026-11-10.md) | root cause: anchor index; fix go; RFC 0342 (accepted) |
| 2026-11-10 | [P5 E2 spike: bounded price gap at zero output under the money anchor](p5-e2-zero-output-step-spike-2026-11-10.md) | ADR 0340, 0341 |
| 2026-11-10 | [P5 price-anchor spike: money anchor and good-level term on the fixture](p5-price-anchor-spike-2026-11-10.md) | ADR 0338, 0339 |
| 2026-11-04 | [Open substitute for WID 2000 wealth-bracket shares: candidate sources and licences, US DFA anchor, lognormal proxies from the income Gini](wealth-shares-open-2026-11-04.md) | ADR 0311, 0312 |
| 2026-11-04 | Tick speed profile and brainstorm: 148 ms single-thread against 43 ms at 14 threads, serial sections and T2b per-good imbalance, 23 ranked ideas by determinism class; project files tick-speed-brainstorm-2026-11-04.md | RFC 0287; ADR 0294 to 0298 |
| 2026-11-01 | Why PWT 11 and WDI disagree on 2000 price levels (ICP 2011 backcast vs PWT's 1996/2005 benchmarks), the corrupt archive PA.NUS.PPPC.RF file, and an enforceable variant of ADR 0098's real GDP check; project files research/pwt-wdi-price-levels-2026-11-01.md | RFC 0282 D8, D9 (ADRs 0289, 0290); RFC 0380 (ADR 0429, the basis in the pack) |
| 2026-11-01 | Storage-on frictionless V1 misses of ADR 0280: cause (Q = 0 bang-bang steps at stored origins), fix screen of six rounds, local-goods trap (project files, `storage-misses/storage-on-frictionless-v1-2026-11-01.md`) | RFC 0286 (deferred) |
| 2026-11-01 | [Filling the Eurostat 2000 manufacturing gaps for ADR 0275 (DK, CZ, HU, NO, BG, SI, FI, PT): coverage measured, replacement sources and licences](eurostat-2000-mfg-gaps-2026-11-01.md) | ADR 0287 |
| 2026-10-31 | 2026-10-31 explainer of how energy/electricity are modelled and tie to state, companies, construction | ADR 0028, 0034, 0035, 0084, 0095, 0122, 0171, 0178 and more |
| 2026-10-31 | Plan for the ADR 0271 50-goods pack (P4): B09 local, 7 theta classes, manufacturing spread by plants+census+RAS, goods count as pack value | ADR 0023, 0248, 0271, 0273, 0274, 0275 |
| 2026-10-31 | 2026-10-31 brainstorm of other Ceteris-like side projects for Antonio | none recorded |
| 2026-10-30 | 2026-10-30 thread "Make the app blazingly fast" (plus "fearlessly concurrent"): Mac probe numbers, ranked app/sim recs, doc link, open items | none recorded |
| 2026-10-30 | 2026-10-30 audit of econ core fidelity to its literature, all 41 alterations since the 23 Oct DESIGN snapshot, and design drift | ADR 0092, 0093, 0094, 0101, 0106, 0112, 0200, 0247 and more |
| 2026-10-30 | Which UI mocks the native Slint+wgpu app can build (built/easy/effort/hard), with Slint 1.18.1 limits found in its source | ADR 0137, 0244, 0248, 0250, 0255 |
| 2026-10-30 | Which UI mocks the native Slint+wgpu app can build (built/easy/effort/hard), with Slint 1.18.1 limits found in its source | ADR 0137, 0244, 0248, 0250, 0255 |
| 2026-10-30 | 2026-10-30 flavour round three: 28 Paradox visual/notice/tooltip/sound cues as patterns, tagged 1.0 vs 2.0+, effort, native feasibility | ADR 0118, 0137, 0188, 0242, 0244, 0251, 0252 |
| 2026-10-30 | 2026-10-30 Polish Bench artifact: 34 small UI/UX polish touches (micro-interactions, tickers, unit chips, tooltips, keys, toasts, sound limits) with Slint feasibility and cost | ADR 0137, 0252, 0258, 0260, 0261, 0262 |
| 2026-10-30 | ADR 0248 (PR #88, 2026-10-30) re-estimates 0207 after ADRs 0208-0247 | ADR 0207, 0208, 0227, 0233, 0241, 0242, 0247, 0248 and more |
| 2026-10-30 | Phone-friendly roadmap timeline artifact (2026-10-30): phases pre-P3 to R, gate windows, risks, 2.0+ | ADR 0248, 0252, 0254, 0255 |
| 2026-10-30 | 2026-10-30 design for real royal houses, claimants, emergent restorations and a claimant seat | ADR 0066, 0139, 0183, 0189, 0190, 0192, 0195, 0222 and more |
| 2026-10-30 | 2026-10-30 research on making the native Slint+wgpu app look polished: plan, crate verdicts, Slint gaps, open cards | ADR 0137, 0260, 0261 |
| 2026-10-30 | 2026-10-30 explainer of war and territory occupation (artifact link) and two gaps decided and recorded as ADR 0245 (#86) | ADR 0115, 0145, 0147, 0149, 0154, 0165, 0166, 0190 and more |
| 2026-10-30 | 2026-10-30 research on wars 2000-2025 and organic conflict-onset design | ADR 0110, 0253, 0254 |
| 2026-10-29 | 2026-10-29 feasibility of a Total-War-like battle/tactics companion for Ceteris war (2.0+) | ADR 0146, 0147, 0149, 0166 |
| 2026-10-29 | 2026-10-29 naming shortlist for the city, space and battle companion games | none recorded |
| 2026-10-29 | 2026-10-29 brainstorm on running forward from 1 Jan 2000 data only (no shock/policy tape in default runs), six open decisions D1-D6 | ADR 0035, 0051, 0052, 0062, 0179, 0206, 0210, 0229 and more |
| 2026-10-29 | 2026-10-29 flavour round two, "instrument" register: 39 ideas tagged 1.0/1.x/2.0+, artifact link, open picks | ADR 0240 |
| 2026-10-29 | 2026-10-29 space brainstorm (satellites as infrastructure, launch as granular industry, military space, debris commons) and proposed slotting | ADR 0075, 0136, 0153, 0203, 0206, 0215, 0239 |
| 2026-10-29 | 2026-10-29 brainstorm of "Hohmann", a hard-science space colonization companion game coupled to Ceteris | ADR 0223, 0225 |
| 2026-10-29 | Catalogue of all Ceteris UI surfaces (373 map modes, overlays, panels, screens), tagged decided/mocked/new and by version | ADR 0118, 0124, 0144, 0157, 0159, 0187, 0207 |
| 2026-10-28 | 2026-10-28 brainstorm on fully editable government administration and land division (open partition registry + body/competence primitive) | ADR 0068, 0115, 0129, 0136, 0190, 0191, 0194, 0195 |
| 2026-10-28 | 2026-10-28 art/sound direction proposal for Ceteris (artifact link, four options, recommendation, open choices) | ADR 0065, 0125, 0137, 0140, 0144 |
| 2026-10-28 | 2026-10-28 follow-ups on the Ceteris art page: pattern plates, atlas details, local standards (ADR 0141), UI interactions and sound default | ADR 0137, 0140, 0141 |
| 2026-10-28 | 2026-10-28 audit of non-economic design gaps (product, engineering, release, governance) ranked against lean 1.0 | ADR 0050, 0128, 0137, 0167, 0182, 0197, 0208, 0209 and more |
| 2026-10-28 | 2026-10-28 bold-ideas brainstorm doc (32 ideas, deduped vs DESIGN/ADRs/research docs, tagged cost and economy-only 1.0 fit) | ADR 0096, 0116, 0135 |
| 2026-10-28 | 2026-10-28 survey of 20 mechanics from other games (deduped vs DESIGN, ADRs 0001-0144, research docs) | ADR 0001, 0017, 0020, 0096, 0144, 0155, 0164 |
| 2026-10-28 | 2026-10-28 character system | ADR 0066, 0139, 0142, 0183, 0186, 0187, 0188 |
| 2026-10-28 | 2026-10-28 character system | ADR 0066, 0139, 0142, 0183, 0186, 0187, 0188 |
| 2026-10-28 | 2026-10-28 character system | ADR 0066, 0139, 0142, 0183, 0186, 0187, 0188 |
| 2026-10-28 | 2026-10-28 feasibility of a hardcore city-builder companion coupled to Ceteris | ADR 0074, 0115, 0137 |
| 2026-10-28 | 2026-10-28 feasibility of a hardcore city-builder companion coupled to Ceteris | ADR 0074, 0115, 0137 |
| 2026-10-28 | 2026-10-28 feasibility of a hardcore city-builder companion coupled to Ceteris | ADR 0074, 0115, 0137 |
| 2026-10-28 | 2026-10-28 deep dive on modelling companies/firms in Ceteris | ADR 0026, 0030, 0089, 0170, 0171, 0172, 0189, 0200 and more |
| 2026-10-28 | 2026-10-28 construction/capital-formation proposal (time to build, construction capacity, named projects) vs Vic3/EU/HOI | ADR 0020, 0112, 0160, 0196, 0198, 0200, 0203, 0204 and more |
| 2026-10-28 | 2026-10-28 assessment of Ceteris vs Dwarf Fortress (Antonio's goal: "the DF of grand strategy") | none recorded |
| 2026-10-28 | 2026-10-28 benchmark of P2 econ core vs trade papers and ICIO data | ADR 0092 |
| 2026-10-28 | 2026-10-28 exploratory brainstorm of HOI-style equipment designers / Vic3 production methods for war (2.0) | ADR 0146, 0165, 0166, 0201, 0203 |
| 2026-10-28 | 2026-10-28 review of how Ceteris models financial markets (DESIGN 9.7-9.14 vs lean 1.0) | ADR 0025, 0040, 0042, 0043, 0111, 0172, 0176, 0202 and more |
| 2026-10-28 | 2026-10-28 audit of what Ceteris does not model, what is exogenous but could be endogenous, and unused datasets (artifact link, top picks) | ADR 0001, 0089, 0111, 0144, 0167, 0182 |
| 2026-10-28 | 2026-10-28 design note on culture/language/religion change, assimilation and mass atrocities (artifact link, proposals, pending cards, ADR numbers) | ADR 0055, 0058, 0110, 0154, 0207, 0208, 0209, 0210 and more |
| 2026-10-28 | Keyboard-first interaction brainstorm (vim mode, standard keymap, palette, query language, terminal mnemonics, automation, natural language) | ADR 0113, 0125, 0155, 0188 |
| 2026-10-28 | 2026-10-28 proposed rule for Ceteris major versions (each relaxes one ceteris paribus), 1.0-4.0 ladder, and the open 1.0-scope conflict | ADR 0005, 0029, 0036, 0038, 0076, 0107, 0121, 0130 and more |
| 2026-10-28 | 2026-10-28 proposed rule for Ceteris major versions (each relaxes one ceteris paribus), 1.0-4.0 ladder, and the open 1.0-scope conflict | ADR 0005, 0029, 0036, 0038, 0076, 0107, 0121, 0130 and more |
| 2026-10-28 | 2026-10-28 proposed rule for Ceteris major versions (each relaxes one ceteris paribus), 1.0-4.0 ladder, and the open 1.0-scope conflict | ADR 0005, 0029, 0036, 0038, 0076, 0107, 0121, 0130 and more |
| 2026-10-28 | 2026-10-28 proposal for pop wellbeing, approval vs legitimacy, vote intention, legislative bill voting (doc link, recommended defaults, open decisions) | ADR 0065, 0129, 0139, 0164, 0183, 0189, 0191, 0194 and more |
| 2026-10-28 | 2026-10-28 answer to "won't dictatorships be easier/more fun than democracies" | ADR 0065, 0153, 0162, 0183, 0186, 0192, 0193, 0194 and more |
| 2026-10-28 | 2026-10-28 check of ms-per-tick targets vs Paradox/Civ late-game slowdown | ADR 0208, 0212, 0223, 0226, 0232, 0234, 0235, 0236 |
| 2026-10-28 | 2026-10-28 design note on hourly war ticks (HOI-style), other time mechanics, and sim/render decoupling for smooth speed and stable fps | ADR 0145, 0149, 0188, 0208, 0209 |
| 2026-10-28 | Ceteris UI mockup artifacts (Iberia main screen, 46-board screens canvas) and the design choices they assume | ADR 0049, 0116, 0117, 0118, 0119, 0122, 0124, 0137 and more |
| 2026-10-28 | Ceteris UI mockup artifacts (Iberia main screen, 46-board screens canvas) and the design choices they assume | ADR 0049, 0116, 0117, 0118, 0119, 0122, 0124, 0137 and more |
| 2026-10-28 | Ceteris UI mockup artifacts (Iberia main screen, 46-board screens canvas) and the design choices they assume | ADR 0049, 0116, 0117, 0118, 0119, 0122, 0124, 0137 and more |
| 2026-10-28 | 2026-10-28 HOI3-style-but-deeper war/military design breakdown for P7 (artifact link, key choices, build order W0-W10, open decisions) | ADR 0115, 0145, 0154, 0155, 0164, 0165, 0166 |
| 2026-10-28 | 2026-10-28 HOI3-style-but-deeper war/military design breakdown for P7 (artifact link, key choices, build order W0-W10, open decisions) | ADR 0115, 0145, 0154, 0155, 0164, 0165, 0166 |
| 2026-10-28 | Multi-window support and external/local API assessment (2026-10-28): doc link, recommendations, ADRs pending Antonio's go | ADR 0113, 0135, 0188, 0196, 0197 |
| 2026-10-27 | Provider-page licence check of ~60 ADR-planned sources and flagged pack items (2026-10-27) | none recorded |
| 2026-10-27 | Antonio wants sub-province territorial change (esp. for the game) | ADR 0113, 0114, 0115, 0190, 0249, 0251 |
| 2026-10-26 | World-model assumption audit report (all domains) for Ceteris, 2026-10-26, with top risks and cheap fixes | ADR 0027, 0033, 0036, 0091, 0098, 0111, 0112 |
| 2026-10-26 | 2026-10-26 audit of all 111 Ceteris ADRs for conflicts/duplicates | ADR 0015, 0022, 0023, 0026, 0027, 0028, 0029, 0032 and more |
| 2026-10-26 | 2026-10-26 follow-up survey ranking frontier speed/memory techniques against the Task 19 benchmark | ADR 0053 |
| 2026-10-26 | 2026-10-26 comparison of Ceteris's planned/built econ engine against Victoria 3 (patch 1.14) and EU5 | ADR 0049 |
| 2026-10-25 | Where the Ceteris P2 economic model lives (p2-econ branch) and the 2026-10-25 spec review's key findings | ADR 0023, 0026, 0027, 0029, 0088 |
| 2026-10-25 | 2026-10-25 survey of speed/memory techniques for the economic core vs determinism rules | ADR 0017, 0024 |
| 2026-10-24 | Antonio's framing of Ceteris as a deeper, less gamey Paradox game, and the sim/game boundary agreed in discussion | ADR 0089, 0103 |

## Other studies

Studies copied from the project's shared folder on 2026-11-12, by file:

- [C7-LITERATURE.md](C7-LITERATURE.md)
- [b7-storage-bounds.md](b7-storage-bounds.md)
- [0270-extraction-column-for-rent-economies.md](0270-extraction-column-for-rent-economies.md)
- [0263-price-gain-cap-draft.md](0263-price-gain-cap-draft.md)
- [kappa-study-README.md](kappa-study-README.md)
- [battle-companion-2026-10-29.html](battle-companion-2026-10-29.html)
- [blind-spots-2026-10-28.html](blind-spots-2026-10-28.html)
- [borrowed-mechanics-2026-10-28.html](borrowed-mechanics-2026-10-28.html)
- [ceteris-brainstorm-additions.md](ceteris-brainstorm-additions.md)
- [ceteris-game-design-notes.md](ceteris-game-design-notes.md)
- [ceteris-modular-2026-10-29.html](ceteris-modular-2026-10-29.html)
- [ceteris-narrative-and-explanation.md](ceteris-narrative-and-explanation.md)
- [character-flavour-2026-10-28.html](character-flavour-2026-10-28.html)
- [characters-2026-10-28.html](characters-2026-10-28.html)
- [companies-2026-10-28.html](companies-2026-10-28.html)
- [companion-names-2026-10-29.html](companion-names-2026-10-29.html)
- [construction-2026-10-28.html](construction-2026-10-28.html)
- [equipment-designers-2026-10-28.html](equipment-designers-2026-10-28.html)
- [f32-recheck-2026-10-29.md](f32-recheck-2026-10-29.md)
- [financial-markets-2026-10-28.html](financial-markets-2026-10-28.html)
- [held-out-validation-sources-2026-11-04.md](held-out-validation-sources-2026-11-04.md)
- [hohmann-2026-10-29.html](hohmann-2026-10-29.html)
- [identity-change-2026-10-28.html](identity-change-2026-10-28.html)
- [initial-conditions-only-2026-10-29.html](initial-conditions-only-2026-10-29.html)
- [instrument-charm-2026-10-29.html](instrument-charm-2026-10-29.html)
- [keyboard-interaction-2026-10-28.html](keyboard-interaction-2026-10-28.html)
- [leadership-dossiers-2026-10-28.html](leadership-dossiers-2026-10-28.html)
- [ocean-freight-2000.md](ocean-freight-2000.md)
- [paradox-cues-2026-10-30.html](paradox-cues-2026-10-30.html)
- [polish-bench-2026-10-30.html](polish-bench-2026-10-30.html)
- [pwt-wdi-price-levels-2026-11-01.md](pwt-wdi-price-levels-2026-11-01.md)
- [royal-houses-2026-10-30.html](royal-houses-2026-10-30.html)
- [space-2026-10-29.html](space-2026-10-29.html)
- [tick-speed-check-2026-10-28.html](tick-speed-check-2026-10-28.html)
- [time-and-war-clock-2026-10-28.html](time-and-war-clock-2026-10-28.html)
- [ui-surfaces-2026-10-29.html](ui-surfaces-2026-10-29.html)
- [war-and-occupation-2026-10-30.html](war-and-occupation-2026-10-30.html)
- [wars-since-2000-2026-10-30.html](wars-since-2000-2026-10-30.html)
- [sudan-frictionless-2026-10-31.md](sudan-frictionless-2026-10-31.md)
