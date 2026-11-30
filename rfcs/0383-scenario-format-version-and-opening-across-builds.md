# RFC 0383. Scenario format version, the pack hash, and opening a scenario across builds

Status: accepted
Date: 2026-11-30
Design sections: 14.1, 23.3; ADRs 0128, 0211, 0214, 0318; workbench SPEC, app SPEC
Release: 1.0 (before the public format; #788)

## Summary

ADR 0211 makes the scenario file the save and the stable public format, and promises that within
a major a 1.x scenario opens in any later 1.x, with stored results from another engine opening
read-only. The completeness audit of 2026-11-30 (row G2, #788) found none of it enforceable:
`Scenario` has no format version and accepts unknown fields, so a later file is silently misread
and a typo silently dropped; nothing compares a scenario's engine or pack with the build that runs
it, so the app runs an old scenario on a new engine and files the results under a run hash that
names the old engine; the code has no pack hash at all (the app writes `unpinned`, the shipped
scenarios `UNPINNED`); ADR 0211's test that a file from build N opens in build N+1 does not exist;
and spec 23.3 still cites a versioning policy outside the repository. ADR 0318 accepted the file
family as built and left the banner, the re-simulate step and the compatibility tests proposed.
This RFC makes the promise checkable. #788 recorded the direction on 2026-11-30 under Antonio's
standing instruction; the decisions below fix the details.

## Decisions

### D1. How is the scenario format versioned?

Options:

- A. A required integer `format` as the first key, now 1. Every change to the format raises it,
  additive or not; a build reads every format from 1 to its own and refuses a later one by name
  ("written by a later Ceteris"), checked before the fields so a later file's new fields are
  reported as its format. A missing or non-integer `format` is a named error. The format is not
  in the run hash: the engine and the content determine a run, and a file rewritten in a later
  format keeps its hashes. A golden file of each released format, with the run hashes recorded at
  its release, stays under `tests/fixtures/scenario-format/`, and a test opens every one on each
  build (ADR 0211's N to N+1 test).
- B. As A, but a missing `format` means 1: a file without the key reads as the oldest format,
  so a later build cannot tell a damaged or foreign file from an old one.
- C. A semantic version string: two numbers to compare where only "can this build read it" is
  asked, since within a major every change is additive (ADR 0211).

Recommendation: A, because a version that is always written and always checked is the only way a
build can tell a file it cannot read from one it can, and no format has been released, so no
existing save lacks the key.

Decision: A, recommended, under Antonio's standing go-ahead of 2026-11-30 (accepts every
recommended option); Antonio may override.
Row: ADR 0437

### D2. What happens to a field the build does not know?

Options:

- A. Refused at every level (scenario, branch, edit) with the field named. Since every change
  raises the format (D1), an unknown field in a format the build reads is a typo or damage.
- B. Warned and dropped: the next save deletes the field silently.
- C. Kept and written back unread: two meanings for one file depending on the build.

Recommendation: A, because a silently ignored key changes what a run means without a trace, which
breaks the determinism promise the scenario file carries (ADR 0211).

Decision: A, recommended, under the same go-ahead, 2026-11-30.
Row: ADR 0438

### D3. What is the pack hash?

Options:

- A. SHA-256, in hex, of the domain line `ceteris-pack-hash 1`, the pack format and each written
  file's path and SHA-256 from `manifest.json`, in path order. Build stats, the source list and
  the machine do not enter it, so the same tables give the same hash wherever they were built;
  any table change moves it. `ceteris_pack::manifest::pack_hash`.
- B. SHA-256 of `manifest.json` as written: the build stats in it differ between two builds of
  the same tables.
- C. A hash of every table's bytes read at open: seconds of reading for what the manifest already
  records.

Recommendation: A, because it identifies exactly what a run reads, costs one small file read, and
gives the run hash (ADR 0128) a pack identity it never had.

Decision: A, recommended, under the same go-ahead, 2026-11-30.
Row: ADR 0439

### D4. What does opening a scenario from another build do?

Options:

- A. One build per scenario. Opening pins an `UNPINNED` engine or pack to the running build (a
  template names none). A pinned engine or pack that differs from the running one is a mismatch
  that names both: the scenario does not run on this build and the app shows the banner ADR 0211
  asks for. "Re-simulate" writes a copy pinned to this build as a new file beside the original,
  which stays untouched (`ceteris resimulate FILE --pack DIR --out NEW`); the branch manager
  compares the two as two scenarios. This refines ADR 0211's "sibling branch": snapshots never
  cross engine versions (ADR 0211, store keyed by engine), so the old branch could neither run
  nor show stored results inside the new build's session.
- B. A per-branch engine and pack: one file holding runs of two builds, a run hash that depends on
  which branch is asked, and an old branch that still cannot run.
- C. Run the old scenario on the new build and keep its engine string: a run hash that claims an
  engine that did not produce the run, which is the defect found.

Recommendation: A, because a result stays tied to the engine and pack that produced it, the old
file is never changed, and the check sits once at the point a scenario is opened.

Decision: A, recommended, under the same go-ahead, 2026-11-30.
Row: ADR 0440

## Spec changes

- Section 14.1: the scenario carries its format, engine and pack hash; opening across builds (D1,
  D4); ADRs 0437, 0440.
- Section 23.3, modding: the versioning policy, moved in from ADR 0211 and the out-of-repository
  roadmap page (D1, D2); ADRs 0211, 0437, 0438.
- workbench SPEC, state components and files: `format`, the pack hash, unknown fields, pinning
  and re-simulate (D1 to D4); ADRs 0437 to 0440.
- app SPEC, W1: the build check on open and its banner (D4); ADR 0440.

## Build

`ceteris-run::scenario`: `FORMAT`, `UNPINNED`, the `format` field, `deny_unknown_fields` on
scenario, branch and edit, the named errors `MissingFormat`, `BadFormat` and `NewerFormat`,
`Scenario::pin` and `BuildMismatch` (whose text is the banner), `Scenario::resimulated`.
`ceteris-pack::manifest::pack_hash`. The CLI verb `resimulate`. The app pins the scenario it opens
to its engine and pack hash and shows the mismatch in the branch panel's error banner; a new app
scenario carries the pack's hash instead of `unpinned`. The shipped scenarios gain `format = 1`.

Tests: four in `scenario.rs` (format required and a later one named, unknown fields named at every
level, pin, a re-simulated copy), `pack_hash` in `manifest.rs`, `tests/scenario_formats.rs` (every
released format has a fixture, opens and reproduces its recorded run hashes, and keeps them when
rewritten), and `resimulate` in `scenario_cli.rs`.

Not in this RFC: the app's Re-simulate button and read-only view of the old tree come with the
File menu of #787, which writes scenario files from the app. The CLI verbs that run a scenario
(`run`, `fetch`, `ensemble`, `effects`, `explain`, `bisect`) pin it to the engine and pack they run
on since #818, with `fixture` as the built-in fixture's pack hash.
