# Workbench SPEC

Status: draft
Phase: P3
Design sections: 14.1 to 14.5, 14.7, 14.8, 19.2, 19.4, 21.1 (P3), 21.2
ADRs: 0002, 0024, 0027, 0049, 0087, 0113, 0116, 0128, 0188, 0207, 0211, 0212, 0234, 0235, 0236, 0241, 0322, 0323
Plan: `specs/p3/PLAN.md`

## Purpose

The workbench owns everything that makes a run an experiment: scenarios, branches, the edit log,
forks and replay, the content-addressed run store and its retention, ensembles and common random
numbers, paired effects, attribution, the replay loader and the calendar-blind rule, the
`ceteris` verbs and their exports. It owns no economics: edits name targets that `ceteris-econ`
and `ceteris-trade` expose, and ensembles run the same tick. Event injection and decision
override are in the vocabulary with no targets until P5 and P6 (a run refuses one by name at its tick,
`EditError::NoTarget`). The app's P3 views are in `specs/app/SPEC.md`. Crates: `ceteris-run`, with `hazard.rs` and
the snapshot encoding in `ceteris-core`; edit application, the member runner and channel shutdown in
`ceteris-econ` (`edit`, `ensemble`, `channels`); the reference comparison in `ceteris-compare`; the verbs in
`ceteris-cli`.

## State components

| Component | Entity | Type | Units | Initialized from |
|---|---|---|---|---|
| Scenario | file | format, pack hash, engine id, parameter vector, replay selector, seeds, branches | n/a | scenario file (TOML) |
| Branch | scenario | id (user-chosen name, unique per file), parent, fork tick, edit list | n/a | scenario file |
| Edit | branch | tick, source, god flag, kind, target, value, op, query, sequence | tick, per target | scenario file, CLI, replay loader, commitment |
| Commitment | scenario | scheduled edit, offset, completion hazard (zero by default) | ticks, rate | nothing yet: a tested table (`ceteris_run::commitments`) with no scenario field and no run path; its content is P9 pack work |
| Run | branch x seed | run hash | n/a | derived |
| Ensemble member | branch x k | seed k, tick-0 parameter draws as logged edits | n/a | register priors (0322) |
| Chunk | store | zstd piece of the canonical bytes, 64 KiB cuts, keyed by BLAKE3 of the raw bytes | n/a | snapshots |
| Manifest | snapshot | state hash, length, chunk hashes list; the workbench keys it by tick | n/a | snapshots |
| History tier | branch | monthly or annual series, declared outcomes | per series | run |

Files (ADR 0211): pack (immutable), scenario file (the save, plain text, the stable public
format), run hash = hash of (scenario file, pack hash, engine version), snapshots and run store
(caches keyed by run hash, deletable, recomputable). Engine version is the crate version plus the
build's git commit; a dirty tree appends `+dirty` and its runs are not shareable. Within a major
the scenario format and edit vocabulary change only additively.

Format and builds (RFC 0383): the file starts with `format = N` (`FORMAT`, now 1), raised by every
change to the format; a build reads formats 1 to its own and refuses a later one, a missing one
and any unknown field, each by name (ADRs 0437, 0438). The format is not in the run hash. The pack
hash is SHA-256 of `ceteris-pack-hash 1`, the pack format and each written file's path and SHA-256
from `manifest.json`, in path order (`ceteris_pack::manifest::pack_hash`, ADR 0439). Opening pins
an `UNPINNED` engine or pack to the running build; a different one is a `BuildMismatch` naming
both, and the scenario does not run; `ceteris resimulate FILE --fixture|--pack DIR --out NEW` writes
a copy pinned to this build and leaves the original untouched (ADR 0440). The app and every CLI verb
that runs a scenario (`run`, `fetch`, `ensemble`, `effects`, `explain`, `blame`, `bisect`) pin it to the
engine and to the pack they run on; on `--fixture` the pack hash is `fixture` (`FIXTURE_PACK`), since
the engine id fixes the built-in fixture (#818). `serve` only reads stored tables, so it serves a
scenario from another build, read-only as ADR 0211 allows. One golden file per released
format, with its run hashes, is kept in `tests/fixtures/scenario-format/`
(`tests/scenario_formats.rs`).

## Edit vocabulary and ordering

`Edit { tick, source, god, kind, target, value, op, query }`, `source` in `user | cli | api | replay |
commitment | draw`, in that order (ADR 0322), `op` `set` (the default) or `mul` (parameters, NTBs and energy
taxes; ADRs 0381, 0382), `kind` in `Param | State | Policy | Event | Override | Replay | Switch`. The targets
are those of `ceteris_econ::edit`, listed in DESIGN 14.2: scalar, border-friction, household-weight and
consumption-rule parameters; tariffs, NTBs, export taxes, rate shocks, union entries and the fiscal, energy
and bank levers; wages, merchant stocks and a currency's money stock; tick-0 switches. Network edges,
enterprise productivity and pop counts have none yet.
`Switch` edits are ex ante only. Edits apply at the tick boundary, before any system runs, in
(tick, source, sequence) order; sequence is the order of insertion into the branch. A structural
parameter edit rebuilds the kernel (ADR 0293). An edit by query (0155, 0188) stores its predicate
and re-evaluates it at the edit's tick on replay, so the edit list stays the only causal record.
Nothing else writes state between ticks. In-world (`Policy`) edits are distinguished from god-mode
edits in the log (14.2).

## Store and retention

A snapshot is a manifest of chunk hashes. Chunks are shared across branches and lanes;
an edit rewrites only the chunks its changed bytes fall in (ADR 0326). State hashes stay over
the canonical bytes of ADR 0002: chunks are a storage format only, so no golden re-blesses when
snapshots move to chunks. `ChunkStore::get` decodes chunks to the canonical state and
checks the state hash. A store written by another engine is refused when opened (`StoreError::OtherEngine`,
"cache from another version"). A scenario from another build opens read-only, its tree and log, and
`resimulate` writes a copy pinned to this build as a new file (ADR 0440).

Retention (ADR 0212, confirmed by the A3 benchmark):

| Tier | Holds | Series beyond it |
|---|---|---|
| Live branch | monthly history for the latest 25 simulated years, annual before | n/a |
| Other branches and members | declared outcomes monthly, snapshots every 12 ticks for 25 years, then every 60 | recomputed from the nearest snapshot, bit for bit |

Only the snapshot grid is applied today (`Workbench`). The history tiers are in `retention::Recorder`, which
`disk_bench` runs; the CLI verbs write outcomes at their last tick.

Budgets: one run to 2150 within 20 GB on disk, an ensemble of 32 to 2050 within 50 GB. If the
measurement misses, snapshot intervals widen before the tiers change.

Caches on disk (ADRs 0211, 0212; #796; `ceteris_run::cache`): one store per engine build under
the platform cache folder (`branches/<engine>`). At start the app lists the stores of other
engines with their size and offers to delete them; nothing is deleted without the user's press,
and engines the user keeps (`kept_caches` in the settings file) are not offered again. A store is
deleted only if its `ENGINE` stamp still names the engine it was listed with, and never the
running build's own. The running build's store over the run budget is named at start.
After each branch command but a switch, the app checks the running build's store against the run
budget; over it, it shows the thinning below (the bytes of unused snapshots, the branches, their
widened intervals, the bytes freed, and whether the store would still be over) and applies it on
the user's Thin. Not now puts it
off until the app restarts. A plan that frees nothing, because only the branch on show has
snapshots, is named once instead (#838).

The workbench's branches take their snapshots on the tier grid (`Retention::keeps_snapshot`).
Manifests live in the workbench only, so chunks of an earlier app run, or of the workbench an edit
or fork replaced, are unused: no snapshot reaches them (#1280). Over a budget, `Workbench::thinning`
first counts the unused chunks; when deleting them is not enough, it proposes the smallest
power-of-two widening (2 to 16 times, `WIDEST`) of both snapshot intervals of every branch but the
live one that brings the store within it, and the bytes it frees; a fork snapshot stays. It names
the branches, and says when even 16 times does not fit, in which case the tiers themselves would
change (an RFC). `Workbench::thin` applies it on the user's yes (ADR 0212), deleting the unused
chunks and those only the dropped snapshots referenced. The widening and the branch on show carry
over when an edit or fork rebuilds the workbench (`Workbench::hand_over`). A chunk gone from the
store (another session's thinning, a cache cleanup) is a cache miss: the branch replays from its
next earlier snapshot.

## Ensembles and common random numbers

Ensemble member k draws the uncertain dynamic parameters from their register priors with streams
keyed by (seed k, `SystemId::PARAM_DRAW`, parameter id), applied as tick-0
parameter edits from the calibrated steady state and returned with the member (`Member::edits`, ADR 0322). A branch and its baseline with the
same k share the draw (CRN, 14.4). A member's systems draw from its own seed k, keyed apart from
the draws by system id; a run that names no seed steps on `systems::SEED` (ADR 0807). Without
draws, K seeds give K identical members because a default run draws none: regime hazards (230), bank
runs (234), risk appetite (238) and migration (227) draw once their sections are on. A workbench branch of seed k is the CLI's member k: built by
`ensemble::member_sim`, with the scenario's replay events on every branch and each tick's edits
through `edit::apply_due`; `EconInputs::scenario_log` is the one builder of a branch's log
(ADR 0810). A child forks from its parent's state at its fork tick, so a branch inherits each
ancestor's edits before the earliest fork tick between them (`Scenario::edits_of`, #1518). The scenario's `params` (parameter id to value) are the root's first edits: a tick-0 user `param` edit each, in id order, so a branch's own later edit of the same target overrides it. Draws are applied when a member's world is built, before any tick-0 edit, so `params` and tick-0 edits override the draw of the same target, and a `mul` edit multiplies it. An id is one with a scalar edit target (`PARAM_TARGETS`: P03a, P03b, P03d, P06, P08, P39, P40, P41, P148, P150, P153), and any other is refused by name when the file opens (`ScenarioError::UnknownParam`, #1516). A branch's own edit before its fork tick would never act, so a file with one is refused (`ScenarioError::EditBeforeFork`, #1521). The run hash has no domain line at format 1, whose hashes every build reproduces
(ADR 0437); the next format raise adds one with the format (ADR 0809). Structural parameters (theta scale P150, border friction nu) are not
drawn at 1.0: they change the steady state (`structural_digest`), and a calibration run per member
is too slow today (owner, 2026-11-07); they join once calibration is fast.

Drawn at 1.0 (ids key the streams and are never reused):

| Stream id | Register | Edit target | Prior |
|---|---|---|---|
| 1 | P03a price adjustment speed | `trade.kappa1` | log-uniform 0.05 to 0.5 per month |
| 2 | P03d stability margin share | `trade.gain_share` | uniform 0 to 1 |
| 3 | P39 wage adjustment speed | `econ.kappa_w` | uniform 0.01 to 0.15 per month (ADR 0512) |
| 4 | P41 employment adjustment speed | `econ.eta` | uniform 0.1 to 1 per month |

P45 and P53 join when they have edit targets.

Members run as lone worlds, one after another, each with the full thread pool (owner, 2026-11-08).
Lane blocks (ADR 0024, `EconLanes`), with lane l of an `L = 8` run equal to the `L = 1` run
with lane l's parameters, were measured and then deleted (ADR 0776): on the Mac (idle, 40 ticks,
2000 pack) lanes ran at 0.6 to 0.7 of scalar throughput for L = 8, 16 and 32 and held about 350 MiB
per lane (11.8 GiB at L = 32 against a flat 1.4 GiB for scalar). Only the lane dispatch kernel
scales badly (7.4 ms per run-tick at L = 1, 29 to 34 ms at L = 8 and 16); the kernel is 7.4 of
36 ms, so a perfect lane kernel gains at most about 20%. No interleaved layout is proposed. The
100-year invariant run also uses the undrawn baseline.

Hazards (ADR 0241): `draw(seed, tick, hazard, cell)` returns one uniform per (hazard, cell, tick)
whether or not the rate is positive; an event fires when the uniform is below the rate, so
branches share the events of untouched hazards and a zero-rate hazard leaves hashes unchanged.
The commitments table (0241 D2) is its one user. Hazards inside a tick system (regime switches in 230, bank runs
in 234) draw one uniform per country from their own system's stream under their own `Kind`, by the same rule
(ADR 1062).

## Effects and attribution

Paired effect per seed on declared outcomes; mean with bootstrap intervals (resampling keyed by
the counter RNG, so intervals are deterministic) and quantiles; event probabilities
(`effects::probability`) are in the library only. Per-province
mean difference with a mask where the share of seeds agreeing with the mean's sign is below a
display threshold (a view setting, not a register parameter). Attribution (14.7): channel
shutdown for prices, trade shares and wages, split by Shapley values (`explain`); Shapley over
interventions, exact up to five and sampled beyond, is in the library with no verb yet; `blame` ranks a
branch's edits beyond its baseline by leave-one-out effect, with the baseline's edits and the replay
events in every run; for a tariff branch the
`ceteris-reference` counterfactual equilibrium is reported beside the simulated long-run effect.
Predictability horizons (14.6) and Sobol (14.7) on the real model are P9 (#2110); the emulator and
Sobol indices are in `ceteris-inference`, tested on toy worlds.

## Calendar-blind and replay

The start year is a label in the scenario and in output only, and a run refuses a scenario whose `start_year`
differs from its pack's year (`YearMismatch`, ADR 0813). No system reads a calendar date; month of year, ages
and durations are state. The run loop fails before a step that would read a table keyed by date
(`check_calendar_blind`; the only such table is S22's observed transfer path). The replay loader reads tape
tables and emits `Edit { source: replay }` by
family (`shocks`, `policy`) for switch S07 `off | shocks | policy | all`; at P3 only policy
(tariffs and wedges) has a target; the policy family also emits the currency-union entries of
`econ_currencies` (money SPEC, Exchange rates; ADR 0670), ticked from the currency map's date, so the start-year label changes none. The fixture tape is `date,family,target,value` lines (date `YYYY-MM`), turned into ticks against the scenario's `start_year` label at t0; rows before it are dropped, and the label is not in the run hash. No run reads a tape yet: `replay_edits` is tested on the fixture tape, and a run's replay emits only the currency-union entries until the P9 hindcast (ADR 0822, #225), so `shocks` adds nothing today.

## Outputs

Declared outcomes per (branch, member, tick), effects, quantiles, masks, channel shares and the
equilibrium comparison per (outcome, horizon, month) (ADR 0609) as
Arrow IPC (no Parquet writer in 1.0; Polars and DuckDB read IPC; Parquet may follow 1.0), schema `workbench/v1` listed in the repository next to the writer and
checked by a schema test. 0087's observable tables (night lights, NO2, built-up, shipping
density, flaring, greenness) are in the schema; only shipping density from sea-lane flows has an
operator at P3. Its table is keyed by sea zone (the pack's H3 resolution-1 zones) instead of
province: tonne-km over the 12 months ending at the tick on the sea and canal edges of the
international crossings' and the domestic legs' least-cost paths, an edge across two zones split
equally and a port's connector given wholly to its sea end's zone (ADR 0654); a domestic leg's
tonnes are its value at the origin's price times the good's tonnes per unit (ADR 0823), and access
legs are left out as a marked shortcut (ADR 0825, #1546). A leg's edges are the predecessor edges of
the least-cost tree, base or bulk by the good's class, kept per leg as (zone, km) and rebuilt with
the network, each zone summing the base class's crossings and then its domestic legs, then the
bulk class's, each in leg order (ADR 0655, ADR 0824); a good on its own iceberg legs is attributed on that path, a marked shortcut (ADR 0655,
#1273). Verbs: `ceteris new | fork | edit | diff | run | ensemble | effects | explain |
blame | bisect | rebase | cherry-pick | share | fetch | resimulate | serve | api`, listed once in
`ceteris_run::commands::REGISTRY` (0188) for the CLI's usage and `serve`; the app's registry is
`app/src/commands.rs`. `serve` (0197) is built and read-only; the rest of the lab UI follows the gate (0323).

## Invariants

| Invariant | Statement | Tolerance | Checked where |
|---|---|---|---|
| Null intervention | A branch with no edits reproduces its parent's state hashes at every tick, at 1, 3 and all threads | bit for bit | `null_intervention_reproduces_parent` (toy), `null_intervention_reproduces_parent_on_the_p2_fixture`; at the horizon, at 1, 3 and all threads, `null_intervention_reproduces_parent_on_the_ci_pack` (pack CI and nightly); full pack by hand |
| Fork equality | Forking at any tick equals the continuous run | bit for bit | `fork_at_any_tick_equals_continuous_run` |
| Replay equality | Replaying the scenario from an empty cache reproduces every stored state hash | bit for bit | `deleting_the_cache_and_replaying_reproduces_hashes` |
| Edit ordering | Edits at one tick apply in (source, sequence) order | exact | `edits_at_one_tick_apply_in_source_then_sequence_order` |
| Store round trip | `ChunkStore::get` of a manifest equals the canonical state | bit for bit | `chunk_store_restore_equals_canonical` |
| Recompute equality | A series recomputed from a snapshot equals the dense series | bit for bit | `recomputed_series_equals_dense_series` |
| Thinning | Deleting the chunks no snapshot uses, then widening the other branches' snapshot intervals, frees exactly the bytes proposed, leaves the live branch's snapshots, and changes no state hash; a deleted chunk replays from an earlier snapshot | bit for bit | `thinning_widens_the_other_branches_and_keeps_their_hashes`, `a_deleted_chunk_replays_from_an_earlier_snapshot`, `snapshots_follow_the_retention_tiers`, `a_rebuilt_workbench_keeps_the_live_branch_and_the_widening`, `chunks_no_snapshot_uses_go_first_and_alone_when_that_is_enough`, app `thinning_spares_the_branch_on_show` |
| Calendar blindness | Relabelling the start year (2000 to 2100), the pack's with the scenario's, changes labels only | hash unchanged | `year_relabel_2000_to_2100_keeps_golden_hash` |
| Null paired effect | The paired effect of a null edit is exactly zero | 0 | `paired_effect_of_null_edit_is_exactly_zero` |
| Channel shares | Shapley channel shares and the direct part sum to the total effect | Shapley tolerance (0049) | `channel_shares_sum_to_total_within_shapley_tolerance` |
| Flatness | One-thread CPU time per year over years 96 to 100 within 25% of years 1 to 5; the ledger's accounts constant and the snapshots within their count | 25% | `cargo bench -p ceteris-econ --bench flatness` (G1), by hand (`pack-gate.yml`, #597, #202) |

## Bounds at 2150 (ADR 0236)

First estimates at 1,800 ticks; Branch G replaces them with measurements. A bound is a cap that errors, never silent truncation. The edit log and branch
tree caps are `MAX_EDITS_PER_BRANCH` and `MAX_BRANCHES` in `ceteris-run::scenario`, checked by
`validate`, `add_edit` and `fork` (G3). The branch tree also has a floor: `validate` refuses a
scenario with no branch (`NoBranch`), since every run, view and fork starts from one. One
request steps at most `MAX_REPLAY_TICKS` (`ceteris-run::branch`), counted across the branch and
the ancestors it replays through; past it `Workbench::at` stops with `RunError::ReplayBudget`,
naming the branch, the tick reached and the tick asked for. The snapshots taken on the way stay,
so asking again goes on from the last; the budget is above the widest snapshot interval (960
ticks), so each request moves forward. No tick is capped by date: the run is open-ended (ADR
0632).

| Table | Bound | Rule | Size at 2150 |
|---|---|---|---|
| Edit log | 100,000 edits per branch | `ceteris edit` refuses past the cap | at most 10 MB per branch (about 100 B per edit) |
| Branch tree | 1,024 branches per scenario | `ceteris fork` refuses past the cap | at most 1 MB |
| Replay and fork | 1,800 ticks stepped per request (a run from 2000 to 2150) | `Workbench::at` errors past it; asking again goes on from the last snapshot | none beyond the snapshots |
| Edit query | 1,024 tokens, 64 nested `not` or parentheses | `Query::parse` refuses past the cap | under 16 KB per query |
| Member draws | K x uncertain parameters, fixed per ensemble | tick-0 edits, none later | 32 x 4 = 128 edits |
| Commitments | 4,096 scheduled rows | rows leave the table when executed or cancelled | at most 1 MB; empty at P3 |
| History, live branch | 300 monthly + 125 annual rows per series | tier rule above | per series, constant after year 25 |
| Chunk store | 20 GB per run, 50 GB per ensemble of 32 | retention tiers; thin snapshots first | measured: 1.59 GB live run to 2150, 13.0 GB ensemble of 32 to 2050 (2026-11-07) |
| Bootstrap and effect tables | one row per (outcome, window), not per tick | recomputed on demand | negligible |

## Equilibrium nesting

n/a: the workbench computes no economics. Effects of tariff branches are compared with the
`ceteris-reference` counterfactual equilibrium (J2).

## Parameters

| ID | Name | Prior / value | Class |
|---|---|---|---|
| P53 | rho, short-run trade adjustment, one rate for every class (ADRs 0027, 0588) | rho = 1 while S12 is off (ADR 0639); prior half-life 12 to 48 months; fitted by indirect inference on BLP-N's projection (ADRs 0586 to 0589) | literature, then fitted |
| S12 | short-run trade adjustment switch: instant or partial | off (instant) by default; on in the lab at P53's rate (ADR 0638); the default changes only when ADR 0590's test and the nesting test of ADR 0668 pass | switch |
| S07 | replay: off, shocks, policy, all | all for hindcast | switch |

Member draws reuse the existing register priors; no new code is taken until the PR that writes it.
The display threshold for the sign mask is a view setting.

## Test plan

- Unit tests per invariant above, on the toy world and the P2 fixture; small-pack variants in
  `p3_gate_ci` (pack CI and nightly); full-pack runs by hand.
- Scenario: `scenario_roundtrip_is_byte_stable`, `run_hash_changes_with_any_field`,
  `run_hash_ignores_comments_key_order_and_other_branches`, `unknown_edit_kind_is_named_error`,
  `cache_from_another_engine_is_decode_error`.
- Edits: `edit_applies_at_its_tick`, `switch_edit_after_t0_is_rejected`,
  `event_and_override_have_no_targets_yet`, `edit_by_query_replays_to_same_cells_on_replay`,
  `query_names_unknown_column_error`, `bisect_finds_planted_edit_in_log2_probes`.
- Replay budget: `a_far_request_stops_at_the_budget_and_asking_again_goes_on`,
  `a_fork_past_the_budget_counts_its_parents_steps`.
- Ensembles and hazards: `member_draws_are_shared_by_branch_and_baseline`,
  `same_seed_gives_the_same_member_and_no_draws_give_identical_members`,
  `branches_share_events_of_untouched_hazards`, `zero_rate_hazards_leave_hashes_unchanged`,
  `crn_intervals_tighter_than_independent_on_fixture`, `blame_keeps_the_edits_of_the_baseline`, `a_member_seed_picks_the_regime_switches`
  (ADR 0807), `a_workbench_branch_is_the_cli_member_of_its_seed` (ADR 0810),
  `a_system_cannot_take_the_off_tick_stream_id` (ADR 0808).
- Golden: `tests/golden/p3-workbench.txt` (fork, tariff edit, edit by query, 4-member ensemble).
- Gate: tariff experiment at K = 32 under CRN and independent seeds (J2), report in
  `tests/perf/p3-gate.md`; flatness report under `tests/perf/` (G1).
- Benchmarks (19.2): bytes per tick per retention tier; 10, 20 and 45 synthetic goods.

## Open questions

- Lane width `L`: not needed; ensembles run scalar members (Branch L's benchmark).
- Hash over Arrow instead of canonical bytes, if the owner wants it (one re-bless).
