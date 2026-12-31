## 13. Climate, Shocks and Stochastic Processes

Climate is an endogenous feedback loop (the economy emits, temperature responds, damages hit the economy). After t0 a default run is calendar-blind: every other event comes from a hazard on simulated state, drawn by thinning on uniforms that branches share (ADRs 0241, 0242). Observed history enters only as an optional set of interventions.

### 13.1 Default runs and replay history

| Use | Content | Purpose |
| --- | --- | --- |
| Default | Hazards and fitted generators only, with climate-shifted weather once climate is on; commitments in force at t0 (tariff phase-ins, euro banknotes, projects under construction) are state with completion hazards | Ensembles, open-ended futures, unconditional scorecard |
| Replay | `replay-2000-2024`, applied whole or by family (shocks, policy): observed weather, pandemic seedings, disasters, chokepoint closures, policy and regime changes, named projects, discoveries | Calibration, natural experiments (15.5), conditional scorecard |
| Edits | User interventions on either | Counterfactuals ('no COVID', 'Suez closed for a year') |

Replay is a set of interventions (14.2), logged like any user edit, and never part of a default run (ADR 0241).

The default run's fitted generators include two business-cycle processes per country, monthly AR(1) in logs on productivity and on real government consumption, estimated once on 2000-2010 PWT and WDI data less a linear trend and never tuned to model output, their persistence a World Bank region's, since eleven years say little about one country's, and a country without the data taking its region's median (ADRs 0463, 1237), and draws of initial data where sources disagree or a quantity is imputed (ADR 0465). Innovations and initial-data draws are keyed by (seed, process, entity, tick), so a branch and its baseline share them (14.4; ADR 0464). Recessions remain endogenous: the processes are innovations, and the propagation is the model's. They are built after a spike go (PREREGISTRATION.md section 4; ADR 0466) and the kernel freeze (#629).

### 13.2 Climate emulator

The emulator and damages ship in 1.1; 1.0 computes emissions only (ADR 0207).

1. **Emissions**: CO2, methane and nitrous oxide from fossil energy use, industry, agriculture and land-use change, computed from simulated activity (Section 7.7). As built, `ceteris run --history` writes them by country, source and month; nothing in the model reads them until the emulator does (RFC 0680, ADR 1225).
2. **Global response**: a reduced-form carbon cycle and temperature model in the style of FaIR (open source), initialized to observed 2000 concentrations; it runs annually and costs microseconds.
3. **Regional climate**: province temperature and precipitation anomalies by pattern scaling of global mean temperature, using patterns from climate-model ensembles, plus interannual variability from the weather generator.
4. **Damages**: non-linear temperature effects on crop yields (Schlenker and Roberts style), on labour productivity and output (Burke, Hsiang and Miguel 2015), on mortality (Carleton et al. 2022), sea-level rise removing coastal land and raising flood risk, and more frequent extremes. Whether temperature lowers output levels or growth rates is switch S10, not a fixed prior: growth effects (Burke, Hsiang and Miguel 2015) dominate every run past 2050, and the evidence is divided (Newell, Prest and Sexton 2021; Bilal and Kanzig 2024). The reference model for P8 is the spatial integrated assessment model of Cruz and Rossi-Hansberg (2024), which resolves warming, migration and trade at a comparable spatial scale; P8 compares damage incidence by province with it, as P2 compares trade with the GE reference.
5. **Policy levers**: carbon prices, fuel taxes and subsidies, efficiency standards and clean-energy subsidies act through prices and sector productivity; adaptation spending reduces damage functions.

Validation: 2000-2024 emissions by country and global temperature; beyond 2024, emission and temperature paths are compared to IPCC scenario ranges as a plausibility check, not a target.

### 13.3 Disease

Pandemics start from a per-province zoonotic spillover hazard on livestock, forest edge, density and wildlife trade, with traits drawn from a prior over past pathogens; non-pharmaceutical interventions and vaccine arrival follow fitted rules (ADR 0242). Each pathogen class runs as a metapopulation SEIR model on the transport and air-travel network, so pandemics travel along trade, travel and migration routes. Health spending, vaccination and non-pharmaceutical interventions (lockdowns, border closures) are policy levers whose economic effects run through labour supply, sector demand and trade, as in the COVID application of Poledna et al. (2023).

As built, with `section.epidemics` on, a new disease breaks out at P305 a year in a province drawn by its people, its toll is drawn from the record since 1600 (P306 to P309), and its speed and ages of death are those of one of the five pandemics from 1918 on. Every country is one SEIR population, joined to the others by the days that people spend abroad (P314). People keep apart while many die, at home and abroad (P310 to P312, P315), and tire of it. They lose hours of work with the square of how far they keep apart (P313, ADR 1264), and the ill miss work for days or weeks, by how deadly the disease is (P336 to P338, ADR 1266). A vaccine comes after a year. Each month's dead go to the event log, per thousand people of the world (ADR 1285). The pathogen's traits by family, governments' own rules and spread by province wait for their tables in the pack (RFC 0669).

**Canals and straits.** As built, with `section.chokepoints` on, each of the ten passages of the transport graph closes at P320 a year and opens again at 1 / P321 a month, the same for all, as often and as long as those that closed since 1900 for more than a month (ADRs 1219 and 1220). A canal shuts and goods go round; a strait costs P322 a tonne more to pass, so that goods with a shorter way round take it and the others pay (ADR 1221). The trade network is built again from the month after (ADR 1222). What war does to them is 2.0 (ADR 0242), and piracy waits for its table (RFC 0679).

### 13.4 Disasters and resources

Earthquakes, tropical cyclones and floods are drawn from hazard maps (with climate-scaled frequencies for weather extremes) and destroy capital and housing in affected provinces. Resource discoveries and extraction-technology gains (for example the shale boom) come from exploration on simulated prices (ADR 0178) and appear as productivity and reserve shocks in the energy-mining sectors.

### 13.5 Political hazards

Leader death uses age-specific mortality; assassinations and terror attacks have low base hazards scaled by radicalization and conflict. These are the only personal events in the model.

### 13.6 Endogenous vs exogenous

Financial crises, recessions, protest waves, wars and famines are endogenous outcomes and never sit in replay. Users can still force them as interventions (Section 14), which is recorded as such.

