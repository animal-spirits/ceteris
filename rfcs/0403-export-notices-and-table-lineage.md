# RFC 0403. Export notices and table lineage

Status: accepted
Date: 2026-11-30
Design sections: 16.1; amends ADR 0213; `crates/ceteris-pack/src/{manifest,notice,subset}.rs`
Release: 1.0, P3 migration of ADR 0213 (#828, split from #790)
Research: none (a reading of the build's reads, the export callers and ADRs 0213, 0374, 0379)

## Summary

ADR 0213 decided that each pack table records the sources it derives from, that exports of the
initial state and input tables are refused when a source in their lineage may not be
redistributed, and that exports of simulated results carry the attribution of their lineage in
file metadata and a `NOTICE.txt`. None of it was built (#828). Building it raised three
questions the ADR leaves open or that the code answers differently: how fine the lineage is,
whether a local tick-0 export is refused, and where the attribution goes. This RFC decides them
and builds the lineage and the notice.

## Decisions

### D1. How fine is a table's lineage?

Options:

- A. By build stage: every table and map file of the P1 world derives from the sources the
  world reads (Natural Earth, its admin-1 layer, ETOPO 2022, USGS MRDS, OurAirports,
  geoBoundaries); every econ table, built on the world's provinces and transport graph,
  derives from every source the pack fetched. An upper bound on each table's sources, never a
  lower one, so a notice never under-credits and a restriction is never missed.
- B. Per table, recorded at read time: every cache read in the build goes through a recorder
  that tags the tables written from it. Exact, but it touches every reader in the owner-side
  `geos` build, which CI cannot run, and the data flow (provinces feed every econ table) makes
  most econ tables derive from most sources anyway.
- C. Per table, declared by hand in a map beside the build: drifts from the code with no check
  that can catch it.

Recommendation: A, because it is exact at the stage level, checked in CI (the world's sources
must be pack sources, and the econ stage takes the manifest's own list), and the only cost of
the bound is a longer credit list on an econ export. B can replace it without a format change,
since the manifest's `lineage` field stays the same.

Decision: A, taken under Antonio's standing rule of 2026-11-30 (decide on evidence, accept the
recommended option, do not wait); Antonio may override.
Row: ADR 0497

### D2. Is an export of the initial state or the input tables refused when its lineage holds a
source that bars redistribution?

Options:

- A. Written, with `NOTICE.txt` naming those sources and asking that the initial state and
  input tables be kept for the user's own use; simulated results after tick 0 may be published
  with the credits. Nothing leaves the machine: `share` already sends only the scenario and its
  hashes (ADR 0213).
- B. Refused, naming the source, as ADR 0213 wrote.

Recommendation: A, because a refusal guards nothing: the pack's own tables sit as Arrow files
on the same disk, readable by any program. The licences restrict passing data on, not local use,
which is why spec 16 lets fetch-only sources be used when each user downloads them. The
default pack is redistributable (ADR 0379), so a restricted source appears only in a pack its
user fetched. And B stops `ceteris export --pack`, which the P2 gate, the reference solver and
the calibration read: every full pack holds a fetch-only source (geoBoundaries), so B would
refuse every full-pack export.

Decision: A, taken under the same standing rule; Antonio may override.
Row: ADR 0498

### D3. Where does the attribution go?

Options:

- A. In `NOTICE.txt` beside every export written from a pack: the credit of each source in the
  pack's lineage (`sources.toml`, ADR 0217) and the sources of D2. A fixture export credits no
  source and writes none.
- B. Also in each exported file's metadata, as ADR 0213 wrote. Exported tables are written
  without extra schema metadata so their bytes stay deterministic (`table::write`), and a second
  copy of the credits per file is a second representation of one fact.

Recommendation: A, because one file per export folder carries the whole credit, the exported
tables' bytes and digests do not move, and the notice is generated from the register, never
typed.

Decision: A, taken under the same standing rule; Antonio may override.
Row: ADR 0499

## Spec changes

- 16.1: the manifest records each table's lineage by build stage (ADR 0497); every export from a
  pack carries `NOTICE.txt` with the credits of that lineage (ADR 0499), naming the sources whose
  derived initial state and input tables stay for local use (ADR 0498).
- ADR 0213: amended by this RFC (Exports bullet and the first test).

## Consequences

- `manifest.json` gains `lineage`, a list of source ids per written file; it is not in the pack
  hash (RFC 0383). A subset keeps each table's lineage less its excluded sources, and a table it
  adds takes the whole input pack's (ADR 0374). A pack built before this reads its manifest's
  sources as its lineage.
- `ceteris export`, `run` (with or without `--history`), `run FILE`, `ensemble`, `effects` and
  `explain` write `NOTICE.txt` when they read a pack.
- The app's exports, when built (ADR 0197), call the same `ceteris_pack::notice::write`.
- Per-table lineage (D1 B) is left as a refinement; it changes no format.
