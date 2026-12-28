# RFCs

A proposal to change the design. Copy [0000-template.md](0000-template.md) to
`rfcs/NNNN-slug.md` with the next free RFC number (the highest file here plus one), open a draft
PR, and label each choice D1, D2, and so on. The owner answers each one; the answer and its date
go in the RFC. Accepted items take ADR numbers in the same PR, as rows in
[spec/rows.toml](../spec/rows.toml), and the PR edits the sections they change.
Rejected and deferred RFCs are merged too, so the reasoning stays on record.

RFCs 0001 to 0281 are the former ADR files, moved here with their numbers; for them RFC n
decided ADR n. From 0282 on the two counters are separate: an RFC is cited as RFC NNNN, a
decision as ADR NNNN, and one RFC may decide several rows. The older files keep their own
header format (Status, Date, Design sections; Context, Options, Decision, Consequences).

The full procedure is in [CLAUDE.md](../CLAUDE.md), "Decisions, specs and research".

## Index

| RFC | Title | Status | Rows |
| --- | --- | --- | --- |
| 0001 | [Record architecture decisions](0001-record-architecture-decisions.md) | accepted | ADR 0001 |
| 0002 | [Canonical binary snapshots before Arrow](0002-p0-snapshot-codec.md) | accepted | ADR 0002 |
| 0003 | [Python distribution name](0003-python-distribution-name.md) | proposed | ADR 0003 |
| 0004 | [Benchmark regression gate](0004-benchmark-gate.md) | accepted | ADR 0004 |
| 0005 | [Data licence audit and closed-source fallbacks](0005-data-licence-audit.md) | accepted | ADR 0005 |
| 0006 | [Province set at 2000 borders](0006-province-set.md) | accepted | ADR 0006 |
| 0007 | [Transport graph construction](0007-transport-graph.md) | accepted | ADR 0007 |
| 0008 | [Pack format and map delivery in P1](0008-pack-format-and-map.md) | accepted | ADR 0008 |
| 0009 | [County display layer](0009-county-display-layer.md) | accepted | ADR 0009 |
| 0010 | [GPU fill layer, pack protocol and globe](0010-gpu-fills-and-pack-protocol.md) | accepted | ADR 0010 |
| 0011 | [Rewrite the map in Rust](0011-native-rust-map.md) | accepted | ADR 0011 |
| 0012 | [Simulate the full globe from P2](0012-full-globe-from-p2.md) | accepted | ADR 0012 |
| 0013 | [Trade routing as a posted-price logit on a two-level kernel](0013-trade-routing-logit-two-level-kernel.md) | superseded by 0015 and 0016 | ADR 0013 |
| 0014 | [P2 data seeding, downscaling and imputation](0014-p2-data-seeding-and-imputation.md) | accepted | ADR 0014 |
| 0015 | [Trade flows in value with a dimensionless gravity kernel](0015-trade-flows-in-value.md) | accepted | ADR 0015 |
| 0016 | [Clear origin markets across ticks](0016-clear-origin-markets-across-ticks.md) | accepted | ADR 0016 |
| 0017 | [Route-choice trade costs](0017-route-choice-trade-costs.md) | accepted | ADR 0017 |
| 0018 | [Sector-specific trade elasticities](0018-sector-trade-elasticities.md) | accepted | ADR 0018 |
| 0019 | [Expected inflation in price and wage rules](0019-expected-inflation-in-price-and-wage-rules.md) | accepted | ADR 0019 |
| 0020 | [Putty-clay intermediates and within-tick rationing](0020-putty-clay-and-within-tick-rationing.md) | accepted | ADR 0020 |
| 0021 | [PIGL demand and a household consumption rule](0021-pigl-demand-and-consumption-rule.md) | accepted | ADR 0021 |
| 0022 | [Uniqueness check, static nesting gate and direct estimation](0022-uniqueness-nesting-gate-and-direct-estimation.md) | accepted | ADR 0022 |
| 0023 | [Trade elasticity classes](0023-trade-elasticity-classes.md) | accepted | ADR 0023 |
| 0024 | [Ensemble lanes](0024-ensemble-lanes.md) | superseded by RFC 0506, which deletes the lanes; for the runner by RFC 0468 | ADR 0024 |
| 0025 | [Sequence-space HANK reference for the macro block](0025-sequence-space-hank-reference.md) | accepted (RFC 0337) | ADR 0025 |
| 0026 | [Firm heterogeneity within cells](0026-firm-heterogeneity-within-cells.md) | proposed | ADR 0026 |
| 0027 | [Short- and long-run trade elasticities](0027-short-and-long-run-trade-elasticities.md) | proposed | ADR 0027 |
| 0028 | [Oil and gas market structure](0028-oil-and-gas-market-structure.md) | proposed | ADR 0028 |
| 0029 | [Food system: competitive storage, export restrictions and famine](0029-food-system-storage-export-bans-and-famine.md) | proposed | ADR 0029 |
| 0030 | [Variable markups within cells](0030-variable-markups.md) | proposed | ADR 0030 |
| 0031 | [Structural transformation and informality dynamics](0031-structural-transformation-and-informality.md) | accepted (RFC 0335) | ADR 0031 |
| 0032 | [Cohort demography: education transitions, fertility timing and households](0032-cohort-demography-and-education-transitions.md) | accepted (RFC 0335) | ADR 0032 |
| 0033 | [Mortality causes and health](0033-mortality-causes-and-health.md) | accepted (RFC 0335) | ADR 0033 |
| 0034 | [Power sector via residual load duration curves](0034-power-sector-residual-load-duration-curves.md) | proposed | ADR 0034 |
| 0035 | [Technology diffusion and energy policy instruments](0035-technology-diffusion-and-energy-policy-instruments.md) | proposed | ADR 0035 |
| 0036 | [Climate damage lanes](0036-climate-damage-lanes.md) | proposed | ADR 0036 |
| 0037 | [Regional climate emulation, tipping elements and sea level](0037-regional-climate-tipping-and-sea-level.md) | proposed | ADR 0037 |
| 0038 | [Water, air pollution and land use](0038-water-air-and-land.md) | proposed | ADR 0038 |
| 0039 | [Automation and AI as a scenario lane](0039-automation-and-ai-scenario-lane.md) | proposed | ADR 0039 |
| 0040 | [Housing supply elasticity and mortgage underwriting](0040-housing-supply-and-mortgage-underwriting.md) | accepted (RFC 0337) | ADR 0040 |
| 0041 | [Multinational production and profit shifting](0041-multinational-production-and-profit-shifting.md) | proposed | ADR 0041 |
| 0042 | [Public capital and fiscal dynamics](0042-public-capital-and-fiscal-dynamics.md) | accepted (RFC 0337) | ADR 0042 |
| 0043 | [Sovereign debt restructuring and creditor structure](0043-sovereign-debt-restructuring-and-creditors.md) | accepted (RFC 0337) | ADR 0043 |
| 0044 | [Pensions, life-cycle saving and wealth dynamics](0044-pensions-life-cycle-and-wealth-dynamics.md) | proposed | ADR 0044 |
| 0045 | [Economic statecraft: critical minerals, export controls and sanctions evasion](0045-economic-statecraft-critical-minerals-and-sanctions-evasion.md) | proposed | ADR 0045 |
| 0046 | [Political economy channels: populism, information, polarization and institutions](0046-political-economy-channels.md) | proposed | ADR 0046 |
| 0047 | [Trade agreements and international organizations](0047-trade-agreements-and-international-organizations.md) | proposed | ADR 0047 |
| 0048 | [Grounding the war module in modern evidence](0048-military-realism-grounding.md) | proposed | ADR 0048 |
| 0049 | [Explainability panels and event chronicle](0049-explainability-panels-and-event-chronicle.md) | accepted (RFC 0536) | ADR 0049 |
| 0050 | [Research and release pack profiles, and sources to audit](0050-research-and-release-pack-profiles.md) | accepted | ADR 0050 |
| 0051 | [A fat-tailed hazard library for rare events](0051-fat-tailed-hazard-library.md) | accepted | ADR 0051 |
| 0052 | [Forecast scorecard: real-time vintages, hard benchmarks and proper tests](0052-forecast-scorecard-vintages-and-benchmarks.md) | accepted (RFC 0375) | ADR 0052 |
| 0053 | [Robust inference and model selection](0053-robust-inference-and-model-selection.md) | accepted (RFC 0375) | ADR 0053 |
| 0054 | [Explicit exclusions](0054-explicit-exclusions.md) | proposed | ADR 0054 |
| 0055 | [Cohort values: secular and emancipative orientations](0055-cohort-values.md) | proposed | ADR 0055 |
| 0056 | [Generalized trust and civil society](0056-generalized-trust-and-civil-society.md) | proposed | ADR 0056 |
| 0057 | [Gender norms, sex ratios at birth and marriage markets](0057-gender-norms-sex-ratios-and-marriage-markets.md) | proposed | ADR 0057 |
| 0058 | [Religion switching and identity salience](0058-religion-switching-and-identity-salience.md) | proposed | ADR 0058 |
| 0059 | [Learning quality, not only years of schooling](0059-learning-quality.md) | proposed | ADR 0059 |
| 0060 | [Crime, homicide and organized crime](0060-crime-homicide-and-organized-crime.md) | proposed | ADR 0060 |
| 0061 | [Health-system capacity](0061-health-system-capacity.md) | proposed | ADR 0061 |
| 0062 | [Chronic disease risk and antimicrobial resistance](0062-chronic-disease-and-antimicrobial-resistance.md) | proposed | ADR 0062 |
| 0063 | [Addiction epidemics](0063-addiction-epidemics.md) | proposed | ADR 0063 |
| 0064 | [Child nutrition and the care burden of ageing](0064-child-nutrition-and-care-burden.md) | proposed | ADR 0064 |
| 0065 | [True and reported statistics](0065-true-and-reported-statistics.md) | accepted in part (RFC 0375) | ADR 0065 |
| 0066 | [Leaders, tenure and succession](0066-leader-tenure-and-succession.md) | proposed | ADR 0066 |
| 0067 | [State capacity: building, eroding and collapsing](0067-state-capacity-dynamics.md) | proposed | ADR 0067 |
| 0068 | [Subnational governance, land tenure, clientelism and electoral integrity](0068-subnational-governance-land-tenure-and-clientelism.md) | proposed | ADR 0068 |
| 0069 | [Non-state armed actors, insurgency finance and terrorism](0069-non-state-armed-actors-and-insurgency-finance.md) | proposed | ADR 0069 |
| 0070 | [Development finance actors](0070-development-finance-actors.md) | proposed | ADR 0070 |
| 0071 | [Information technology and the information environment](0071-information-technology-and-the-information-environment.md) | proposed | ADR 0071 |
| 0072 | [International order, peace operations, courts and soft power](0072-international-order-and-soft-power.md) | proposed | ADR 0072 |
| 0073 | [Proliferation, the Arctic, frozen conflicts and intelligence](0073-proliferation-arctic-frozen-conflicts-and-intelligence.md) | proposed | ADR 0073 |
| 0074 | [Settlement hierarchy and urban systems](0074-settlement-hierarchy-and-urban-systems.md) | accepted (RFC 0335) | ADR 0074 |
| 0075 | [Infrastructure interdependence and cascading failures](0075-infrastructure-interdependence-and-cascades.md) | proposed | ADR 0075 |
| 0076 | [Groundwater, shared river basins and glacier water towers](0076-groundwater-river-basins-and-glaciers.md) | proposed | ADR 0076 |
| 0077 | [Heat, wildfire, fisheries and deforestation frontiers](0077-heat-wildfire-fisheries-and-deforestation.md) | proposed | ADR 0077 |
| 0078 | [Chronicle narration, storyteller camera and legends](0078-chronicle-narration-storyteller-camera-and-legends.md) | proposed | ADR 0078 |
| 0079 | [Red-team branches and surrogate sliders](0079-red-team-branches-and-surrogate-sliders.md) | proposed | ADR 0079 |
| 0080 | [Polycrisis coupling audit](0080-polycrisis-coupling-audit.md) | accepted (RFC 0337) | ADR 0080 |
| 0081 | [Seasonality and weather-driven demand](0081-seasonality-and-weather-driven-demand.md) | proposed | ADR 0081 |
| 0082 | [Cohort experience effects on expectations and risk-taking](0082-cohort-experience-effects.md) | proposed | ADR 0082 |
| 0083 | [Policy implementation and diffusion](0083-policy-implementation-and-diffusion.md) | proposed | ADR 0083 |
| 0084 | [Price controls, subsidies, parallel markets and currency substitution](0084-price-controls-parallel-markets-and-currency-substitution.md) | proposed | ADR 0084 |
| 0085 | [Strategic reserves and stockpiles](0085-strategic-reserves-and-stockpiles.md) | proposed | ADR 0085 |
| 0086 | [Reconstruction and recovery](0086-reconstruction-and-recovery.md) | proposed | ADR 0086 |
| 0087 | [Synthetic observables for validation](0087-synthetic-observables.md) | accepted (RFC 0536) | ADR 0087 |
| 0088 | [Fully native app with Slint panels](0088-native-app-slint.md) | accepted | ADR 0088 |
| 0089 | [Data-state steady-state calibration and natural-rate unemployment](0089-data-state-steady-state-calibration.md) | accepted | ADR 0089 |
| 0090 | [Split price rule and inventory gain](0090-split-price-rule-and-inventory-gain.md) | accepted (RFC 0337) | ADR 0090 |
| 0091 | [Competitive storage in P2 with per-market price expectations](0091-competitive-storage-in-p2.md) | accepted (RFC 0536) | ADR 0091 |
| 0092 | [Trade frictions consistent with theta](0092-trade-frictions-consistent-with-theta.md) | accepted (RFC 0312) | ADR 0092 |
| 0093 | [Numerical robustness of the P2 core](0093-numerical-robustness-of-the-p2-core.md) | accepted (RFC 0312) | ADR 0093 |
| 0094 | [PIGL aggregation across pops](0094-pigl-aggregation-across-pops.md) | accepted (RFC 0312) | ADR 0094 |
| 0095 | [Consistency amendments to proposed design ADRs](0095-consistency-amendments-to-design-adrs.md) | proposed | ADR 0095 |
| 0096 | [Forward-mode derivatives in the Rust core](0096-forward-mode-derivatives.md) | accepted (RFC 0375) | ADR 0096 |
| 0097 | [Determinism lints and the post-gate dispatch speed plan](0097-determinism-lints-and-dispatch-speed-plan.md) | accepted | ADR 0097 |
| 0098 | [Price levels and source corrections at calibration](0098-calibration-price-levels-and-source-corrections.md) | accepted (RFC 0312) | ADR 0098 |
| 0099 | [Split final demand and a fixed saving rate in P2](0099-final-demand-split-and-saving-rate.md) | accepted (RFC 0301) | ADR 0099 |
| 0100 | [Trade imbalances as exogenous transfers until finance](0100-trade-imbalances-as-transfers.md) | accepted (RFC 0312) | ADR 0100 |
| 0101 | [Harmonic aggregation of trade elasticities](0101-harmonic-aggregation-of-trade-elasticities.md) | accepted (RFC 0312) | ADR 0101 |
| 0102 | [Bilateral, transit and internal trade frictions](0102-bilateral-and-internal-trade-frictions.md) | proposed | ADR 0102 |
| 0103 | [Initial drift: 2000 is not a rest point](0103-initial-drift-off-steady-state.md) | accepted (RFC 0312) | ADR 0103 |
| 0104 | [Sector labour shares and the distribution of capital income](0104-sector-factor-shares-and-capital-income.md) | accepted (RFC 0302) | ADR 0104 |
| 0105 | [Skill groups and sector switching costs](0105-skill-groups-and-sector-switching-costs.md) | accepted (RFC 0335) | ADR 0105 |
| 0106 | [Price clip on the gap only, and money width](0106-price-clip-and-money-width.md) | accepted (RFC 0312) | ADR 0106 |
| 0107 | [Holdout protocol, Monte Carlo error and parameter lanes](0107-holdout-protocol-and-monte-carlo-error.md) | accepted (RFC 0375) | ADR 0107 |
| 0108 | [Estimation windows per module and long-run lanes](0108-estimation-windows-and-long-run-lanes.md) | proposed | ADR 0108 |
| 0109 | [International migration under admission caps](0109-international-migration-under-admission-caps.md) | accepted (RFC 0335) | ADR 0109 |
| 0110 | [Reduced-form conflict hazard as the lab default](0110-reduced-form-conflict-hazard-default.md) | proposed | ADR 0110 |
| 0111 | [Amendments from the assumption audit](0111-amendments-from-the-assumption-audit.md) | accepted (RFC 0375) | ADR 0111 |
| 0112 | [Loss write-off in P2](0112-loss-write-off-in-p2.md) | accepted | ADR 0112 |
| 0113 | [Full migration of the Python code to Rust](0113-full-migration-to-rust.md) | accepted | ADR 0113 |
| 0114 | [Merge Natural Earth units below a country's first level](0114-merge-sub-first-level-units.md) | rejected | ADR 0114 |
| 0115 | [Territory as partitions of a fixed cell grid](0115-territory-as-cell-partitions.md) | proposed | ADR 0115 |
| 0116 | [Version-control verbs for branches](0116-version-control-verbs-for-branches.md) | proposed | ADR 0116 |
| 0117 | [Goal-seek interventions and leverage maps](0117-goal-seek-and-leverage-maps.md) | proposed | ADR 0117 |
| 0118 | [Contrastive explanations and history's percentile](0118-contrastive-explanations-and-historys-percentile.md) | proposed | ADR 0118 |
| 0119 | [Multiverse results and built-in preregistration](0119-multiverse-results-and-preregistration.md) | proposed | ADR 0119 |
| 0120 | [Fuzzing the model against stylized facts](0120-model-fuzzing-and-llm-auditor.md) | accepted (RFC 0536, fuzzer and fact library) | ADR 0120 |
| 0121 | [Friction dial and debate packs](0121-friction-dial-and-debate-packs.md) | proposed | ADR 0121 |
| 0122 | [Element and embodied-energy ledgers](0122-element-and-energy-ledgers.md) | proposed | ADR 0122 |
| 0123 | [Reflexive forecasters and alternative monetary regimes](0123-reflexive-forecasters-and-alternative-monetary-regimes.md) | proposed | ADR 0123 |
| 0124 | [Economic views: trade-cost cartogram, receipt, atlas and diegetic eras](0124-economic-views-cartogram-receipt-atlas-eras.md) | proposed | ADR 0124 |
| 0125 | [LLM tools outside the core](0125-llm-tools-outside-the-core.md) | proposed | ADR 0125 |
| 0126 | [Public benchmarks: CeterisBench and an agent gym](0126-public-benchmarks-ceterisbench-and-agent-gym.md) | proposed | ADR 0126 |
| 0127 | [Research infrastructure: living papers, parameter wiki, volunteer ensembles, model court](0127-research-infrastructure.md) | proposed | ADR 0127 |
| 0128 | [Distribution: runs as hashes, reproducible builds, annual report, engine crate](0128-distribution-runs-as-hashes-and-reproducible-builds.md) | accepted in part (RFC 0318) | ADR 0128 |
| 0129 | [Constitutional wind tunnel and veil-of-ignorance scoring](0129-constitutions-and-veil-of-ignorance-scoring.md) | proposed | ADR 0129 |
| 0130 | [New seats: idea, founder, coalition partner, mediator, quartermaster, citizen](0130-new-seats.md) | proposed | ADR 0130 |
| 0131 | [Deep history: economic reanalysis, agrarian worlds, period advisers, long runs](0131-deep-history.md) | proposed | ADR 0131 |
| 0132 | [Stakes, memory and community play](0132-stakes-memory-and-community-play.md) | proposed | ADR 0132 |
| 0133 | [Other worlds: Earth variants, importers, LLM-drafted packs, nested zoom](0133-other-worlds.md) | proposed | ADR 0133 |
| 0134 | [Sandboxed mechanism modules](0134-sandboxed-mechanism-modules.md) | proposed | ADR 0134 |
| 0135 | [Model intercomparison protocol and deterministic coupling](0135-model-intercomparison-and-coupling-protocol.md) | proposed | ADR 0135 |
| 0136 | [What earns a major version](0136-what-earns-a-major-version.md) | accepted | ADR 0136 |
| 0137 | [Art and sound direction: Modern Atlas](0137-art-and-sound-direction-modern-atlas.md) | accepted | ADR 0137 |
| 0138 | [Natural capital as extended-profile minors](0138-natural-capital-as-extended-minors.md) | proposed | ADR 0138 |
| 0139 | [Narrative state: endogenous belief content as a major candidate](0139-narrative-state-as-a-major-candidate.md) | proposed | ADR 0139 |
| 0140 | [Seat chrome by country and regime](0140-seat-chrome-by-country-and-regime.md) | accepted | ADR 0140 |
| 0141 | [Place and regime flavour from data](0141-place-and-regime-flavour-from-data.md) | proposed | ADR 0141 |
| 0142 | [Flags: real first, then AI-assisted and editable](0142-flags-real-first-ai-assisted-and-editable.md) | proposed | ADR 0142 |
| 0143 | [State names: localized, dynamic and editable](0143-state-names-localized-dynamic-editable.md) | accepted (RFC 0536) | ADR 0143 |
| 0144 | [Replay hooks](0144-replay-hooks.md) | proposed | ADR 0144 |
| 0145 | [War architecture: clocks, grains and profiles](0145-war-architecture-clocks-and-profiles.md) | proposed | ADR 0145 |
| 0146 | [Forces, order of battle and the forces of 2000](0146-forces-order-of-battle-and-initial-forces.md) | proposed | ADR 0146 |
| 0147 | [Command, control and delegation](0147-command-control-and-delegation.md) | proposed | ADR 0147 |
| 0148 | [Physical logistics on a military overlay](0148-physical-logistics-on-a-military-overlay.md) | proposed | ADR 0148 |
| 0149 | [Land combat resolver](0149-land-combat-resolver.md) | proposed | ADR 0149 |
| 0150 | [Air power, drones and air defence](0150-air-power-drones-and-air-defence.md) | proposed | ADR 0150 |
| 0151 | [Naval forces and sea control](0151-naval-forces-and-sea-control.md) | proposed | ADR 0151 |
| 0152 | [Strategic strike, nuclear forces and escalation](0152-strategic-strike-nuclear-forces-and-escalation.md) | proposed | ADR 0152 |
| 0153 | [Intelligence and fog of war as belief states](0153-intelligence-and-fog-of-war-as-belief-states.md) | proposed | ADR 0153 |
| 0154 | [Irregular war, occupation, civilian harm and atrocities](0154-irregular-war-occupation-and-atrocities.md) | proposed | ADR 0154 |
| 0155 | [Economic lenses](0155-economic-lenses.md) | accepted (RFC 0536) | ADR 0155 |
| 0156 | [Influence web from derivatives](0156-influence-web-from-derivatives.md) | proposed | ADR 0156 |
| 0157 | [Static and dynamic scoring of policy packages](0157-static-and-dynamic-scoring-of-policy-packages.md) | proposed | ADR 0157 |
| 0158 | [Onboarding: lessons and in-app pedia](0158-onboarding-lessons-and-in-app-pedia.md) | accepted | ADR 0158 |
| 0159 | [Situations as tracked processes](0159-situations-as-tracked-processes.md) | proposed | ADR 0159 |
| 0160 | [Trade-core seats: corridor planner and commodity trader](0160-trade-core-seats-corridor-planner-and-commodity-trader.md) | proposed | ADR 0160 |
| 0161 | [Ambitions, Pareto histograms, ascension and policy paths](0161-ambitions-pareto-histograms-ascension-and-policy-paths.md) | proposed | ADR 0161 |
| 0162 | [Commitment devices](0162-commitment-devices.md) | proposed | ADR 0162 |
| 0163 | [State reach](0163-state-reach.md) | proposed | ADR 0163 |
| 0164 | [Whip count and private ledger objective](0164-whip-count-and-private-ledger-objective.md) | proposed | ADR 0164 |
| 0165 | [Mobilization and the war economy](0165-mobilization-and-the-war-economy.md) | proposed | ADR 0165 |
| 0166 | [War interaction surfaces and modding](0166-war-interaction-surfaces-and-modding.md) | proposed | ADR 0166 |
| 0167 | [Endemic disease: HIV/AIDS, malaria and tuberculosis](0167-endemic-disease.md) | accepted (RFC 0335) | ADR 0167 |
| 0168 | [Cross-border services trade and tourism](0168-cross-border-services-and-tourism.md) | accepted (RFC 0337) | ADR 0168 |
| 0169 | [Hours worked and short-time work](0169-hours-and-short-time-work.md) | proposed | ADR 0169 |
| 0170 | [Enterprise input stocks and inventory investment](0170-enterprise-input-stocks.md) | proposed | ADR 0170 |
| 0171 | [State-owned enterprise behaviour](0171-state-owned-enterprise-behaviour.md) | proposed | ADR 0171 |
| 0172 | [Bank forbearance and trade finance](0172-forbearance-and-trade-finance.md) | proposed | ADR 0172 |
| 0173 | [Consumer durables](0173-consumer-durables.md) | proposed | ADR 0173 |
| 0174 | [Temporary labour migration](0174-temporary-labour-migration.md) | proposed | ADR 0174 |
| 0175 | [Offshore household wealth, bargaining coverage and space weather](0175-offshore-wealth-bargaining-space-weather.md) | proposed | ADR 0175 |
| 0176 | [Endogenous neutral rate in the policy rule](0176-endogenous-neutral-rate.md) | accepted (RFC 0337) | ADR 0176 |
| 0177 | [Natural unemployment rate from matching](0177-emergent-natural-unemployment.md) | proposed | ADR 0177 |
| 0178 | [Endogenous exploration and reserves](0178-endogenous-exploration-and-reserves.md) | proposed | ADR 0178 |
| 0179 | [Research effort and its direction](0179-research-effort-and-direction.md) | proposed | ADR 0179 |
| 0180 | [Endogenous shipping costs and water-limited waterways](0180-endogenous-transport-costs.md) | proposed | ADR 0180 |
| 0181 | [Small endogenizations: invoicing, piracy, housing regulation, pandemic spillover](0181-small-endogenizations.md) | proposed | ADR 0181 |
| 0182 | [Data sources to add from the gap audit](0182-data-sources-from-the-gap-audit.md) | proposed | ADR 0182 |
| 0183 | [Characters and the real 2000 roster](0183-characters-and-the-real-2000-roster.md) | accepted (RFC 0536) | ADR 0183 |
| 0184 | [Character traits from data, and the ablation gate](0184-character-traits-from-data.md) | proposed | ADR 0184 |
| 0185 | [Character memory and relations](0185-character-memory-and-relations.md) | proposed | ADR 0185 |
| 0186 | [Careers, pools and generated successors](0186-careers-pools-and-generated-successors.md) | proposed | ADR 0186 |
| 0187 | [Leadership dossiers instead of portraits](0187-leadership-dossiers-instead-of-portraits.md) | accepted | ADR 0187 |
| 0188 | [Keyboard-first input: command registry, two keymaps, palette and query language](0188-keyboard-first-input.md) | accepted (RFC 0536) | ADR 0188 |
| 0189 | [Emergent organizations](0189-emergent-organizations.md) | proposed | ADR 0189 |
| 0190 | [Administrative divisions as an open partition registry](0190-administrative-divisions-as-an-open-partition-registry.md) | proposed | ADR 0190 |
| 0191 | [Wellbeing: material welfare and life evaluation](0191-wellbeing-material-welfare-and-life-evaluation.md) | proposed | ADR 0191 |
| 0192 | [Approval and legitimacy as separate stocks](0192-approval-and-legitimacy-as-separate-stocks.md) | proposed | ADR 0192 |
| 0193 | [Vote intention, turnout and polls](0193-vote-intention-turnout-and-polls.md) | proposed | ADR 0193 |
| 0194 | [Legislative voting, discipline and veto gates](0194-legislative-voting-discipline-and-veto-gates.md) | proposed | ADR 0194 |
| 0195 | [Government as bodies with scopes and competences](0195-government-bodies-competences-and-appointments.md) | proposed | ADR 0195 |
| 0196 | [Multiple windows and workspaces](0196-multiple-windows-and-workspaces.md) | proposed | ADR 0196 |
| 0197 | [Local API, exports and deep links](0197-local-api-and-exports.md) | proposed | ADR 0197 |
| 0198 | [Regime balance by seat-relative play](0198-regime-balance-by-seat-relative-play.md) | proposed | ADR 0198 |
| 0199 | [Loyalty belief state and coup-proofing](0199-loyalty-belief-state-and-coup-proofing.md) | proposed | ADR 0199 |
| 0200 | [Selection on trade links](0200-selection-on-trade-links.md) | accepted | ADR 0200 |
| 0201 | [Ownership cells from OECD Analytical AMNE](0201-ownership-cells-from-oecd-amne.md) | accepted (RFC 0536) | ADR 0201 |
| 0202 | [Firm entry, exit and the zombie band](0202-firm-entry-exit-and-zombie-band.md) | accepted (RFC 0337) | ADR 0202 |
| 0203 | [Named firms: view, granular opt-in, political actors](0203-named-firms-view-granular-and-political.md) | proposed | ADR 0203 |
| 0204 | [Capital formation by asset class and time to build](0204-capital-formation-and-time-to-build.md) | accepted (RFC 0337) | ADR 0204 |
| 0205 | [Construction capacity as a priced bottleneck, with priority](0205-construction-capacity-and-priority.md) | proposed | ADR 0205 |
| 0206 | [Named projects, the 2000 pipeline and the project tape](0206-named-projects-pipeline-and-project-tape.md) | proposed | ADR 0206 |
| 0207 | [The 1.0 phase plan and scope rule](0207-1.0-phase-plan-and-scope.md) | accepted | ADR 0207 |
| 0208 | [Presentation pipeline and time controls](0208-presentation-pipeline-and-time-controls.md) | accepted | ADR 0208 |
| 0209 | [Sparse hourly war phase](0209-sparse-hourly-war-phase.md) | proposed | ADR 0209 |
| 0210 | [Policy in 1.0: estimated rules per lever and the policy tape](0210-policy-rules-and-the-policy-tape-in-1.0.md) | proposed | ADR 0210 |
| 0211 | [Run files and compatibility across versions](0211-run-files-and-compatibility-across-versions.md) | accepted in part (RFC 0318) | ADR 0211 |
| 0212 | [History retention and the disk budget](0212-history-retention-and-disk-budget.md) | accepted (RFC 0318) | ADR 0212 |
| 0213 | [Data licences in shared runs and exports](0213-data-licences-in-shared-runs-and-exports.md) | accepted (RFC 0536) | ADR 0213 |
| 0214 | [Failure handling, repro bundles and opt-in usage statistics](0214-failure-handling-repro-bundles-and-usage-stats.md) | accepted (RFC 0536; usage statistics superseded by RFC 0340) | ADR 0214 |
| 0215 | [First-run data fetch and the source archive](0215-first-run-data-fetch-and-source-archive.md) | accepted (RFC 0536) | ADR 0215 |
| 0216 | [Platforms, signing, updates and minimum hardware](0216-platforms-signing-updates-and-minimum-hardware.md) | proposed | ADR 0216 |
| 0217 | [Pack profiles as prebuilt and user-built, and the credits screen](0217-pack-profiles-as-prebuilt-and-user-built-and-credits.md) | proposed | ADR 0217 |
| 0218 | [Repository opening and contributions](0218-repository-opening-and-contributions.md) | proposed | ADR 0218 |
| 0219 | [Documentation set](0219-documentation-set.md) | accepted (RFC 0394, guide half) | ADR 0219 |
| 0220 | [Localization pipeline and 1.0 languages](0220-localization-pipeline-and-1.0-languages.md) | accepted (RFC 0536) | ADR 0220 |
| 0221 | [Colour-vision-safe map modes and UI scale](0221-colour-vision-safe-map-modes-and-ui-scale.md) | accepted (RFC 0536) | ADR 0221 |
| 0222 | [Disputed borders and neutral presentation](0222-disputed-borders-and-neutral-presentation.md) | proposed | ADR 0222 |
| 0223 | [Language repertoires and shift](0223-language-repertoires-and-shift.md) | proposed | ADR 0223 |
| 0224 | [Religious change: affiliation and religiosity](0224-religious-change-affiliation-and-religiosity.md) | proposed | ADR 0224 |
| 0225 | [Assimilation policy, backlash and group boundaries](0225-assimilation-policy-backlash-and-group-boundaries.md) | proposed | ADR 0225 |
| 0226 | [Atrocity risk, onset and consequences](0226-atrocity-risk-onset-and-consequences.md) | proposed | ADR 0226 |
| 0227 | [The full financial design in 1.0](0227-full-financial-design-in-1.0.md) | proposed | ADR 0227 |
| 0228 | [Gabaix-Maggiori exchange rates in P5a](0228-gabaix-maggiori-exchange-rates-in-p5a.md) | accepted (RFC 0365) | ADR 0228 |
| 0229 | [Crisis levers as state-triggered rules in 1.0](0229-crisis-levers-as-state-triggered-rules.md) | proposed | ADR 0229 |
| 0230 | [Latent demand dynamics in the demand system](0230-latent-demand-dynamics.md) | proposed | ADR 0230 |
| 0231 | [Cost of capital for investment](0231-cost-of-capital-for-investment.md) | accepted (RFC 0536) | ADR 0231 |
| 0232 | [Daily calendar over monthly ticks](0232-daily-calendar-over-monthly-ticks.md) | accepted (RFC 0536) | ADR 0232 |
| 0233 | [Margin-constrained leverage and LDI spirals](0233-margin-constrained-leverage-and-ldi-spirals.md) | proposed | ADR 0233 |
| 0234 | [Late-game flatness gate](0234-late-game-flatness-gate.md) | accepted (RFC 0311 D1) | ADR 0234 |
| 0235 | [Budget lines from measured per-good cost](0235-budget-lines-from-measured-per-good-cost.md) | accepted (RFC 0311 D2) | ADR 0235 |
| 0236 | [Bounded state tables](0236-bounded-state-tables.md) | accepted (RFC 0311 D3) | ADR 0236 |
| 0237 | [Seat registry: office, firm and planned-economy seats](0237-seat-registry-office-firm-and-planned-economy-seats.md) | proposed | ADR 0237 |
| 0238 | [Data revisions and real-time vintages](0238-data-revisions-and-real-time-vintages.md) | proposed | ADR 0238 |
| 0239 | [No player seats in 1.x: game mechanics start at 2.0](0239-no-player-seats-in-1x.md) | accepted | ADR 0239 |
| 0240 | [Narration, chrome, flavour and replay hooks after 1.0](0240-presentation-game-layer-after-1.0.md) | accepted | ADR 0240 |
| 0241 | [Initial conditions only: calendar-blind runs and replay history](0241-initial-conditions-only-and-replay-history.md) | accepted | ADR 0241 |
| 0242 | [Endogenous hazards: pandemics, policy regimes and technology jumps](0242-endogenous-hazards-pandemics-regimes-technology.md) | accepted | ADR 0242 |
| 0243 | [Balanced-growth calibration](0243-balanced-growth-calibration.md) | accepted | ADR 0243 |
| 0244 | [Map borders from the id buffer, labels in Slint](0244-map-borders-from-ids-and-slint-labels.md) | accepted | ADR 0244 |
| 0245 | [Control labels, irregular shares and how advances relabel cells](0245-control-labels-irregular-shares-and-advance-relabel.md) | accepted | ADR 0245 |
| 0246 | [Rear security: computed demand and key-node orders](0246-rear-security-demand-and-key-node-orders.md) | accepted | ADR 0246 |
| 0247 | [Bulk freight rate per theta class](0247-bulk-freight-rate-per-theta-class.md) | accepted (RFC 0312) | ADR 0247 |
| 0248 | [Re-estimate of the 1.0 plan after ADRs 0208 to 0247](0248-1.0-re-estimate-after-0207.md) | accepted | ADR 0248 |
| 0249 | [Partial WDI sector shares and oil and gas from rents](0249-wdi-partial-shares-and-oil-gas-rents.md) | accepted | ADR 0249 |
| 0250 | [Globe-only map, Equal Earth for print](0250-globe-only-map-equal-earth-for-print.md) | accepted | ADR 0250 |
| 0251 | [Whole first-level provinces](0251-whole-first-level-provinces.md) | accepted | ADR 0251 |
| 0252 | [Map and notice cues borrowed from grand strategy games](0252-map-and-notice-cues.md) | accepted | ADR 0252 |
| 0253 | [Royal houses, claimants and emergent restorations](0253-royal-houses-claimants-and-restorations.md) | accepted | ADR 0253 |
| 0254 | [Organic conflict onset: crisis hazard, actors decide](0254-organic-conflict-onset.md) | accepted | ADR 0254 |
| 0255 | [Relief globe](0255-relief-globe.md) | accepted | ADR 0255 |
| 0256 | [World technology for crude oil and gas set by rents](0256-world-technology-for-oil-and-gas-from-rents.md) | accepted (RFC 0312) | ADR 0256 |
| 0257 | [Literature-fidelity tiers and a benchmark rerun at every phase gate](0257-literature-fidelity-tiers-and-phase-gate-benchmark.md) | accepted | ADR 0257 |
| 0258 | [Indicator registry, display transforms and the headline set](0258-indicator-registry-and-display-transforms.md) | accepted | ADR 0258 |
| 0259 | [Difficulty settings for seat play](0259-difficulty-settings-for-seat-play.md) | accepted | ADR 0259 |
| 0260 | [Frosted panels, theme from the OS, SDF map labels](0260-frosted-panels-os-theme-sdf-labels.md) | accepted | ADR 0260 |
| 0261 | [Glass loupe and glass edges on floating overlays](0261-glass-loupe-and-overlay-edges.md) | accepted | ADR 0261 |
| 0262 | [UI and UX polish touches](0262-ui-polish-touches.md) | accepted | ADR 0262 |
| 0263 | [Price gain capped at a share of each market's stability limit](0263-price-gain-capped-per-market.md) | accepted | ADR 0263 |
| 0264 | [H2 distance a reported diagnostic, theta per class gated with the model's kernel](0264-h2-distance-diagnostic-kernel-controlled-theta.md) | accepted (RFC 0536) | ADR 0264 |
| 0265 | [The ACR criterion with input-output linkages](0265-acr-criterion-with-input-output-linkages.md) | accepted (RFC 0536) | ADR 0265 |
| 0266 | [Labour capped at what inputs allow](0266-labour-capped-at-what-inputs-allow.md) | accepted (RFC 0312) | ADR 0266 |
| 0267 | [Price gain capped per coupled block of commodity markets](0267-price-gain-capped-per-coupled-block.md) | accepted (RFC 0312) | ADR 0267 |
| 0268 | [The ACR criterion graded per province](0268-acr-graded-per-province.md) | accepted | ADR 0268 |
| 0269 | [P04 mode cost ratios borrowed from freight rates](0269-p04-mode-cost-ratios-borrowed.md) | accepted | ADR 0269 |
| 0270 | [Extraction column for crude oil and gas set by rents](0270-extraction-column-for-rent-economies.md) | accepted | ADR 0270 |
| 0271 | [Goods at the ICIO industry level](0271-full-icio-goods-list.md) | proposed | ADR 0271 |
| 0272 | [Log-distance trade cost on the border crossing](0272-log-distance-crossing-friction.md) | accepted | ADR 0272 |
| 0273 | [Mining support services are a local good](0273-mining-support-services-local.md) | accepted | ADR 0273 |
| 0274 | [Up to seven theta classes](0274-up-to-seven-theta-classes.md) | accepted | ADR 0274 |
| 0275 | [Manufacturing province spread from plant and census seeds, fitted by RAS](0275-manufacturing-spread-by-seeds-and-ras.md) | accepted | ADR 0275 |
| 0276 | [Border friction per good in theta class 3](0276-border-friction-per-good-in-class-3.md) | accepted (RFC 0312) | ADR 0276 |
| 0277 | [Air freight rate from 2000 mode shares](0277-air-freight-rate-from-mode-shares.md) | accepted | ADR 0277 |
| 0278 | [Energy scope for 1.0: grid zones, plant capacity, state energy cells, frozen energy policy, gas markets](0278-energy-scope-for-1.0.md) | accepted | ADR 0278 |
| 0279 | [Leg paths minimise the full iceberg cost per good](0279-least-iceberg-paths-per-good.md) | accepted | ADR 0279 |
| 0280 | [Storage order by partial adjustment toward a target stock](0280-storage-order-by-partial-adjustment.md) | accepted (RFC 0312) | ADR 0280 |
| 0281 | [Rents-to-VA factor from extraction value added](0281-rents-to-value-added-from-extraction.md) | accepted (RFC 0312) | ADR 0281 |
| 0282 | [Price level source, market rates and donor table targets (amends ADR 0098)](0282-price-level-source-market-rates-and-donor-table-targets.md) | accepted (RFC 0536) | ADR 0282 to 0286, 0289, 0290, 0294 |
| 0283 | [Manufacturing census seeds: nearest year for Eurostat gaps, Statistics Finland for Finland](0283-manufacturing-seeds-nearest-year-and-finland.md) | accepted | ADR 0287 |
| 0284 | [Ensemble lanes move from pre-P3 into P3 (amends ADR 0207)](0284-ensemble-lanes-in-p3.md) | accepted | ADR 0288 |
| 0285 | [Interventions replay on seek, and parameters are snapshot state](0285-interventions-and-parameters-as-snapshot-state.md) | accepted | ADR 0291 to 0293 |
| 0286 | [Storage-on frictionless V1 misses: cause recorded, fix deferred to P5](0286-storage-on-frictionless-misses-deferred.md) | deferred | none |
| 0287 | [Tick speed programme: bit-identical speed-ups first, then narrow exceptions](0287-tick-speed-programme.md) | accepted | ADR 0294 to 0298 |
| 0301 | [Three final demanders in P2: who buys, inventory change, shares, balance, composition and the accelerator (accepts and amends ADR 0099)](0301-three-final-demanders-in-p2.md) | accepted | ADR 0301 to 0306 |
| 0302 | [Sector labour shares, wealth-weighted and foreign dividends: sources, bounds, ranks and routing (accepts and amends ADR 0104)](0302-sector-labour-shares-and-wealth-weighted-dividends.md) | accepted | ADR 0307 to 0310 |
| 0303 | [Wealth-bracket shares from the income Gini, WID as a check only (amends ADR 0308)](0303-open-wealth-shares-from-the-income-gini.md) | accepted | ADR 0311, 0312 |
| 0304 | [The largest income-effect weight the household shares allow (amends ADR 0094)](0304-largest-income-effect-weight-the-shares-allow.md) | accepted | ADR 0313 |
| 0305 | [New work defaults to 1.x, not 1.0 (amends ADR 0207)](0305-new-work-defaults-to-1x.md) | accepted | ADR 0314 |
| 0306 | [Transfers as the current account's share of national income (amends ADR 0100)](0306-transfers-as-a-share-of-national-income.md) | accepted | ADR 0315 |
| 0307 | [Invert PIGL on the shares the run spends, clamps included (amends ADR 0094)](0307-invert-pigl-on-the-clamped-shares.md) | accepted | ADR 0316 |
| 0308 | [Trade imbalances: balanced final demand, current-account shares and the observed path (amends ADR 0100)](0308-trade-imbalances-balanced-final-demand-and-the-current-account-path.md) | accepted | ADR 0318 to 0321, 0299, 0300 |
| 0309 | [Ensemble spread at P3 comes from register priors](0309-ensemble-spread-from-register-priors.md) | accepted | ADR 0322 |
| 0310 | [P3 ships the gate's workbench views; the rest of the lab UI follows the gate (amends ADR 0207)](0310-p3-ships-gate-views-lab-ui-after.md) | accepted | ADR 0323 |
| 0311 | [Accept the late-game flatness gate, per-good budget lines and bounded state tables (accepts ADRs 0234 to 0236)](0311-accept-flatness-budget-and-bounds-adrs.md) | accepted | ADR 0234, ADR 0235, ADR 0236 |
| 0312 | [Accept the built pre-P3 ADRs that still read proposed](0312-accept-built-pre-p3-adrs.md) | accepted | none new |
| 0313 | [Re-rate the 1.0 plan at the pre-P3 gate (amends ADR 0248)](0313-re-rate-the-1-0-plan-at-the-pre-p3-gate.md) | accepted | ADR 0324, ADR 0325 |
| 0314 | [Held-out sources register and the C7 guard](0314-held-out-sources-register-and-c7-guard.md) | accepted | none yet |
| 0315 | [Snapshot chunks are zstd pieces of the canonical bytes, not Arrow tables](0315-snapshot-chunks-are-zstd-canonical-bytes.md) | accepted | ADR 0326 |
| 0316 | [T2b posts netted legs; posting stops copying and zeroing per-chunk vectors](0316-net-the-t2b-ledger-journal.md) | accepted | ADR 0331 |
| 0317 | [Canonical summation order, province slices of the ledger and goods-innermost dispatch blocks](0317-summation-order-and-goods-layout.md) | accepted | ADR 0327, ADR 0328, ADR 0329, ADR 0330 |
| 0318 | [Accept ADR 0212 and the built parts of ADRs 0211 and 0128 as built](0318-accept-history-retention-and-run-files-as-built.md) | accepted | none new |
| 0319 | [Good-major pipeline slots and parallel tick checks for the 45-goods budget](0319-good-major-pipeline-and-parallel-tick-checks.md) | accepted | ADR 0332, ADR 0333, ADR 0334 |
| 0332 | [Status of ADR 0108 (estimation windows and long-run lanes)](0332-status-of-adr-0108-estimation-windows.md) | accepted | none new |
| 0333 | [Prebuilt redistributable pack at first run (amends ADR 0215)](0333-prebuilt-redistributable-pack-at-first-run.md) | accepted | ADR 0379 |
| 0334 | [Linux app for the 1.0 Steam release (amends ADR 0216)](0334-linux-app-for-the-steam-release.md) | accepted | ADR 0380 |
| 0335 | [Accept the P4 population ADRs and fix the P4 gate tolerances](0335-accept-p4-population-adrs-and-gate-tolerances.md) | accepted | ADR 0335 |
| 0336 | [Border and non-tariff edit targets for the showcase scenarios](0336-border-and-ntb-edit-targets.md) | accepted | ADR 0336, ADR 0337 |
| 0337 | [Accept the P5 money and fiscal ADRs](0337-accept-p5-money-and-fiscal-adrs.md) | accepted | none yet |
| 0338 | [Money-anchored split price rule (P5 Branch E1)](0338-money-anchored-price-rule.md) | accepted | ADR 0338, ADR 0339 |
| 0339 | [Bounded price gap at zero output under the money anchor (P5 Branch E2)](0339-bounded-gap-at-zero-output.md) | accepted | ADR 0340, ADR 0341 |
| 0340 | [Drop usage statistics for 1.0](0340-drop-usage-statistics-for-1.0.md) | accepted | ADR 0342 |
| 0341 | [Stop the island money sink at x10 (P5 Branch E3)](0341-island-money-sink.md) | accepted | none yet |
| 0342 | [Anchor the price level on cells that trade (P5 Branch E3)](0342-anchor-index-over-traded-cells.md) | accepted | ADR 0343, ADR 0344, ADR 0345 |
| 0343 | [Licences for the simulator and the game](0343-licences-for-simulator-and-game.md) | accepted | ADR 0346, ADR 0347, ADR 0348 |
| 0344 | [Game licence and CLA process](0344-game-licence-and-cla-process.md) | accepted | ADR 0349, ADR 0350, ADR 0351, ADR 0352 |
| 0345 | [Process laws from the 12 November retrospective](0345-retrospective-process-laws.md) | accepted | ADR 0353, ADR 0354, ADR 0355 |
| 0346 | [Storage-on calibration of a pack for the RFC 0286 screen](0346-storage-on-calibration-for-the-rfc-0286-screen.md) | accepted | ADR 0356 |
| 0347 | [EIA calibrates the energy rows; IEA balances stay held out](0347-eia-calibrates-energy-iea-held-out.md) | accepted | ADR 0357 |
| 0348 | [EIA electricity series replace Ember](0348-electricity-source-after-ember.md) | accepted | ADR 0358 |
| 0349 | [Government ledger account for the fiscal system](0349-government-ledger-account.md) | accepted | ADR 0359, ADR 0360, ADR 0361, ADR 0362, ADR 0363 |
| 0350 | [Pass bands for the free moments at the P4 and P5 gates](0350-free-moment-pass-bands.md) | accepted | ADR 0364, ADR 0365 |
| 0351 | [Capital stock enters production; investment orders at the calibrated GFCF share](0351-capital-stock-in-production.md) | accepted | ADR 0366 |
| 0352 | [Banks F1: five archetypes, and the capital gap that feeds the zombie band](0352-banks-f1-capital-gap.md) | accepted | ADR 0367, ADR 0368, ADR 0369 |
| 0353 | [A small calibrated pack in CI and a per-class fit cache](0353-ci-pack-and-fit-cache.md) | accepted | ADR 0370, ADR 0371, ADR 0372, ADR 0373, ADR 0374 |
| 0354 | [Per-class epsilon scale for classes whose border friction clamps at zero](0354-class-epsilon-scale.md) | accepted | ADR 0375, ADR 0376 |
| 0355 | [Good 2 (coal and other mining) takes its own theta class](0355-good-2-theta-class.md) | accepted | ADR 0408, ADR 0409, ADR 0410, ADR 0411, ADR 0412 |
| 0356 | [Rest of world in the small pack is one pseudo-province with weighted distance](0356-small-pack-row-province.md) | accepted | ADR 0377 |
| 0357 | [The small pack records rest of world's member countries and GDP weights](0357-small-pack-row-members.md) | accepted | ADR 0378 |
| 0358 | [Scenario edits may multiply a value instead of setting it](0358-relative-edits.md) | accepted | ADR 0381, 0382 |
| 0359 | [Money system IDs follow the code: 233 energy policy, 234 investment](0359-money-system-ids.md) | accepted | ADR 0383 |
| 0360 | [Epsilon search by a fixed parallel grid, with typed infeasibility](0360-epsilon-grid-search.md) | accepted | ADR 0384 to 0387 |
| 0361 | [Per-good Newton solve for the stage 2 scaling, and nest hygiene in the epsilon fit](0361-newton-scaling-solve.md) | accepted | ADR 0388 to 0393 |
| 0362 | [Newton scaling: step control as measured, and two criteria the spike could not meet](0362-newton-step-control-as-measured.md) | accepted | ADR 0394 to 0396 |
| 0363 | [Steel capacity comes from the GEM Global Iron and Steel Tracker](0363-steel-capacity-from-gem-tracker.md) | accepted | ADR 0397 |
| 0364 | [Derivative-based border friction fit, seeded rounds, and the joint system deferred](0364-derivative-nu-fit.md) | accepted | ADR 0398 to 0402 |
| 0365 | [Accept ADR 0228 for P5a as the external-balance closure, with the credit limit](0365-accept-adr-0228-external-balance-closure.md) | accepted | none yet |
| 0366 | [Build design for the ADR 0228 external-balance closure in P5a](0366-adr-0228-build-design.md) | accepted | ADR 0403 to 0407 |
| 0367 | [Anchor the ADR 0228 rate expectation to relative purchasing power](0367-ppp-anchor-for-the-rate-rule.md) | accepted | ADR 0413 |
| 0368 | [Accept the E3 gap for P5a and defer the currency closure to P5b](0368-defer-the-currency-closure-to-p5b.md) | accepted | ADR 0414 |
| 0369 | [Per-class distance elasticity for the held-out H2 misses](0369-class-distance-elasticity.md) | accepted | ADR 0415, ADR 0652, ADR 0653 |
| 0370 | [Like-for-like Brexit shock and the owner of the remaining gap](0370-brexit-band-like-for-like.md) | accepted | ADR 0549, ADR 0550, ADR 0551 |
| 0371 | [One price clip for every good, for the border x10 restart](0371-one-price-clip-for-every-good.md) | accepted | ADR 0543, ADR 0544 |
| 0372 | [US-China 2018 welfare sign: decompose before classifying](0372-us-china-welfare-sign.md) | accepted | ADR 0416 |
| 0373 | [Section switches reachable from a run](0373-section-switches-from-a-run.md) | accepted | ADR 0417, ADR 0418, ADR 0419 |
| 0374 | [Finite-difference step of the HANK reference after the brute-force miss](0374-hank-reference-difference-step.md) | accepted | ADR 0420 |
| 0375 | [Accept the P9 calibration and validation ADRs](0375-accept-the-p9-adrs.md) | accepted | none new |
| 0376 | [Moving reference: population on the path and the trend wage step](0376-moving-reference-population-and-trend-wage.md) | accepted | ADR 0421 |
| 0377 | [Edit targets for a demand shift and an inventory shock, and the E2 speed shocks](0377-demand-and-inventory-edit-targets.md) | accepted | ADR 0422, ADR 0423, ADR 0424, ADR 0425 |
| 0378 | [Score the border x10 criteria on a pre-registered ensemble](0378-x10-scored-on-a-pre-registered-ensemble.md) | accepted | ADR 0426 |
| 0379 | [The neural networks of simulation-based inference are written in-tree](0379-in-tree-neural-network.md) | accepted | ADR 0427, ADR 0428 |
| 0380 | [The basis of each PWT price level in the pack](0380-price-level-basis-in-the-pack.md) | accepted | ADR 0429 |
| 0381 | [Leave-one-region-out: every country's region in the pack, and the runner](0381-leave-one-region-out-runner.md) | accepted | ADR 0430, ADR 0431 |
| 0382 | [The E2 macro series, ensembles and calibration search](0382-e2-macro-series-ensembles-and-search.md) | accepted | ADR 0432, ADR 0433, ADR 0434, ADR 0435, ADR 0436 |
| 0383 | [Scenario format version, the pack hash, and opening a scenario across builds](0383-scenario-format-version-and-opening-across-builds.md) | accepted | ADR 0437 to ADR 0440 |
| 0384 | [Every V2 fact and 15.7 micro target is a target, a held-out test or not computable](0384-v2-facts-target-test-or-not-computable.md) | accepted | ADR 0467, ADR 0468, ADR 0469, ADR 0470 |
| 0385 | [The natural-experiment table for 1.0: episodes, resolution and the sealed window](0385-natural-experiments-for-1-0.md) | accepted | ADR 0441, ADR 0442, ADR 0443 |
| 0386 | [IO imputation: a leave-one-out check on the ICIO economies](0386-io-imputation-leave-one-out-check.md) | accepted | ADR 0444, ADR 0445, ADR 0446 |
| 0387 | [The free-parameter count and the cap of 60 in `ceteris-rows check`](0387-free-parameter-count.md) | accepted | ADR 0447 |
| 0388 | [Save, open and autosave in the app](0388-app-save-open-and-autosave.md) | accepted | ADR 0452 to ADR 0456 |
| 0389 | [The app's settings file](0389-app-settings-file.md) | accepted | ADR 0457, ADR 0458, ADR 0459 |
| 0390 | [Scoring against the first release, and real-time data at each origin](0390-first-release-scoring-and-real-time-origins.md) | accepted | ADR 0460, ADR 0461, ADR 0462 |
| 0391 | [Ensemble spread: business-cycle generators and initial-data draws](0391-ensemble-spread-shocks-and-initial-data.md) | accepted | ADR 0463 to ADR 0466 |
| 0393 | [The tick map's stability radius as a standing flagship diagnostic](0393-tick-map-stability-radius.md) | accepted | ADR 0471, ADR 0472 |
| 0392 | [Threading tangents through the P2 tick](0392-tangents-through-the-p2-tick.md) | accepted | ADR 0473, ADR 0474, ADR 0475 |
| 0395 | [Goods holdings in the tangent shadow](0395-goods-tangents.md) | accepted | ADR 0479 |
| 0396 | [Data assimilation for 1.0 is the origin packs; sequential filtering moves to 1.x](0396-assimilation-for-1-0-is-the-origin-packs.md) | accepted | ADR 0482 |
| 0397 | [High contrast, reduced motion and reduced transparency](0397-high-contrast-reduced-motion-and-transparency.md) | accepted | ADR 0480, ADR 0481, ADR 0483 |
| 0398 | [Inflation expectations per currency area](0398-inflation-expectations-per-currency-area.md) | accepted | ADR 0484, ADR 0485, ADR 0486, ADR 0487, ADR 0488 |
| 0399 | [Free parameters of 1.0 to the cap: coverage and sovereign spreads from data](0399-free-dof-to-the-cap.md) | accepted | ADR 0489, ADR 0490, ADR 0491 |
| 0405 | [Good-level tariffs and pair effects for the direct theta per class](0405-good-level-tariffs-for-theta.md) | accepted | ADR 0503, ADR 0504, ADR 0505 |
| 0406 | [The inventory gain inside the price rule's stability region](0406-inventory-gain-inside-the-stability-region.md) | accepted | ADR 0506, ADR 0507, ADR 0508 |
| 0407 | [How the loss write-off threshold P148 is identified](0407-write-off-threshold-identification.md) | superseded (RFC 0604) | ADR 0509 |
| 0408 | [The wage rule's stability condition, a per-province gain cap, and P39's range](0408-wage-rule-stability-and-gain-cap.md) | accepted | ADR 0510, ADR 0511, ADR 0512, ADR 0513 |
| 0409 | [A class short at scale 0 is judged at the settled state of the class fit](0409-short-at-scale-zero-at-the-settled-state.md) | accepted | ADR 0514 |
| 0410 | [The fill reference on flat provinces, and a fixed seed for its property](0410-fill-reference-on-flat-provinces.md) | accepted | ADR 0515, ADR 0516 |
| 0411 | [What each RFC 0350 band measures, and the border pass-through score](0411-what-each-rfc-0350-band-measures.md) | accepted | ADR 0517, ADR 0518 |
| 0412 | [Skill groups and sector switching: acceptance and landing](0412-skill-groups-and-sector-switching-landing.md) | accepted | ADR 0519, ADR 0520, ADR 0521, ADR 0522, ADR 0523, ADR 0524 |
| 0413 | [The country-to-currency table and the currency switches](0413-country-currency-table.md) | accepted | ADR 0525, ADR 0526, ADR 0527 |
| 0414 | [Decisions under Antonio's standing rule](0414-decisions-under-the-standing-rule.md) | accepted | ADR 0528 |
| 0415 | [The scope of the P2 gradient check at RFC 0392 step 3](0415-gradient-check-scope-at-step-3.md) | accepted | ADR 0529 |
| 0416 | [The smoothed calibration build and the RFC 0392 step 4 checks](0416-smoothed-build-and-the-step-4-checks.md) | accepted | ADRs 0530 to 0532 |
| 0417 | [A soft clamp for the smoothed step clip](0417-soft-clamp-for-the-smoothed-step-clip.md) | accepted | ADR 0533 |
| 0418 | [The price and wage criterion of the 12-tick check](0418-price-and-wage-criterion-of-the-12-tick-check.md) | accepted | ADR 0534 |
| 0419 | [The rational-expectations storage switch](0419-rational-expectations-storage-switch.md) | accepted | ADRs 0535 to 0542 |
| 0420 | [The E3 x10 ensemble's C1 band under one price clip](0420-e3-x10-ensemble-band-under-one-price-clip.md) | accepted | ADR 0545 |
| 0421 | [The supply-shock table and the series behind each stored good's sigma](0421-supply-shock-table-and-series.md) | accepted | ADRs 0546 to 0548 |
| 0422 | [A group held at its nu bracket is judged at the settled class scales](0422-held-group-at-the-settled-class-scales.md) | accepted | ADR 0552 |
| 0423 | [Labour capped by the same-tick local chain](0423-labour-capped-by-the-same-tick-local-chain.md) | accepted | ADRs 0553 to 0555 |
| 0424 | [Agriculture's shock in calories, about a line in levels, from 1961](0424-agriculture-shock-in-calories-about-a-line-in-levels.md) | accepted | ADRs 0556 to 0558 |
| 0425 | [Which Human Mortality Database series the pack reads](0425-which-hmd-series-the-pack-reads.md) | accepted | ADRs 0559 to 0561 |
| 0426 | [The anchored price gains capped at their stability limits](0426-anchored-gains-capped-at-their-stability-limits.md) | accepted | ADRs 0562 to 0564 |
| 0427 | [Reference counterfactuals solved by continuation from the base economy](0427-reference-counterfactuals-by-continuation.md) | accepted | ADR 0565 |
| 0428 | [The reference's labour closure: a wage floor at the value of non-employment](0428-reference-labour-closure-nonemployment.md) | accepted | ADRs 0566 to 0568 |
| 0429 | [The wage floor with frictions on: a bound on the wage step](0429-wage-floor-with-frictions-on.md) | accepted | ADR 0569, ADR 0570 |
| 0430 | [E3 without the credit line on traded input orders](0430-e3-without-the-input-credit-line.md) | accepted | ADR 0571 |
| 0431 | [The stability radius over 600 ticks, with its resolution](0431-stability-radius-window-and-resolution.md) | accepted | ADR 0572 |
| 0432 | [The stock term's limits under the anchored rule and in coupled blocks](0432-stock-term-limits-anchored-and-block.md) | accepted | ADR 0573, ADR 0574, ADR 0575 |
| 0433 | [Critical inputs: partial Leontief at the ten goods](0433-critical-inputs.md) | accepted | ADR 0576, ADR 0577, ADR 0578, ADR 0579, ADR 0580 |
| 0434 | [The tariff experiment against the reference equilibrium](0434-tariff-reference-comparison.md) | accepted (RFC 0441) | ADR 0581, ADR 0582, ADR 0583, ADR 0584, ADR 0585 |
| 0435 | [How fast sourcing adjusts to a tariff: rho by indirect inference](0435-short-run-trade-elasticity.md) | accepted | ADR 0586, ADR 0587, ADR 0588, ADR 0589, ADR 0590 |
| 0436 | [The origin gain's block cap from the anchored rule's own block map](0436-anchored-origin-gain-block-cap.md) | accepted | ADR 0591, ADR 0592, ADR 0593 |
| 0437 | [The tariff comparison's reference at the drifted fundamentals of the tick read](0437-reference-at-drifted-fundamentals.md) | accepted | ADR 0594, ADR 0595 |
| 0438 | [Coupled-block limits measured at the run's own parameters](0438-block-limits-at-run-parameters.md) | accepted | ADR 0596, ADR 0597 |
| 0439 | [A block's gain scale checked stable from the run's gains to its edge](0439-block-scale-stable-segment.md) | accepted | ADR 0598 |
| 0440 | [The reference solver's Newton steps backtracked by a nonmonotone Armijo test](0440-newton-nonmonotone-line-search.md) | accepted | ADR 0599 |
| 0441 | [Grading the tariff comparison where its adjustment has settled](0441-c4-settled-horizon.md) | accepted | ADR 0606, ADR 0607, ADR 0608 |
| 0442 | [Labour's cost after RFCs 0408 and 0423, and the regression gate's baseline](0442-labour-cost-and-the-regression-baseline.md) | accepted (RFC 0443) | ADR 0600, ADR 0601 |
| 0443 | [A rebased regression baseline: which run it is and what it may absorb](0443-rebased-baseline-run-and-attribution.md) | accepted (RFC 0444) | ADR 0602, ADR 0603 |
| 0444 | [A rebased baseline's cost ratio: one per implementation step, and how a fixed excess clears](0444-baseline-ratio-per-implementation-step.md) | accepted | ADR 0604, ADR 0605 |
| 0445 | [The equilibrium comparison as a workbench table](0445-reference-comparison-table.md) | accepted | ADR 0609 |
| 0446 | [P4 gate item 1: WPP 2024 and WUP 2025's degree of urbanisation](0446-p4-gate-un-vintage-and-urban-definition.md) | accepted | ADR 0610, ADR 0611 |
| 0447 | [An Arnoldi screen before the block radius measurement](0447-block-radius-arnoldi-screen.md) | accepted | ADR 0612 |
| 0448 | [The anchor gain kappa_m capped at its block limit, and anchored blocks that fail loud](0448-anchored-nominal-gain-block-cap.md) | accepted | ADR 0613, ADR 0614 |
| 0449 | [Capital that buys its goods: enterprises pay for the pipeline, pops save the investment share](0449-capital-buys-its-goods.md) | accepted | ADR 0615, ADR 0616 |
| 0450 | [Capital by asset class, switched on from a run](0450-capital-asset-classes.md) | accepted | ADR 0617, ADR 0618 |
| 0451 | [P5a gate item 2 pre-registered: the policy-rate shock, its windows and its scoring](0451-p5a-policy-shock-preregistration.md) | accepted | ADR 0619, ADR 0620, ADR 0621 |
| 0452 | [The exchange-rate rule in the layer's convention: a policy-rate rise appreciates](0452-fx-rule-rate-convention.md) | accepted | ADR 0622 |
| 0453 | [The sector matrices from the ledger and its journal](0453-sector-matrices-from-the-ledger.md) | accepted | ADR 0623 to ADR 0626 |
| 0454 | [One record each for government debt and a central bank's reserves](0454-one-record-debt-reserves.md) | accepted | ADR 0627 to ADR 0630 |
| 0455 | [B1, a country price term on the external balance: deferred to the credit limit](0455-b1-price-closure-deferred.md) | deferred | none |
| 0456 | [The tatonnement fallback keeps an Anderson step only where the step shrinks](0456-anderson-step-guard.md) | accepted | ADR 0631 |
| 0457 | [The workbench steps at most 1,800 ticks per request](0457-workbench-replay-budget.md) | accepted | ADR 0632 |
| 0458 | [Sourcing inertia holds quantities, not expenditure shares](0458-short-run-quantity-weights.md) | accepted | ADR 0633, ADR 0634 |
| 0459 | [A border share target on the share's floor is met below the bracket's top](0459-targets-met-on-the-share-floor.md) | accepted | ADR 0635, ADR 0636 |
| 0460 | [S12 stays off, and the one-year level is filed against theta](0460-s12-off-record.md) | accepted | ADR 0637, ADR 0638, ADR 0639 |
| 0461 | [The energy wedge on one destination basis](0461-energy-wedge-destination-basis.md) | accepted | ADR 0640, ADR 0641, ADR 0642, ADR 0643 |
| 0462 | [A class distance coefficient the flows do not identify is named, not matched](0462-unidentified-distance-coefficients.md) | accepted | ADR 0644, ADR 0645, ADR 0646 |
| 0463 | [Scoring a joint forecast: the energy and variogram scores](0463-joint-forecast-scores.md) | accepted | ADR 0647, ADR 0648 |
| 0464 | [Checking an observation against the simulations before trusting NPE](0464-npe-misspecification-check.md) | accepted | ADR 0649, ADR 0650, ADR 0651 |
| 0466 | [The shipping-density operator from sea-lane flows](0466-shipping-density-operator.md) | accepted | ADR 0654, ADR 0655, ADR 0656 |
| 0467 | [Lab-UI additions from the player study: nested tooltips, goods balance, first divergence, edit preview](0467-lab-ui-additions-from-the-player-study.md) | accepted | ADR 0657 to ADR 0661 |
| 0468 | [Section 19 and the core SPEC record the architecture as built](0468-architecture-as-built.md) | accepted | ADR 0662, ADR 0663, ADR 0664 |
| 0469 | [Section 4.4 and the population SPEC record the population schedule as built](0469-population-schedule-as-built.md) | accepted | ADR 0665, ADR 0666 |
| 0470 | [S12 nests V1 through the consumption rule](0470-s12-nests-through-consumption.md) | accepted | ADR 0667, ADR 0668 |
| 0471 | [System 231 is the exchange-rate rule](0471-system-231-is-the-exchange-rate-rule.md) | accepted | ADR 0669 |
| 0472 | [Currency-union entries and dollarizations as replay events](0472-currency-union-entries-as-replay-events.md) | accepted | ADR 0670, ADR 0671, ADR 0672, ADR 0673, ADR 0674, ADR 0675, ADR 0676 |
| 0473 | [Central banks in 2000 from the pack: regimes, r* and P35](0473-central-banks-in-2000-from-the-pack.md) | accepted | ADR 0677, ADR 0678, ADR 0679, ADR 0680, ADR 0681, ADR 0682 |
| 0474 | [Inputs of the 2000 regimes and targets](0474-inputs-of-the-2000-regimes-and-targets.md) | accepted | ADR 0683, ADR 0684, ADR 0685 |
| 0475 | [The output gap of the policy rule](0475-output-gap-of-the-policy-rule.md) | accepted | ADR 0686 |
| 0476 | [How the coupling register is checked](0476-coupling-register-check.md) | accepted | ADR 0687 |
| 0477 | [The 7.4 investment rule: a country total on the user cost, an anchored logit over cells](0477-quarterly-investment-rule.md) | accepted | ADRs 0688 to 0697 |
| 0479 | [The settlement class size elasticity from the literature, and a class amenity inverted on the 1995 to 2000 drift](0479-settlement-class-amenity.md) | accepted | ADRs 0702 to 0704 |
| 0480 | [The buffer-stock consumption rule: an impact propensity apart from the wealth correction](0480-buffer-stock-consumption-rule.md) | accepted | ADRs 0705 to 0709 |
| 0481 | [One-off transfers: a policy edit and a flow kind that expected income ignores](0481-one-off-transfers.md) | accepted | ADR 0710, ADR 0711 |
| 0482 | [Currency-union entry at a cross rate: converting the entrant's local state](0482-union-entry-at-a-cross-rate.md) | accepted | ADR 0712, ADR 0713, ADR 0714, ADR 0715 |
| 0483 | [The population pack tables for 2000](0483-population-pack-tables.md) | accepted | ADRs 0716 to 0721 |
| 0484 | [Twenty-one age bands, the open band closed by life expectancy at 100](0484-twenty-one-age-bands.md) | accepted | ADR 0722, ADR 0723, ADR 0724 |
| 0485 | [Storage speculation intensity psi for agriculture](0485-storage-psi-for-agriculture.md) | accepted | ADR 0732, ADR 0733 |
| 0486 | [Education progression: yearly rates from five-year ratios, and the entry into 15-19](0486-education-progression-cadence.md) | accepted; D1, D2 superseded by RFC 0488 | ADR 0725, ADR 0726, ADR 0727 |
| 0487 | [Cohorts for pack countries without WPP rows, and provinces without persons](0487-cohorts-without-wpp-rows.md) | accepted | ADR 0728, ADR 0729 |
| 0488 | [Education progression: rates fitted to the reconstruction's five-year change](0488-education-progression-fitted-rates.md) | accepted | ADR 0730, ADR 0731 |
| 0489 | [Mortality for pack countries without WPP rows or without adults](0489-mortality-without-wpp-rows-or-adults.md) | accepted | ADR 0734, ADR 0735 |
| 0490 | [The small pack's own border fit and rest of world's consolidated home share](0490-small-pack-border-fit-and-rest-of-world-share.md) | accepted | ADR 0736, ADR 0737 |
| 0491 | [Fertility for merged pack countries and countries without women 15 to 49](0491-fertility-for-merged-countries-and-countries-without-women.md) | accepted | ADR 0738, ADR 0739, ADR 0740 |
| 0492 | [UN Demographic Yearbook tables from UNdata: adopt with attribution](0492-undata-demographic-yearbook-licence.md) | accepted | ADR 0741 |
| 0493 | [WPP rows of pack territories that WPP counts inside another country](0493-wpp-rows-of-territories-inside-another-country.md) | accepted | ADR 0742 |
| 0494 | [Sources for HIV, TB, the skill premium and fuel wedges in 2000](0494-hiv-tb-skill-premium-and-fuel-wedge-sources.md) | accepted | ADR 0743, ADR 0744, ADR 0745, ADR 0746 |
| 0495 | [The storage expectation under the money-anchored rule](0495-storage-expectation-under-the-anchored-rule.md) | accepted | ADR 0747 |
| 0496 | [The exchange-rate rule is positive at every financier position](0496-fx-rate-rule-domain.md) | accepted | ADR 0748, ADR 0749, ADR 0750, ADR 0751 |
| 0497 | [Reading the Demographic Yearbook table into `econ_headship`](0497-headship-table.md) | accepted | ADR 0752, ADR 0753, ADR 0754, ADR 0755, ADR 0756 |
| 0498 | [The exchange-rate premium is on the position over current nominal output](0498-fx-premium-nominal-scale.md) | accepted | ADR 0757, ADR 0758, ADR 0759, ADR 0760, ADR 0761, ADR 0762 |
| 0499 | [A settled class fit meets its data at the nu it returns](0499-class-fit-checked-at-the-returned-nu.md) | accepted | ADR 0763, ADR 0764 |
| 0500 | [What the border x10 row of RFC 0350 reads](0500-x10-row-measured.md) | accepted | ADR 0765, ADR 0766 |
| 0501 | [Headship from a record with only both-sex rows](0501-headship-total-sex-rows.md) | accepted | ADR 0767, ADR 0768 |
| 0502 | [The policy-shock gate runs the investment rule, and reads the shocked numeraire's rate](0502-policy-shock-gate-sections.md) | accepted | ADR 0769, ADR 0770 |
| 0503 | [Headship from a record with only all-ages households](0503-headship-all-ages-records.md) | accepted | ADR 0771, ADR 0772, ADR 0773 |
| 0504 | [When the policy-shock gate's credit criterion is read](0504-policy-shock-credit-gate.md) | accepted | ADR 0774 |
| 0505 | [Headship groups whose size rows leave out sizes](0505-headship-partial-size-groups.md) | accepted | ADR 0775 |
| 0506 | [Delete the ensemble lanes](0506-delete-ensemble-lanes.md) | accepted | ADR 0776 |
| 0507 | [Wire-or-park: route choice, core's fixture API and the scorer](0507-wire-or-park-route-choice-core-and-scorer.md) | accepted | ADRs 0777 to 0783 |
| 0508 | [A switch register generated from the code and checked on every PR](0508-switch-register.md) | accepted | ADR 0784, ADR 0785 |
| 0509 | [The econ world's event log, written first by the regime hazards](0509-econ-event-log.md) | accepted | ADRs 0786 to 0789 |
| 0510 | [The quarterly and annual econ steps run as Quarterly and Annual systems](0510-scheduler-cadences.md) | accepted | ADR 0790, ADR 0791 |
| 0511 | [The macro benchmarks' predictive distributions and the log score](0511-benchmark-densities-and-log-score.md) | accepted | ADRs 0792 to 0795 |
| 0512 | [Held-out files open only in the scorer](0512-held-out-files-open-only-in-the-scorer.md) | accepted | ADRs 0796 to 0798 |
| 0513 | [The data state's input stocks at the order-up-to level](0513-data-state-input-stocks-at-the-order-up-to-level.md) | accepted | ADR 0799 |
| 0514 | [Register moments for P40 and P41](0514-register-moments-for-p40-and-p41.md) | accepted | ADR 0800, ADR 0801 |
| 0515 | [Neural surrogates for history matching: a deep ensemble behind one emulator interface](0515-neural-surrogates-for-history-matching.md) | accepted | ADRs 0802 to 0804 |
| 0516 | [The Gaussian-process emulator takes a Matern 5/2 kernel](0516-gp-emulator-matern-kernel.md) | accepted | ADRs 0805, 0806 |
| 0517 | [A member's seed drives its run, and a workbench branch is the CLI's member](0517-member-seed-and-one-run-per-hash.md) | accepted | ADRs 0807 to 0810 |
| 0518 | [Building an origin pack: dated inputs, gap filling at an origin, and the run's start year](0518-origin-pack-build.md) | accepted | ADRs 0811 to 0813 |
| 0519 | [Before a second origin: the pack format and the county lock](0519-pack-format-and-county-lock-across-origins.md) | accepted | ADR 0814, ADR 0815 |
| 0520 | [Country codes and borders at the 2005 and 2010 origins](0520-country-codes-at-the-2005-and-2010-origins.md) | accepted | ADR 0816 |
| 0521 | [Forecast comparison tests: Diebold-Mariano and Giacomini-White](0521-forecast-comparison-tests.md) | accepted | ADR 0817, ADR 0818 |
| 0522 | [Scoring the VAR benchmark's joint forecast by the energy and variogram scores](0522-joint-gaussian-benchmark-scores.md) | accepted | ADR 0819, ADR 0820 |
| 0523 | [Section 17.2 alternatives S09 and S11 as tick-0 switch edits](0523-section-17-2-alternatives-as-switch-edits.md) | accepted | ADR 0821, ADR 0822 |
| 0524 | [Shipping density: domestic legs by sea](0524-shipping-density-domestic-sea-legs.md) | accepted | ADR 0823, ADR 0824, ADR 0825 |
| 0525 | [External model benchmarks: Wiese et al. and BeforeIT.jl](0525-external-model-benchmarks.md) | accepted | ADR 0826, ADR 0827, ADR 0828 |
| 0526 | [Scorecard comparison tests across countries](0526-panel-forecast-comparison-tests.md) | accepted | ADR 0829, ADR 0830, ADR 0831 |
| 0527 | [The fair ensemble variogram score](0527-fair-variogram-score.md) | accepted | ADR 0832 |
| 0529 | [Ties in the D3 ranking and the country count of the welfare median](0529-d3-ranking-ties-and-country-count.md) | accepted | ADR 0837, ADR 0838 |
| 0530 | [Least-iceberg legs from a run](0530-least-iceberg-paths-from-a-run.md) | accepted | ADR 0839 |
| 0531 | [The anchored block scale moves the rule's three gains together](0531-anchored-joint-gain-scale.md) | accepted | ADRs 0840, 0841 |
| 0532 | [US-China 2018 welfare: a band per unit of the shock, from both signs of the evidence](0532-us-china-welfare-per-unit-of-the-shock.md) | accepted | ADRs 0842, 0843, 0844 |
| 0533 | [Origins 2019 and 2022 give the sealed window its macro scores](0533-sealed-window-origins.md) | accepted | ADRs 0845, 0846 |
| 0534 | [Country codes and borders at the 2019 and 2022 origins](0534-country-codes-at-the-2019-and-2022-origins.md) | accepted | ADRs 0847, 0848 |
| 0535 | [The scored rolling origins are the pre-registered ones](0535-scored-rolling-origins.md) | accepted | ADR 0849 |
| 0536 | [Decision status in the registry, and a sweep of the proposed decisions code cites](0536-decision-status-in-the-registry.md) | accepted | ADRs 0850, 0851, 0852 |
| 0537 | [Spec text brought to the built code: estimation, data pipeline, trade policy, anchor sums, benchmark gate](0537-spec-text-to-the-built-code.md) | accepted | ADRs 0853 to 0857 |
| 0538 | [Gradient-based variational inference moves to after 1.0](0538-variational-inference-after-1-0.md) | accepted | ADR 0858 |
| 0539 | [The pack manifest records what the build opened](0539-pack-manifest-provenance.md) | accepted | ADRs 0859 to 0864 |
| 0540 | [Pack reading and run output move into ceteris-econ-io](0540-econ-io-crate.md) | accepted | ADRs 0865 to 0867 |
| 0541 | [Z13 (T1): the wage rule and the criterion stand; the test moves to a Marshall-Lerner world at the fitted wage speeds](0541-z13-wage-speed-and-world.md) | accepted | none |
| 0542 | [Government ledger accounts and fiscal money flows: the 2000 debt, each revenue instrument's payer, interest timing and the budget check](0542-government-ledger-accounts.md) | accepted | ADRs 0868 to 0874 |
| 0543 | [The annual r* update runs HLW's quarterly model on quarterly aggregates](0543-hlw-annual-mapping.md) | accepted | ADRs 0875 to 0880 |
| 0544 | [The quarterly r* filter's peg-break restart and its values before the origin](0544-hlw-restart-and-pre-origin-values.md) | accepted | ADR 0881, ADR 0882 |
| 0545 | [Fiscal pack tables: columns, sources and the values no table holds](0545-fiscal-pack-tables.md) | accepted | ADRs 0883 to 0891 |
| 0546 | [Fiscal tables: gap years, combined rates and zero denominators](0546-fiscal-tables-gap-years-combined-rates-zero-denominators.md) | accepted | ADRs 0892 to 0894 |
| 0547 | [Mortality on each country's own 2000 life table, education levels that keep its deaths](0547-national-mortality-standard.md) | accepted | ADRs 0895 to 0898 |
| 0548 | [Each origin re-estimates HLW on the data released by its 1 January](0548-hlw-estimates-per-origin.md) | accepted | ADRs 0899 to 0901 |
| 0549 | [Fiscal start values: an informal output share and national-accounts royalties](0549-fiscal-informality-and-royalty-sources.md) | accepted | ADRs 0902, 0903 |
| 0550 | [General sales taxes in the VAT instrument](0550-general-sales-taxes-in-the-vat-instrument.md) | accepted | ADRs 0904, 0905 |
| 0551 | [HLW's per-origin runs keep latest-vintage inputs, with the US revision effect reported](0551-hlw-real-time-inputs.md) | accepted | ADR 0906 |
| 0552 | [Fiscal tables put fiscal-year reporters on calendar years](0552-fiscal-year-reporters.md) | accepted | ADR 0907 |
| 0553 | [Edit targets for an export tax, a money-stock scale and fixed-price final demand](0553-toy-edit-targets.md) | accepted | ADRs 0908 to 0911 |
| 0554 | [ADR 0898's crude death rate is the kernel's year, and a split country is held to its parts](0554-mortality-wpp-measure.md) | accepted | ADRs 0912, 0913 |
| 0555 | [The population kernel's monthly deaths and births carry their rounding remainders](0555-pop-rounding-carry.md) | accepted; D1 and D2 superseded by RFC 0563 | ADRs 0914 to 0916 |
| 0556 | [The population kernel dies at life-table rates, ages every month and holds infants apart](0556-pop-life-table-flows.md) | accepted | ADRs 0917 to 0921 |
| 0557 | [The tariff comparison's reference is continued from the calibration's own root](0557-reference-drift-continuation.md) | accepted | ADR 0922 |
| 0558 | [ADR 0898's e0 and band rates are measured on the kernel's own flows](0558-pop-criterion-measure.md) | accepted | ADR 0923 |
| 0559 | [The reference reads a cell near its shutdown edge from its marginal cost](0559-reference-near-the-shutdown-edge.md) | superseded | ADR 0924 |
| 0560 | [Z19 runs as a SIM economy: income tax as the leakage, the consumption rule on](0560-z19-leakage.md) | accepted | ADRs 0925 to 0927 |
| 0562 | [Migration and settlement moves carry their margins and draw who goes where](0562-migration-rounding.md) | accepted; D1 superseded by RFC 0563 | ADRs 0928 to 0933 |
| 0563 | [Deaths, births, exits and departures carry their totals one level above the cell](0563-carried-totals-one-level-up.md) | accepted | ADRs 0934 to 0940 |
| 0564 | [A split country's table is the life table of its parts' pooled rates](0564-combined-life-table-of-a-split-country.md) | accepted | ADRs 0941 to 0944 |
| 0565 | [When and how a country's leader acts](0565-when-and-how-a-leader-acts.md) | accepted | ADRs 0945 to 0954 |
| 0566 | [Carried totals land on the right ages: deaths split by age group first, carries started spread](0566-carried-totals-on-the-right-ages.md) | accepted | ADRs 0955 to 0957 |
| 0567 | [The builder's rate gap compares the rates the kernel dies at](0567-rate-gap-on-the-kernel-rates.md) | accepted | ADR 0958 |
| 0568 | [Lineage by the tables a file feeds, and two sources kept in the public test pack](0568-lineage-per-table-and-two-public-sources.md) | accepted | ADRs 0959, 0960 |
| 0569 | [New entrants to 15-19 carry their education split](0569-carried-entry-split.md) | accepted | ADRs 0961 to 0963 |
| 0570 | [The carried split's residuals are bounded by the number of entries, not the length of the run](0570-bound-of-the-carried-split.md) | accepted | ADR 0964 |
| 0571 | [A shared currency's bank: its largest country's, reading the whole area](0571-a-shared-currencys-bank.md) | accepted | ADRs 0965, 0966 |
| 0572 | [Labour held past the local chain, and one rule for each money split](0572-idle-labour-and-money-splits.md) | accepted | ADRs 0967, 0968 |
| 0573 | [Output before the origin on the bank's trend](0573-hlw-output-before-origin.md) | accepted | ADR 0969 |
| 0574 | [Which goods pay royalties](0574-royalty-goods.md) | accepted | ADR 0970 |
| 0575 | [Tax rates, spending and monthly transfers as scenario edits](0575-fiscal-edit-targets.md) | accepted | ADRs 0971, 0972, 0973 |
| 0576 | [Switching the fiscal system on from its tables](0576-section-fiscal.md) | accepted | ADRs 0974, 0975, 0976 |
| 0577 | [Public capital](0577-public-capital.md) | accepted | ADRs 0977, 0978, 0979 |
| 0578 | [Building the 2000 fiscal tables](0578-building-the-fiscal-tables.md) | accepted | ADRs 0980 to 0985 |
| 0579 | [The migrants table](0579-migrants-table.md) | accepted | ADRs 0986, 0987, 0988 |
| 0580 | [Switching migration on](0580-switching-migration-on.md) | accepted | ADRs 0989 to 0993 |
| 0581 | [Switching settlement on](0581-switching-settlement-on.md) | accepted | ADRs 0994 to 0998 |
| 0582 | [Switching fuel taxes on](0582-switching-fuel-taxes-on.md) | accepted | ADRs 0999 to 1003 |
| 0583 | [The workforce follows the cohorts](0583-workforce-from-the-cohorts.md) | accepted | ADR 1004, ADR 1005, ADR 1006 |
| 0528 | [P142's shipping density: held-out split, score and benchmark in the AIS window](0528-shipping-density-held-out-score.md) | accepted | ADR 0833, ADR 0834, ADR 0835, ADR 0836 |
| 0593 | [The reference carries labour as an unknown where margins are thin](0593-reference-labour-unknowns.md) | accepted | ADR 1032, ADR 1033 |
| 0478 | [Class real wages for the settlement logit: a selection-adjusted premium by income](0478-settlement-class-real-wages.md) | accepted | ADRs 0698 to 0701 |
| 0394 | [User and developer guides in one book, checked on every PR](0394-user-and-developer-guides.md) | accepted | ADR 0476, ADR 0477, ADR 0478 |
| 0400 | [Neural posterior estimation: a mixture density network trained on one prior round](0400-neural-posterior-estimation.md) | accepted | ADR 0492, ADR 0493 |
| 0401 | [Robust NPE: train on simulations carrying the Kennedy-O'Hagan discrepancy](0401-robust-npe-with-known-discrepancy.md) | accepted | ADR 0494 |
| 0402 | [Sources for firm entry and exit rates and for survey inflation expectations](0402-entry-exit-and-survey-expectation-sources.md) | accepted | ADR 0495, ADR 0496 |
| 0403 | [Export notices and table lineage](0403-export-notices-and-table-lineage.md) | accepted | ADR 0497, ADR 0498, ADR 0499 |
| 0404 | [Installed layout, macOS app bundle and flat source-archive names](0404-installed-layout-macos-bundle-and-archive-names.md) | accepted | ADR 0500, ADR 0501, ADR 0502 |
