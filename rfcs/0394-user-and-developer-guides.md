# RFC 0394. User and developer guides in one book, checked on every PR

Status: accepted
Date: 2026-11-30
Design sections: 15.7, 21.1
Release: 1.0, R (#791)
Research: none; the gap is row G6 of `reports/completeness-gaps-2026-11-30.md`

## Summary

ADR 0219 (proposed) set out a documentation set: model description, methods, user guide,
developer guide and API reference, as an mdBook in `docs/`, built in CI. The completeness audit
(#791) found none of the guides: CONTRIBUTING.md points to CLAUDE.md, and no public crate checks
its doc comments. This RFC accepts the guide half of ADR 0219 and fixes how it is kept true. The
model description (ODD) is #783 and the methods pages generated from the scorecard stay with P9;
both join the same book.

## Decisions

### D1. Where do the guides live, and what is in them?

Options:

- A. One mdBook under `docs/book/` with three parts: a user guide (install and first run, a first
  fork, comparing branches, exporting, the command line), methods (pointers to the spec, the
  module SPECs, the ODD and the pre-registration) and a developer guide (building and testing, the
  pack, the determinism rules, the decision process, the style note for user-facing text that
  ADR 0222 uses). Repository files are linked by their GitHub address, so the built book works on
  its own.
- B. Separate Markdown files in `docs/`, read on GitHub.

Recommendation: A, because ADR 0219 already chose mdBook and one book with a table of contents is
what an outsider opens first; B leaves no single entry point.

Decision: A, recommended, under Antonio's standing go-ahead of 2026-11-30 (accepts every
recommended, most correct long-term option; recorded in #791).
Row: ADR 0476

### D2. How is the book kept from breaking?

Options:

- A. `ceteris-rows check`, which CI runs on every PR, also checks the book: every page in
  `SUMMARY.md` exists, every page is listed, every relative link reaches a page of the book and
  every repository link names a file on main. `mdbook build` joins CI when the lead adds the step
  (agents do not edit `.github/`); publishing waits for the repository to open (ADR 0218).
- B. Only `mdbook build` in CI.

Recommendation: A, because it runs today without a workflow change and catches what `mdbook
build` does not (a link to a repository file that was moved or deleted).

Decision: A, recommended, under the same go-ahead, 2026-11-30.
Row: ADR 0477

### D3. How do the library crates get documented?

Options:

- A. A ratchet: `scripts/check_missing_docs.sh` counts `missing_docs` warnings per library crate
  against `scripts/missing-docs.toml` and fails when a count rises or falls without the baseline
  moving with it. A crate at zero leaves the baseline and gains `#![warn(missing_docs)]`, which
  clippy's `-D warnings` then enforces. Run before every push; proposed for CI.
- B. `missing_docs = "warn"` for the whole workspace now.

Recommendation: A, because the crates hold about 2,000 undocumented public items (main d7a6085,
2026-11-30) and B would fail clippy on every PR until all are written; A stops the count growing
today and turns into B crate by crate.

Decision: A, recommended, under the same go-ahead, 2026-11-30.
Row: ADR 0478

## Spec changes

- Section 15.7, Documentation: the user and developer guides and their checks (D1 to D3); ADRs
  0476 to 0478.
- Section 21.1, R: the release ships the guides with the minimum pedia (D1); ADR 0476.

## Build

`docs/book/` (book.toml, SUMMARY.md, 13 pages); `tools/rows/src/book.rs` with tests on planted
errors, wired into `check`; `scripts/check_missing_docs.sh` and `scripts/missing-docs.toml`
(nine crates, 2,000 items in all; `ceteris-fuzz` and `ceteris-geos-coverage` are at zero and gain
the lint); CLAUDE.md's push checklist and CONTRIBUTING.md point to both. Follow-ups: the CI steps
(`mdbook build docs/book`, `scripts/check_missing_docs.sh`) for the lead, and Pages publishing at
the open.
