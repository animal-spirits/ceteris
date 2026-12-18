# RFC RFCNUM. A member's seed drives its run, and a workbench branch is the CLI's member

Status: accepted
Date: 2026-12-18
Design sections: 4.5, 14.1, 14.4; specs/core/SPEC.md; specs/workbench/SPEC.md
Release: 1.0, P9 (#1453)
Research: none new; the evidence is the code at 0649415c, cited under each item, and the tests
this RFC adds

## Summary

Every econ run stepped on `systems::SEED` (42), whatever its seed. An ensemble member took its
parameter draws from its seed (ADR 0322), but its systems drew from seed 42, so with the regime
hazards on (RFC 0509) every member would draw the same regime switches, against 4.5's rule that a
draw is a pure function of the master seed. The app's workbench went further from the CLI: its
build ignored the seed, drew no parameters, applied no replay events and applied each edit alone
where the CLI batches a tick's tariffs, so one run hash could name two states. Two off-tick draws
(`perturb`, the export check) used stream id 0, which the schedule did not reserve. The run hash
has no domain line or version. This RFC threads the member's seed into its run, reserves id 0,
makes a workbench branch the CLI's member of its seed, and leaves the run hash as it is at format
1.

## Decisions

### D1. Which seed does a run's systems draw from?

Options:

- A. The member's own seed: an ensemble member k and a workbench branch of seed k step on
  `Seed(k)`, the seed of its parameter draws, whose draws are keyed apart by `SystemId`
  (`PARAM_DRAW` for the draws, the system's id in a tick). A run that names no seed (a lone CLI
  `run`, a test) keeps `SEED`. With the hazards off no tick draws, so every state hash and golden
  is unchanged.
- B. A seed derived from k, such as a hash of k and a domain: also distinct per member, but a
  second function of the seed to document and keep, for no gain, since the streams are already
  keyed apart by system id.
- C. Keep `SEED` for every run: members differ only in their parameters, and the hazards draw one
  path for the whole ensemble, so its spread misses the regime risk (#779).

Recommendation: A, because 4.5 makes every draw a pure function of the master seed and the
counter-based streams (Salmon et al. 2011) keep draws of different systems independent under one
seed; it moves no hash today; and it is the seed the run hash already names.

Decision: A, recorded under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR ADRA

### D2. Which stream id do the off-tick draws use?

Options:

- A. Name id 0 `SystemId::OFF_TICK`, for fixed-seed draws made before or beside a run (the start
  perturbation of `perturb`, the export check's data, calibration draws in `short_run` and
  `air_share`), and have `Schedule::new` refuse it as it refuses the reserved range. No system
  used id 0, so every draw, sweep record and golden (the export check's is in
  `tests/golden/p2-fixture`) is unchanged.
- B. Move `perturb` and the export check to new ids from `RESERVED` up: the same guarantee against
  a system, but every perturbation sweep's record and the P2 fixture golden move.

Recommendation: A, because the hazard is a system sharing a stream with an off-tick draw, which
both options remove; A removes it without moving a recorded result. The two uses of id 0 can only
meet at an equal seed, and the export check's draws are test data, not a model input.

Decision: A, recorded under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR ADRB

### D3. Does the run hash take a domain line and version now?

Options:

- A. Not at format 1: ADR 0437 keeps one golden file per released format whose run hashes every
  later build reproduces (`tests/fixtures/scenario-format/`), and the format is not in the hash;
  a domain line now would break every format-1 hash. The next format raise hashes its files
  with a domain line and the format, and format 1 keeps its hash.
- B. Add the domain line now and re-bless the format-1 golden: breaks the promise that a shared
  format-1 hash names its run in every build.

Recommendation: A, because a domain line only separates the run hash from other BLAKE3 hashes of
other objects, while B breaks every shared format-1 run hash. The next format raise carries it
(#1515).

Decision: A, recorded under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR ADRC

### D4. How does the workbench run a branch?

Options:

- A. As the CLI's member of its seed: the build is `ensemble::member_sim` (the member's draws from
  the register priors over the defaults and the calibrated trade parameters, on its seed), the
  scenario's replay events run on every branch, and each tick's edits apply through
  `edit::apply_due`, as the CLI's. One log builder, `EconInputs::scenario_log` over
  `EconInputs::with_replay`, serves the CLI's verbs, and the app's effects, why and comparison
  jobs add replay's events the same way. A test runs a forked branch with replay and two tariffs
  in the workbench and in `run_member` at two seeds and finds one state hash each.
- B. Keep the workbench's world at the defaults and document that the app shows a different run:
  one run hash would still name two states.

Recommendation: A, because the run hash names a scenario, a branch and a seed (ADR 0211), so the
app and the CLI must reach one state from it, and one builder and one apply path leave nothing to
drift. The app's branch view becomes member `seeds[0]` with its draws, which is the run the hash
names.

Decision: A, recorded under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR ADRD

## Spec changes

- specs/core/SPEC.md, Hazard draws: `OFF_TICK`, refused as a system id (ADR ADRB).
- specs/workbench/SPEC.md, Ensembles and common random numbers: a member's systems draw from its
  seed; a workbench branch is the CLI's member of its seed (ADRs ADRA, ADRD); the run hash's
  domain line waits for the next format (ADR ADRC).

Scenario parameters (`Scenario::params`) enter the run hash but no run applies them, in the
workbench or the CLI; that is a separate gap (#1516).
