# RFC 0539. The pack manifest records what the build opened

Status: accepted
Date: 2026-12-19
Design sections: 16
Release: 1.0, P9 (owner-side pack build)
Research: [What a pack manifest should record](../docs/research/pack-provenance-2026-12-19.md);
issue #1467; code read at main 01281332

## Summary

The pack manifest lists every fetch entry as a source, present or not, derives every econ table
from all of them, and records no tool version and no imputation summary. Readers open the fetch
cache by path in about 69 places, and only the build and the in-place econ refresh check a file's
digest before reading it. This RFC makes the manifest record what the build did: the files it
opened, the stage lineage over those files (refining ADR 0497), the versions of the external
tools that shape the map files, and per-table counts of imputed rows. One opening function
records each file and checks its digest, and the download states its timeouts and retries. The
pack hash (RFC 0383) and the pack format are unchanged, since neither covers these fields. The
code is #1467.

## Decisions

### D1. Which fetched files does the manifest list?

Options:

- A. Every fetch entry, as now: an optional file the build skipped, such as SEA when absent, is
  listed, and nothing says whether SEA or AAMNE shaped `econ_countries`.
- B. The files the build opened: every reader opens a cached file through one function in
  `ceteris-pack`, which records the entry (source, name, SHA-256); `sources` lists the recorded
  files, sorted by name.
- C. The files present in the cache: closer than A, but a present file the build never reads is
  still listed.

Recommendation: B, because a provenance record lists what was used, with its digest (SLSA
Provenance v1's resolved dependencies, PROV's `used`), and it is the only option that tells a
reader whether an optional source shaped a table. A reader that opens a cache file any other way
is a bug; a test lists the cache-path joins outside the opener.

Decision: B, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-19.
Row: ADR 0859

### D2. How fine is each table's lineage?

Options:

- A. As ADR 0497: by stage, econ tables from every fetch entry's source.
- B. By stage over the opened files: world files from the sources the world stage opened, econ
  tables from every source the build opened (the world's included, since the econ stage is built
  on the world), plus the currency table's source.
- C. Per table, through a recorder scoped to each table writer: RFC 0403 D1 found that provinces
  feed every econ table, so most econ tables would still list most sources, and data loaded
  before a scope opens escapes it unless every value carries its sources.

Recommendation: B, because it keeps ADR 0497's guarantee (each table's lineage is a superset of
its true sources, so a notice never under-credits and a restriction is never missed) and drops
the sources the build never read, at the cost of D1's opener, which B reuses. C stays the
refinement RFC 0403 named; it changes no format.

Decision: B, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-19.
Row: ADR 0860

### D3. Does the manifest record tool versions?

Options:

- A. No: the map files' hashes are in the pack hash, and a different `tippecanoe` or GEOS shows
  only as a different hash with no recorded reason.
- B. Yes, in a `tools` object: the `tippecanoe --version` line, the GEOS version the build linked
  (or `null` without the `geos` feature), the Ceteris version and the rustc version the binary
  was built with.
- C. Pin the versions and refuse a build with others: reproducible by construction, but the pack
  build already runs on one owner machine, and a pin blocks a security update of a tool.

Recommendation: B, because the tools change the output bytes and a build record names them, as
Debian's `.buildinfo` does; a pin can follow if two machines ever build packs.

Decision: B, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-19.
Row: ADR 0861

### D4. How does the manifest record imputation?

Options:

- A. It does not: the flag columns in each table stay the only record.
- B. An `imputation` object: for each written table, each boolean flag column whose name is
  `imputed` or ends in `_imputed` or `_estimated`, the count of rows where it is true, beside the
  table's row count.
- C. The list of imputed rows: repeats the tables in the manifest.

Recommendation: B, because it shows a pack's degree of imputation without reading the tables,
is computed from the written tables so it cannot drift from them, and leaves the columns as the
record (spec 16).

Decision: B, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-19.
Row: ADR 0862

### D5. Which reads check a cached file's digest?

Options:

- A. As now: the build and the in-place econ refresh run `verify_cached` first; the calibration
  commands and tests read files unchecked.
- B. Every read: D1's opener checks a pinned file's digest and size the first time a process
  opens it, and skips a file that `verify_cached` already checked in that process, so a build
  still hashes each file once. A wrong file is an error naming the file and both digests.
- C. Hash on every `fetch` call: hashes a file again each time and still misses readers that do
  not call `fetch`.

Recommendation: B, because it closes every read path with one check and costs no second hash in
the build.

Decision: B, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-19.
Row: ADR 0863

### D6. Does a download state its timeouts and retry?

Options:

- A. As now: reqwest's blocking default timeout applies and nothing retries within a run.
- B. Stated values: a 30-second connect timeout, a 120-second timeout on each read with no
  total timeout (a large file takes as long as it takes), and up to three attempts per URL with
  waits of 5 and 30 seconds, each resuming from the `.part` file; the mirror is tried after the
  upstream URL's last attempt, as now.

Recommendation: B, because the resume makes a retry cheap and explicit values make the
behaviour independent of the HTTP library's default.

Decision: B, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-19.
Row: ADR 0864

## Consequences

- ADR 0497 is superseded by ADR 0860 (same stage rule, over the opened files).
- `manifest.json` gains `tools` and `imputation`; `sources` and `lineage` keep their shape and
  narrow to what the build opened. The pack hash and `pack_format` do not change; a subset keeps
  `tools`, and its `imputation` counts its own tables.
- Acceptance (#1467): the CI pack's manifest lists exactly the files its build opened; a test
  builds a fixture with and without the SEA file and checks the manifest and `econ_countries`; a
  corrupted cache file is refused on the econ-only path and by a calibration command.

## Spec changes

- 16: the manifest records each opened file's source, name and SHA-256, the stage lineage over
  the opened files, the tool versions and per-table imputation counts; every cache read checks
  its file; downloads state timeouts and retries (ADRs 0859 to 0864).
