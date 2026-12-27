# What a pack manifest should record: files opened, lineage, tools and imputation

Date: 2026-12-19. Issue #1467. Code read at main 01281332. Read-only: nothing was built or run.

## Question

The pack manifest (`crates/ceteris-pack/src/manifest.rs`, spec 16) is the pack's provenance
record. Licences reach exports through it (ADRs 0497, 0499), and the source check reads it. What
should it record so that it states what the build did, no more and no less, and which of the
read paths that open the fetch cache should check a file before reading it?

## What the code does now

- `sources`: every entry of `config/fetch.toml` (606 today, 539 of them optional), whether
  or not the file is in the cache or the build opened it. An optional file the build skips, such
  as SEA when it is absent (`econ/build.rs`, `if sea_path.exists()`), is listed all the same.
  When SEA or AAMNE is present it changes `econ_countries` columns, and nothing in the manifest
  says whether it was read.
- `lineage`: by build stage (ADR 0497, RFC 0403 D1 A). World files derive from the six sources of
  `WORLD_SOURCES`; every econ table derives from every source in `econ_sources`, which is every
  fetch entry's source plus the currency table. An upper bound, so a notice never under-credits.
- No tool versions: the vector tiles come from `tippecanoe` (`web/tiles.rs`, an external
  process) and the polygon overlay from GEOS (`geos` feature), and neither version is recorded.
  Both shape the map files, whose hashes are in the pack hash (RFC 0383).
- No imputation record in the manifest. The tables flag imputed values in their own columns
  (`gdp_imputed`, `edu_imputed`, `va_imputed`, `price_level_imputed`, `tfr_estimated`,
  `mu_estimated` and others), as spec 16 requires.
- Verification: `pack build` and the in-place econ refresh call `fetch::verify_cached` before
  reading (#1411, #1412). `fetch::fetch` returns a cached file unhashed, and the calibration
  commands (`ceteris calibrate`) open cache files by path with no check. About 69 sites under
  `crates/ceteris-pack/src` join a cache path.
- Downloads: `reqwest::blocking` with no timeout set, so reqwest's default applies (30 seconds
  for connect, read and write, per its 0.13 documentation), and no retry; a failed transfer keeps
  its `.part` file and resumes on the next run.

## Practice elsewhere

- SLSA Provenance v1 (OpenSSF) splits a build record into the build definition, whose
  `resolvedDependencies` list the artefacts the build actually consumed with their digests, and
  the run details, whose `builder` carries the builder's identity and version. Dependencies are
  what was used, not what was available.
- W3C PROV-DM (2013) models provenance as entities, activities and agents, with `used` linking an
  activity to the entities it read and `wasDerivedFrom` linking an output to its inputs. A
  derivation may be recorded at any granularity; a coarser one is still sound as long as it is a
  superset of the true inputs.
- Frictionless Data Package records each resource's path, hash and bytes, and its `sources` and
  `licenses`, per resource.
- Debian's `.buildinfo` (Reproducible Builds) records the exact versions of the tools installed
  in the build environment, because a different compiler or tool can change the output bytes.

The common rule is to record what was used, with digests, and the versions of the tools that
can change the output bytes.

## Findings

1. Listing every fetch entry overstates provenance. Recording the files the build opens, through
   one function that every reader uses, gives SLSA's "resolved dependencies". It also tells a
   reader whether SEA or AAMNE shaped `econ_countries`.
2. Per-table lineage stays out of reach at a reasonable cost: RFC 0403 D1 found that provinces
   feed every econ table, so most econ tables derive from most sources, and the per-table
   recorder touches every reader of the owner-side build. Stage lineage taken from the opened
   files instead of from every fetch entry keeps ADR 0497's guarantee (a superset of each table's
   true sources, as PROV allows) and drops the sources the build never opened.
3. Tool versions belong in the manifest, as in `.buildinfo`: `tippecanoe` and GEOS shape the map
   files' bytes, and a pack built with other versions has another hash with no recorded reason.
4. Imputation is already flagged row by row in the tables. A manifest summary (per table, per
   flag column, the count of flagged rows) makes a pack's degree of imputation visible without
   reading the tables. The columns stay the record.
5. The one opening function can also check each file's digest the first time a process opens it,
   which covers the calibration commands and the tests. `verify_cached` already hashes every file
   up front in a build; the opener can skip a file that call has checked, so a build still hashes
   each file once.
6. The download should state its timeouts and retry a stalled transfer a bounded number of times,
   since the `.part` resume already makes a retry cheap. Explicit values make the behaviour
   independent of the HTTP library's default.

## Outcome

RFC 0539, ADRs 0859 to 0864.
