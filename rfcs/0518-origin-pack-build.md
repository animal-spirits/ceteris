# RFC 0518. Building an origin pack: dated inputs, gap filling at an origin, and the run's start year

Status: accepted
Date: 2026-12-18
Design sections: 15.4, 16.1
Release: 1.0 (P9 Branch D, #226)
Research: none; the sources read for this RFC are cited below

## Summary

Spec 16.1 makes the start year a pipeline parameter (1995-2022), and 15.4 scores rolling origins
built for 2000, 2005 and 2010 by the same code (ADRs 0241, 0482). The code has one origin: a
constant `YEAR = 2000` in the pack readers, which ignores the `year` of `pack.toml` that the
manifest records and the output path uses, and 2000 written into file names (BACI `Y2000`,
WorldPop `ppp_2000`, ILOSTAT `_A_2000`, the Socio-Economic Accounts' year column, the tariff year), config files
(`borders_2000.toml`, `disputed_2000.toml`, `policy_rules.toml`, the currency table's start date)
and the disputed-territory field `in_2000`. Three questions are not settled by the spec: how a
build finds an origin's dated inputs, which years may fill a gap at an origin, and how a run is
kept to its pack's origin.

## Decisions

### D1. How does a build find an origin's dated inputs?

Options:

- A. One year threads through the build: `pack.toml`'s `year`, which `ceteris pack build --year Y`
  overrides for one build, the manifest recording the effective configuration. Every input dated
  by the origin is named by it: config files `borders_Y.toml`, `disputed_Y.toml` and
  `policy_rules_Y.toml`, the currency table covering 1 January of Y, the disputed field `at_origin`,
  and each source file whose name carries a year (the reader forms it from Y). A build for an
  origin with any of these missing stops and names the file; nothing falls back to 2000.
- B. One config file per input with a column or table per origin year: fewer files, but every
  reader must pick its column, and a missing origin is a missing key rather than a missing file.
- C. Keep 2000 in the code and copy the build for each origin: two builds would drift, against
  ADR 0241 (only initial conditions differ).

Recommendation: A, because it implements 16.1's parameter with one code path, keeps each dated
record whole and reviewable on its own (the 2000 border and dispute files are sourced line by
line), and fails loud on an origin whose inputs were never prepared.

Decision: A, recommended, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0811

### D2. Which years may fill a gap in an origin's data?

A reader takes the value of the year nearest the origin within five years (`WINDOW`), so a 2010
pack could fill a gap with a 2014 value, inside the 2011-2018 selection window its forecast is
scored on (ADR 0107).

Options:

- A. Look back only: the latest year from Y - 5 to Y. Every origin then reads nothing dated after
  itself, the rule of ADR 0462 for releases, applied to the data years too. The 2000 pack changes
  wherever a gap was filled from 2001 to 2005, so its rebuild and golden move are owner-side and
  Antonio's to bless; the code that threads the year keeps today's window until then, so it moves
  no hash.
- B. Keep the symmetric window and flag values from after the origin, as ADR 0461 flags
  latest-vintage values: the 2010 origin keeps reading 2011-2015 data, so its scores are not out of
  sample.
- C. Cap the window at the end of the calibration window (2010): the 2000 pack is unchanged, but a
  2005 origin still reads 2006-2010, which its own forecast covers.

Recommendation: A, because a pseudo-out-of-sample forecast must use only information available at
its origin (Tashman 2000; Croushore and Stark 2001), and one rule for every origin is what
ADR 0241 asks.

Decision: A, recommended, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0812

### D3. How is a run kept to its pack's origin?

Options:

- A. The scenario's `start_year` must equal the pack's recorded `year`; a run, the CLI and the
  Workbench refuse a mismatch with an error naming both. The replay tape and the scorer already key
  dates by `start_year`, so a 2005 pack run as 2000 would replay the wrong years.
- B. Take the start year from the pack and drop it from the scenario: removes the field from a
  published file format (format 1), an RFC change of its own for no gain over a check.

Recommendation: A, because it fails loud at the one place both values meet and changes no format.

Decision: A, recommended, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0813

## Spec changes

- 16.1: the start year is `pack.toml`'s `year` or `--year`; inputs dated by the origin are named by
  it and a missing one stops the build (ADR 0811); a gap is filled from the latest year in the five
  before the origin (ADR 0812).
- 15.4: a run's start year equals its pack's (ADR 0813).
- `specs/p9/PLAN.md` Branch D: the three rows and the staging of D2.

## Evidence

- Spec 16.1: "The start year is a pipeline parameter (1995-2022)."
- ADR 0241: packs for other origins come from the same code; only initial conditions differ.
- ADR 0462: a run from an origin reads only releases dated on or before 1 January of the origin
  year.
- Tashman, L. J. (2000). Out-of-sample tests of forecasting accuracy: an analysis and review.
  International Journal of Forecasting 16(4), 437-450: rolling-origin evaluation fits and starts
  each forecast on data up to its origin only.
- Croushore, D. and Stark, T. (2001). A real-time data set for macroeconomists. Journal of
  Econometrics 105(1), 111-130: data unavailable at the forecast date bias forecast comparisons.
- Code read at main 7434934f: `crates/ceteris-pack/src/read/mod.rs` (`YEAR`, `WINDOW`,
  `nearest_year`), `build.rs` (`default_out` reads `pack.toml`'s `year`), `manifest.rs` (records it),
  `ceteris-run/src/scenario.rs` (`start_year`, default 2000).

## Follow-up

- Code: thread the year through the build with today's window (no hash moves), then the
  look-back window with the 2000 rebuild and golden move (Antonio's), then the 2005 and 2010 config
  files and fetches (Mac), as #226's sub-items.
