## 14. Counterfactual Engine: Ex Ante and Ex Post Interventions

Every experiment is a branch: a parent run plus an ordered list of timed edits, replayed under the same random streams across an ensemble of seeds (members differ by their draws of the uncertain parameters from the register priors, shared with the baseline; ADR 0322), so the reported effect of an intervention is a paired distribution rather than an anecdote.

### 14.1 Objects

| Object | Definition |
| --- | --- |
| Scenario | Data pack version + initial state + parameter vector + optional replay set (ADR 0241). Its file names its format, engine and pack hash; a build opens a scenario of another engine or pack read-only and re-simulates it as a new file (ADRs 0211, 0437, 0440) |
| Branch | Scenario + ordered interventions \[(tick, edit)\], with a parent branch and fork tick |
| Run | Branch x seed |
| Ensemble | Branch x K seeds (default K = 32) |
| Experiment | Set of branches compared against a baseline, with declared outcome metrics |

### 14.2 Edit types

| Type | Example | Timing |
| --- | --- | --- |
| Parameter | Trade elasticity 5 to 8; migration cost x 0.5; border iceberg of one good (`trade.border_nu.<good>`, ADR 0336); a household's within-category weight on one good (`econ.alpha.<country>.<good>`, the category's other goods rescaled to sum to 1, ADR 0422) | Ex ante or ex post |
| State (god mode) | Transfer a province; add 1M pops; destroy a fleet; set literacy; set a traded market's merchant stock (`inventory.<province>.<good>`, the units tallied as an edit term of the goods invariant, ADR 0423); scale a currency's money stock (`money_scale.<country>`, every balance of the country's currency, debts included, times the value, the mint taking the difference, prices and the anchor's base left as they are, ADR 0909) | Ex ante or ex post |
| Policy (in-world) | The United States does not impose the 2018 steel and aluminium tariffs; a pair's non-tariff barrier (`ntb.<importer>.<exporter>.<group>`, an iceberg factor, default 1, ADR 0337); a policy-rate shock on a central bank's rule (`rate_shock.<country>`, in decimal, decaying with half-life P210, ADR 0619); a one-off transfer to a country's pops (`one_off.<country>`, model money per person from the government account, ADR 0710); an export tax or, negative, subsidy (`export_tax.<exporter>.<importer>.<group>`, ad valorem on the origin price, above -1, revenue to the exporter, ADR 0908); a government purchase of one good (`final_demand.<country>.<good>`, model money per month from the government account, standing until set again, ADR 0910); a tax rate, a spending share or a monthly transfer per person (`tax_rate.<country>.<instrument>`, `spending.<country>.<category>`, `transfer.<country>`, standing until set again, ADR 0971; spending on health, education, defence, general services and infrastructure buys goods, the rest reaches pops, ADRs 1015 and 1017); a fuel tax or, negative, subsidy (`energy_tax.<country>.<energy good>`, a share of the good's base cost, or a multiple of the one in force, ADR 1013); a capital buffer (`capital_buffer.<country>`, points added to the capital ratio its banks aim for, standing until set again, ADR 1067); a limit on mortgages (`mortgage_limit.<country>`, points of a home's value taken off what its banks may lend on it, standing until set again, ADR 1077) | Ex post (as a forced decision) |
| Event injection | Declare war; assassinate a ruler; discover gold in a province | Ex post |
| Decision override | Force a state AI's choice at one decision point, or lock a law | Ex post |
| Event or replay | Remove the run's pandemic; add a multi-year US Midwest drought | Ex ante or ex post |
| Module switch | Walrasian vs inventory pricing; Tier 1a vs Tier 2 AI; a model section on (`section.<name>`, ADR 0417); a 17.2 alternative (`econ.technology`, `econ.rationing`, ADR 0821); fixed prices with demand-led output (`econ.fixed_prices`, ADR 0911) | Ex ante |

In-world edits are distinguished from god-mode edits in the log, because only in-world edits are things an agent could have done.

A section switch (`section.population`, `section.migration`, `section.disease`, `section.settlement`, `section.skills`, `section.sector_switching`, `section.monetary`, `section.energy_policy`, `section.state_cells`, `section.capital`, `section.investment_rule`, `section.fiscal`, `section.banks`, `section.entry_exit`, `section.markdowns`, `section.local_refill`, `section.currencies`, `section.fx`, `section.re_storage`, `section.iceberg_paths`) is a module-switch edit at tick 0; it is how a run turns an off-by-default section on (ADR 0417; skills and sector switching are two switches, ADR 0520, and the second excludes `frictionless`, ADR 1010). `section.re_storage`, the rational-expectations storage switch, is built with the world from inputs calibrated under it, so it pairs with that calibration both ways (ADR 0541). `section.iceberg_paths`, least-iceberg legs per good (ADR 0279), pairs the same way with a calibration solved on them (ADR 0839). `section.capital` builds the two asset classes of 7.4 and refuses a world with no Construction good or no investment demand (ADR 0617). `section.investment_rule` switches on the 7.4 order rule over capital and is refused unless `section.capital` is on (ADR 0694). `section.fiscal` goes on last: any section switched on after it is refused, since its tax rates are set on the bases of the sections already on (ADR 0976). The section is built from the pack and calibration tables and Section 17 defaults; `section.banks` opens the books of 9.11 without moving money (ADR 1019); a section whose pack table is absent is refused with an error naming the table, and no toy constructor is reachable from a run (ADR 0418). The 17.2 alternatives S09 and S11 are module-switch edits at tick 0 too: `econ.technology` (0 putty-clay, 1 fixed Leontief) and `econ.rationing` (0 priority, 1 proportional, 2 mixed), the value the variant's position in its 17.2 row; another value is refused (ADR 0821). `econ.fixed_prices` (0 or 1) is a tick-0 switch edit of the same form: it holds every price, wage and pi^e and makes output demand-led (8.2), and is refused with `trade.anchor`, `frictionless` or `section.re_storage` on (ADR 0911). S22's observed transfer path is reached through replay, not by an edit (ADR 0822).

An edit has an optional `op`, `set` (the default) or `mul`. With `mul` the edit's value is a factor on the target's value at the edit's tick, so a scenario can say "border iceberg x10" without naming a pack's fitted value (ADR 0381). `op` enters the run hash only when it is `mul`, so existing files and hashes do not move. `mul` is accepted for parameters and non-tariff barriers; tariff, state and switch edits reject it (ADR 0382), as do export-tax and final-demand edits (ADRs 0908, 0910).

### 14.3 Snapshots and replay

Full state snapshots are written every 12 ticks as compressed chunks of the canonical encoding, content-addressed so unchanged regions are shared across branches (ADR 0326). Reaching any tick means loading the nearest earlier snapshot and replaying deterministically; one request steps at most 1,800 ticks, and asking again goes on from the last snapshot it took, so the run stays open-ended (ADR 0632). Forking at tick t costs one snapshot load. A null intervention must reproduce the parent bit for bit (a CI test). A snapshot carries the run's parameters and names the network it was taken on by the network's content digest, so a restore returns to both; seek reapplies the branch's timed edits as it replays past their ticks, a snapshot at a tick holding the world before that tick's edits; an edit made after seeking back starts a new timeline and drops the later snapshots and edits (ADRs 0291 to 0293).

### 14.4 Common random numbers

Because each random draw is keyed by (seed, tick, system, entity, index), entities untouched by an intervention receive identical draws in parent and child runs, which sharply reduces the variance of estimated treatment effects. Entities created after the fork get IDs derived deterministically from (creator ID, tick, kind, ordinal) so equivalent entities in both branches stay aligned for as long as histories remain similar.

### 14.5 Effect estimation

For outcome Y and seed k, the paired effect is the difference between branch and baseline outcomes for that seed. Reported: mean effect with bootstrap intervals, quantiles, and event probabilities (for example, the probability that two states go to war before 2035 in each branch). Maps show the mean difference per province, masked where the sign is not robust across seeds.

### 14.6 Predictability horizons

For each variable the engine measures when across-seed dispersion of the baseline reaches its long-run spread, analogous to weather predictability. Interventions are only interpretable for outcomes within their horizon; beyond it the right summary is a shift in distributions, not a path. Expected pattern (to test): aggregate world output and trade predictable for decades, borders and war dates for only years.

### 14.7 Attribution and mechanisms

- **Multiple interventions**: Shapley decomposition over intervention subsets (exact up to five interventions, sampled beyond).
- **Channel shutdown**: rerun the branch with one mechanism frozen at baseline values (prices, migration, politics, finance) to measure how much of an effect flows through it, a simulation analogue of mediation analysis.
- **Parameter sensitivity**: Morris screening, then Sobol indices (Saltelli et al.) computed on an emulator of the model to keep the cost manageable.
- **Equilibrium comparison**: for trade, tariff and migration-cost interventions, the engine also runs the dynamic hat-algebra reference model (Caliendo-Dvorkin-Parro 2019; Kleinman-Liu-Redding 2023) from the same initial data. Where agent and equilibrium responses diverge, the UI flags the gap and the channel-shutdown tool identifies whether disequilibrium, finance or politics explains it.
  - Outcomes are compared over the world price index of the same state, the normalisation of V1 (ADR 0581). The effect ten years after the edit (P195; Boehm, Levchenko and Pandalai-Nayar 2023) and the effect two years after it, the short run, are reported with no criterion (ADR 0582).
  - The comparison is graded at the settled horizon: the first checkpoint, every P200 months from P195 months after the edit, at which every outcome has settled, capped at month P203 of the run or at the P195 checkpoint if that is later. Every horizon counts from the branch's last edit beyond its baseline, or from its fork tick if it has none (ADR 0606).
  - An outcome has settled at a checkpoint when the ratio of its ensemble mean paired effect to the reference effect moved by at most P201 since the previous checkpoint and lies at least P202 times that move from each band edge, 1 - P197 and 1 + P197; the P195 checkpoint's predecessor is P200 months before it, read for this test only. An outcome whose reference effect is zero at a checkpoint or its predecessor has no ratio: it reads the verdict of ADR 0584's test, and has settled when that verdict is the same at both (ADR 0607).
  - A nesting check runs first: the calibrated pack run frictionless from its steady state by the benchmark harness, each outcome's effect within P196 of the reference's (ADR 0583).
  - With frictions on, an outcome agrees when the reference effect lies in the 90% CRN interval of the simulated mean paired effect, or when the signs agree and the gap is at most P197 of the reference effect; the UI flags an outcome that does not agree at the graded horizon (ADR 0584).
  - The comparison reports the two-year and P195 ratios, the graded horizon, each outcome's ratio and verdict there, and whether the cap was reached unsettled; a comparison that reaches the cap unsettled is graded there and says so. An outcome that agrees at the graded horizon but not at the P195 checkpoint shows "still adjusting" at that mark (ADR 0608). `ceteris explain --reference` writes the comparison as the workbench table `reference_comparison`, one row per outcome, horizon and month with the simulated mean paired effect and its interval, the reference effect and the verdict (ADR 0609).
  - Provinces at the wage floor stay in, since both models close the labour market alike; the number at the floor in each reference equilibrium is reported, and a reference that does not solve fails the comparison (ADR 0585).
  - The reference, baseline and branch, is solved at the drifted fundamentals of the tick each effect is read at: each country's A and L0 at the initial drift's multipliers of that tick (ADR 0103) and its value of non-employment at the A multiplier, as the agent model grows its floor (ADRs 0594, 0595).

### 14.8 Scripting API

Everything in the UI is available from scripts through the `ceteris` CLI driven by a scenario file (ADR 0113) and, after the P3 gate, through the read-only `ceteris serve` local API (ADRs 0197, 0323), for example: create a branch from a baseline at a tick, apply edits, run an ensemble. Runs write their outcome tables as Arrow IPC, which Polars, DuckDB or any other language reads for analysis without glue code. A thin Python client that only drives runs and reads Arrow is added only if notebook-driven runs prove necessary, under its own ADR.

