# RFC 0519. Before a second origin: the pack format and the county lock

Status: accepted
Date: 2026-12-18
Design sections: 16.1
Release: 1.0 (P9 Branch D, #226, #1527)
Research: none; the code read for this RFC is cited below

## Summary

ADR 0811 threads the origin year through the pack build and records it in the manifest, but
binaries built before it assume 2000. Such a binary can rewrite a pack of another origin in place
(`pack build --econ-only`), since the only check it makes on an existing pack is its format
(`EconRefresh::read`, "pack format is not 3"). And `pack record-counties` records the county lock
against one origin's border exclusions, which a build for another origin then reads. Both must be
settled before the first pack for an origin other than 2000 is built (#1527). No such pack exists
yet: `pack build --year Y` stops at the first missing dated config for every Y but 2000.

## Decisions

### D1. How do binaries that predate the origin year refuse a pack of another origin?

Options:

- A. Bump the pack format from 3 to 4 for every pack, in `ceteris_pack::table` and its mirror in
  `ceteris_geo::pack`. A binary of format 3 refuses every format-4 pack, at `EconRefresh::read`
  for an in-place rewrite and at the geo loader for a read. The format enters every table's
  schema metadata and the pack hash (ADR 0439), so every table digest and the pack goldens move:
  the bump lands with the owner-side 2000 rebuild and golden move that ADR 0812 already needs
  (#1529), so one rebuild and one golden move carry both.
- B. Format 4 for packs of other origins only, 3 for 2000: no 2000 rebuild, but the format then
  restates the year the manifest records, every reader accepts two formats and must check which
  goes with which year, and a later format bump has to bump both.
- C. No bump; rely on the year check that binaries after ADR 0811 make. A binary built before it
  makes no such check, so it still rewrites a 2005 pack with 2000 inputs, which is the failure
  #1527 names.

Recommendation: A, because the format is the one check every older binary already makes, a
single format keeps one fact in one place, and riding the rebuild ADR 0812 requires costs no
extra rebuild or golden move.

Decision: A, recommended, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0814

### D2. Which origin does the county lock belong to?

`regions_per_country` counts Natural Earth admin-1 regions per current country (`adm0_a3`) and
drops the origin's excluded countries (`[exclude]` of `borders_Y.toml`); `choose_level` picks each
country's level from its own count only. So the origin changes which countries the lock lists,
never a listed country's level or file.

Options:

- A. One lock for every origin: `record-counties` applies no origin's exclusions and lists every
  current country geoBoundaries covers at a usable level. A build keeps the counties of the
  countries its origin keeps; a county with no province at that origin is dropped, as `clip`
  already drops a county it cannot place. The 2000 lock is unchanged unless geoBoundaries gives
  Antarctica (2000's only exclusion) a county level, which the next recording shows.
- B. One lock per origin, `counties_Y.lock.toml`: matches the dated config names of ADR 0811, but
  each lock is recorded on a different day against the same cache names
  (`geoboundaries/{iso}-{level}.geojson`), so a file geoBoundaries revised between two recordings
  would carry two digests under one name.
- C. Record the origin in the lock and refuse a build for another origin: only one origin can be
  built from a checkout, while the hindcast needs the 2005 and 2010 packs together (ADR 0241).

Recommendation: A, because the level choice does not depend on the origin, one lock keeps one
file and one digest per country, and dropping an unplaced county is what the build already does.

Decision: A, recommended, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0815

## Spec changes

- 16.1: the pack format is 4 from the first build after ADR 0812's rebuild (ADR 0814); the county
  lock serves every origin (ADR 0815).
- `specs/p9/PLAN.md` Branch D: the format bump with the 2000 rebuild, and the origin-free lock.

## Evidence

- Code read at main 14487843: `crates/ceteris-pack/src/table.rs` (`PACK_FORMAT = "3"`, written to
  each table's schema metadata), `crates/ceteris-geo/src/pack.rs` (its mirror, checked on load),
  `crates/ceteris-pack/src/manifest.rs` (`EconRefresh::read` refuses another format; the pack
  hash line `pack_format={format}`), `crates/ceteris-pack/src/geo/counties.rs`
  (`regions_per_country`, `choose_level`, `lock_text`, `clip`), `crates/ceteris-pack/src/fetch.rs`
  (`entries` reads the one lock), `crates/ceteris-pack/config/borders_2000.toml` (`[exclude]` holds
  ATA only).
- ADR 0241: packs for other origins come from the same code; only initial conditions differ.
- ADR 0439: the pack hash covers the pack format.
- ADR 0812: the 2000 rebuild and golden move are owner-side.

## Follow-up

- D1 code: bump both constants and the tests that name format 3 on the #1529 branch, before its
  owner-side rebuild.
- D2 code: `regions_per_country` without the origin's exclusions, and `record-counties` without
  the origin year (this RFC's PR); the next `record-counties` run confirms the 2000 lock.
