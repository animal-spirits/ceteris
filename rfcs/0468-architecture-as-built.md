# RFC 0468. Section 19 and the core SPEC record the architecture as built

Status: accepted
Date: 2026-12-12
Design sections: 4.1, 19 (intro, 19.1, 19.4), 21 (P3); core SPEC (Schedule, Hazard draws, Snapshots); ADR 0024
Release: 1.0, P3 (records; no kernel change)
Research: spec audit of 2026-12-11 (#1245, tracker #1253)

## Summary

The spec audit of 2026-12-11 found five places where section 19, section 4.1 and the core SPEC
describe an architecture the code left. Three are plain corrections to existing rows: snapshots are
the canonical `CETS` binary in content-addressed zstd chunks at fixed 64 KiB offsets (ADRs 0002,
0326), not Arrow; the app is native Slint over wgpu (ADR 0088), not a webview or a web map; the
snapshot format is 3, not 2. Three are decisions the spec never took: ensembles run lone members
one after another, not lanes (Antonio, 2026-11-08, `specs/p3/PLAN.md` Task C1, #197); concurrency
between systems is one hand-paired overlap, not a graph from declared read and write sets (RFC 0287
item 11 as built); and the transport graph is an in-house compressed sparse row graph with Dijkstra,
not petgraph. This RFC records those three and makes the reserved random-stream ids the
`SystemId` constants the core SPEC already names.

## Decisions

### D1. How do ensemble members run?

ADR 0024 put members in 8 to 32 lanes of one process, in lockstep. Branch L built the lanes
(`EconLanes`, generic over `const L`, lane k equal to the scalar run with seed k) and benchmarked
them at 0.6 to 0.7 of scalar throughput and about 350 MiB per lane (`specs/workbench/SPEC.md`).

Options:

- A. Members run as lone worlds one after another, each with the full thread pool; `EconLanes`
  stays a tested API with no run path (wire-or-park, ADR 0353).
- B. Lanes as in ADR 0024.

Recommendation: A, because lanes were measured slower and larger than scalar runs.

Decision: A, Antonio, 2026-11-08 (#197).
Row: ADR 0662

### D2. How do systems run concurrently?

Section 19.4 says systems with disjoint read and write sets run concurrently, from a static
dependency graph built from declared read and write sets. No system declares its sets. The one
overlap built (RFC 0287 item 11) begins E3's price refresh at T1 on the thread pool, with its reads
and writes argued in the trade SPEC and the result equal to computing it at E3.

Options:

- A. Build declared read and write sets and the dependency graph now. Every system gains a
  declaration the compiler does not check, for one overlap.
- B. Systems run singly, in schedule order. An overlap is paired by hand: its module spec lists
  what it reads and writes and why nothing between start and join touches them, and a test shows
  the overlapped result equals the serial one. A declared-set graph is proposed by RFC when a
  second overlap is.

Recommendation: B, because one overlap does not pay for a declaration on every system, and the
hand-paired one is checked by an equality test.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-12.
Row: ADR 0663

### D3. Which graph library carries the transport network?

Options:

- A. The in-house compressed sparse row graph and binary-heap Dijkstra in `ceteris-geo`
  (`graph.rs`, `paths.rs`), as built: costs as bit patterns of non-negative `f64`, ties broken by
  node id, so paths are deterministic.
- B. petgraph, as 19.1 says. A dependency whose tie-breaking and float handling we would have to
  pin and audit for determinism, for no capability the network needs.

Recommendation: A, because it is built, deterministic by construction and needs no dependency.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-12.
Row: ADR 0664

## Corrections to existing rows

- 19 intro and 4.1 item 7: the app is native (ADR 0088); no webview or web map.
- 19.1 Snapshots and 19.4: canonical binary, zstd chunks at fixed 64 KiB offsets (ADRs 0002, 0326).
- Core SPEC Snapshots: format version 3 (worlds carry their parameters and name their network,
  RFC 0285).
- Core SPEC Hazard draws: the reserved stream ids are `SystemId` constants in `ceteris-core`
  (`HAZARD`, `BOOTSTRAP`, `PERMUTATIONS`, `PARAM_DRAW`, from 0xFFF0), and `Schedule::new` refuses a
  system id in that range. The values are unchanged, so no hash moves.
- rfcs/README index: ADR 0024 superseded for the runner by this RFC; lanes stay a tested API.

## Spec changes

- 19 intro: native app, no webview (ADR 0088).
- 19.1: Graphs row (D3), Snapshots row (ADRs 0002, 0326).
- 19.4 Parallelism: concurrency bullet (D2). Ensembles and calibration: members and lanes bullets
  (D1), chunk bullet (ADR 0326).
- 4.1 item 7: native app.
- 21 P3: ensembles of lone members (D1).
- Core SPEC: Schedule (D2), Hazard draws (reserved ids), Snapshots (format 3).

## Tests

- `a_system_cannot_take_a_reserved_stream_id` (`ceteris-core` schedule).
- Existing: hazard, effects, attribution and ensemble tests and the goldens are unchanged, since
  the stream ids keep their values.
