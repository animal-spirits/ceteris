# RFC 0507. Wire-or-park: route choice, core's fixture API and the scorer

Status: accepted
Date: 2026-12-17
Design sections: 4.1, 4.3, 5.4, 8.3, 15.4, 21.2; specs/core, geo, trade and score SPECs; ADRs
0017, 0279, 0353, 0354, 0419
Release: 1.0, P4 (#1468)
Research: none new; the evidence is the code at 1beaf0f, the issues cited and ADR 0017's
Deferral measurement

## Summary

The audit of main at ca82e95 (#1468) listed, beside the unwired sections, code with no path
from a run: trade's route choice, least-iceberg paths and `LegTaus`; core's `toy` and
`flatness` in the public API and the items only the toy uses (`EventLog`, `IdAlloc`,
`entity::compact`, `Cadence::Quarterly` and `Annual`); and `ceteris-score`, which nothing
depends on. RFC 0506 deleted the ensemble lanes. This RFC rules on the rest: it parks what the
spec keeps for a later phase, with a wiring issue each, takes out of the public API what only
tests use, keeps what a run already reaches, and records the ADR 0353 count that results. No
golden moves: the toy's snapshot bytes are unchanged and no run path changes.

## Decisions

### D1. What becomes of route choice?

`ceteris_geo::route_choice` (the `(I - A)^-1` solver), its `route_choice_radius` example and the
pack test `route_choice_radius_below_one_at_theta_r` have no caller from a run: the pack leaves
`Network.route_taus` `None` (ADR 0017, Deferral) and nothing else computes route-choice factors.

Options:

- A. Delete the module, the example and the test; ADR 0017's Deferral and spec 5.4 keep the
  design and the measurement.
- B. Park: keep them, tested and measured, counted as unwired, with a wiring issue.
- C. Wire now through a section switch.

Recommendation: B. Spec 5.4, ADR 0017 and the register (P44, a 1.x row) keep route choice for
a later phase, and the owner's issue #235 (Post-1.0) is its wiring issue. C is not possible: on
the P1 graph no dispersion in P44's prior brings the spectral radius below 1 (2.96 to 6.04 at
theta_r = 182; 0.99 needs 4,700 to 880,000), so the solve refuses the real graph. A would discard
a tested solver and the example that measures the radius, which a revisit needs first, to save
577 lines that have no scalar twin to keep in step (unlike the lanes of RFC 0506). Spec 5.4's
"revisited with the P8 corridor network" did not match the P8 plan, which has no corridor
network, or the register's 1.x: it now says after 1.0 (#235).

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-17 (#1468).
Row: ADR 0777

### D2. Is `LegTaus` (`Network.route_taus`) route choice's, to park with it?

Evidence: `route_taus` is the trade kernel's per-leg factor table, read by `Kernel::build` in
place of the least-cost factors. `EconInputs::fold_bulk_into_route_taus` fills it with the
kernel's own least-cost factors, and the comparative-statics benchmark's `ntb` and `border`
shocks (`ceteris_calibrate::shock`, ADRs 0200, 0207, RFC 0370) scale the shocked crossings in
it. That path runs in CI: `benchmark::world` in the pack-ci benchmark and the Mac workflow's
`japan_loses_from_costlier_borders` and `eu_loses_from_soft_brexit`. The fixture's
`unreachable_island` uses it too.

Options:

- A. Park or delete it with route choice.
- B. Keep it as the kernel's per-leg factor input, which a run reaches through the benchmark's
  iceberg shocks; it is not a kernel and leaves the unwired list. Its docs stop calling it
  route choice's.

Recommendation: B. A would break the border and Brexit benchmarks, whose shocks have no other
path into the kernel's leg factors; `Wedges.ntb` (ADR 0337) destroys goods at the crossing with
the border loss and is not the same shock. The audit read the type's doc comment, which named
only route choice.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-17 (#1468).
Row: ADR 0778

### D3. What becomes of least-iceberg paths (ADR 0279)?

Evidence: `PathChoice::Iceberg` makes `network_from_graph` give each traded good its own legs
(`Network::good_legs`). The per-good path solver is reached from runs of `ceteris air-share` and
`ceteris gravity`; the kernel mode is not: `TransportParams::default()` is `Freight` and no pack
configuration, flag or edit chooses `Iceberg`. ADR 0279 keeps it off until its ablation passes,
then makes it the default with P04d (ADR 0277). The P3 gate's switch review (#1095) missed it.

Options:

- A. Delete the mode.
- B. Count it as an unwired kernel.
- C. Treat it as what it is, an off-by-default mode of the wired network builder under ADR 0354
  (law 9b), outside ADR 0353's count, with a dated issue: a run-level setting, the ablation,
  then the default with P04d or deletion (#1483, P9).

Recommendation: C. The kernel that prices legs runs every tick; `Iceberg` changes which paths
it prices, as S09 and S11 modes change rules the P3 review ruled on under law 9b (#1139). A
contradicts an accepted ADR whose ablation has not run. #1483 carries law 9b's outcome.

Decision: C, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-17 (#1468).
Row: ADR 0779

### D4. Where do `toy` and `flatness` live?

Evidence: no run reaches them. `toy` is used by core's goldens, acceptance and property tests,
its benchmark and example, and the unit tests of `ceteris-run` (`vcs`, `retention`, `store`,
`branch`); `flatness` by `ceteris-econ`'s `flatness` benchmark (G1). `app/` uses neither.

Options:

- A. Keep both in the public API.
- B. A cargo feature `test-support` on `ceteris-core` gates both modules; core turns it on for
  its own tests through a dev-dependency on itself, `ceteris-run` and `ceteris-econ` through
  theirs.
- C. A separate fixture crate.

Recommendation: B. It removes both from every build a run links, keeps the goldens and the toy
bit for bit, and touches three manifests. C moves the P0 golden's code and its snapshot impls
out of the crate whose machinery they test, for no gain over B.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-17 (#1468).
Row: ADR 0780

### D5. What becomes of the items only the toy uses?

Evidence: `EventLog` is in spec 1, 4.1, 4.4, 12 and 23 and the money SPEC, whose regime hazards
(already drawn by system 230 under the monetary section) log to it; no econ world holds one.
`Cadence::Quarterly` and `Annual` are spec 4.3's quarterly and annual processes; every econ
system is monthly, and the quarterly investment step (#214) and annual steps (population
ageing, migration's yearly step) are planned. `IdAlloc` and `entity::compact` serve tables that
add or remove rows at run time; no 1.0 table does (pack-shaped tables, retired currencies keep
their index, ADR 0674, and the flatness gate requires unbounded tables not to grow, ADR 0236).

Options:

- A. Delete all of them.
- B. Park `EventLog` (#1484, P5a) and the two cadences (#1485, P5a) in core's public API, and
  move `IdAlloc` and `compact` into the toy as its private helpers, out of the public API.
- C. Park all of them in the public API.

Recommendation: B. The spec and the P4/P5 plans give the event log and the cadences a run, so
deleting them (A) would only rebuild them; each gets a wiring issue. Nothing in 1.0 gives an
allocator or row compaction a run, and a run-time entity table (2.0) will design its own with
its snapshot domain; kept public (C) they invite a second representation of entity identity.
Moved into the toy, its snapshot bytes are unchanged (the allocator still encodes one `u32`), so
the P0 golden does not move. Core services are not kernels, so these stay outside ADR 0353's
count; the status lists them with their issues.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-17 (#1468).
Row: ADR 0781

### D6. Wire or park `ceteris-score`?

Evidence: no crate depends on it. The score SPEC says it owns no state, is never called by a run
and adds no kernel (ADR 0353 does not apply), and that only `ceteris-cli` may depend on it
(RFC 0314 D2). Its first dependent is the P9 scorecard (plan Branch C, G4). No spec gives the
command's interface.

Options:

- A. Wire now: invent a `ceteris score` command.
- B. Park: leave the crate, outside the count, with an issue that specifies the scorecard command
  in the score SPEC and then builds it (#1486, P9).
- C. Delete it until P9.

Recommendation: B. A is code before spec. C discards the held-out register reader that the
check-sources guard and RFC 0314 rely on and the metrics ADR 0648 names.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-17 (#1468).
Row: ADR 0782

### D7. The ADR 0353 count after this work

Count at 1beaf0f plus this RFC, by ADR 0419's definition (a kernel is wired only when a section
switch reaches it from a run on the CI pack and a switch-on test fails with it off), with parked
kernels counted as unwired (#1094 D3):

1. Sections with no switch (ignored tests in `crates/ceteris-calibrate/tests/section_switches.rs`):
   wage grid (#733), population (#729), migration (#730), disease (#731), settlement (#732),
   fiscal, energy policy and state cells (#629).
2. Parked kernels: firm entry and exit (`entry_exit.rs`, #535), structural change
   (`structural.rs`, #536), route choice (D1, #235).

Total 11 against the cap of three; #1468's acceptance allows three plus #629's three sections,
so six. Outside the count and listed for the record: `LegTaus` (wired, D2), least-iceberg paths
(law 9b, #1483), `EventLog` and the two cadences (core services, #1484, #1485), `ceteris-score`
(not a kernel, #1486). The ensemble lanes are deleted (ADR 0776).
Later: the two cadences are wired by RFC 0510 (ADRs 0790, 0791; 2026-12-17, #1485).

Options:

- A. Record 11, a breach of the cap, with what closes the gap.
- B. Delete parked designed work until the count is six.

Recommendation: A. Every item left has an accepted design and a wiring issue, and B would
delete designed work to pass a count, which honest records (law 14) and #1094 D3 rule out. The
gap of five closes by #1094 D2's order: the owner-side tables of #949 unblock population, then
migration, disease and settlement, and the wage grid (tables 15 and 16); wiring those five brings
the count to six. Entry and exit wait on capital (wired) and Branch F's bank capital gap;
structural change on the catch-up term (#220, P8); route choice on 1.0.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-17 (#1468).
Row: ADR 0783

## Spec changes

- 5.4: route choice is parked and revisited after 1.0 (#235), not with a P8 corridor network;
  its factors would enter through the per-leg factor table the benchmark's shocks use (D1, D2).
- specs/geo/SPEC.md Route choice: parked, wiring issue #235 (D1).
- specs/trade/SPEC.md: the data-layout row, Leg factors, least-iceberg and route-choice items
  say what `route_taus` carries today and where each mode stands (D1 to D3).
- specs/core/SPEC.md: the `test-support` feature (D4); entity IDs are table rows, the toy keeps
  its own allocator and compaction; the event log and the two cadences are parked (D5).
- specs/score/SPEC.md: no dependent yet; the scorecard command is #1486 (D6).
- RFC 0345 D1 and RFC 0373 D3 point to ADR 0783 for the count (D7).

## Tests

- The goldens, the P0 acceptance and the toy property test are unchanged and run with the
  feature on through core's dev-dependency on itself; the allocator and compaction tests move
  with the code into `toy.rs`.
- No test of a run path changes; the benchmark's border and NTB tests keep `LegTaus` covered.
