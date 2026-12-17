# RFC 0512. Held-out files open only in the scorer

Status: accepted
Date: 2026-12-17
Design sections: 15.6, 17.1, 19.3; specs/score and econ SPECs; RFC 0314; ADRs 0050, 0782
Release: 1.0, P9 (#741)
Research: none new; the evidence is the code at 26efbae, RFC 0314 and the score SPEC

## Summary

RFC 0314's acceptance says only the scorer reads held-out sources, and its D2 named a runtime
guard, `heldout::open`, as the end state. At 26efbae the scorer had `heldout::open`, but no
held-out file was opened through it: the real GDP check and the C6 wealth proxy check
(`crates/ceteris-pack/tests/econ_build.rs`), the HMD checks
(`crates/ceteris-pack/tests/hmd_life_tables.rs`) and the ADB MRIO test
(`crates/ceteris-score/tests/mrio_adb.rs`) each opened its file from the cache by name, and
`read_by` named those tests. ADR 0782 and the score SPEC keep `ceteris-score` free of dependents
but the CLI, and `no_crate_but_the_cli_depends_on_the_scorer` checks it, so a pack test cannot
call the scorer. This RFC moves every held-out read into the scorer, makes the guard check that
`read_by` is scorer library code, and states which validation files are not held out. It also
adds `ceteris-score` to the crate tree of 19.3, which has lacked it since RFC 0314. No pass
number, tolerance or golden changes.

## Decisions

### D1. Where are held-out files opened, and where do the checks that read them live?

Options:

- A. A scorer module, `ceteris_score::files`, names every file of an H or R source and opens it
  through `heldout::open` (register, pre-registration of an H source, pinned sha256), then
  parses it with the pack's reader of its format. It is the `read_by` of each held-out file in
  `validation.toml`. The checks move into `ceteris-score`'s tests (`econ_heldout.rs` for the
  real GDP and wealth proxy checks, `hmd_life_tables.rs`, `mrio_adb.rs`). The econ checks score
  the `econ_countries.arrow` that the revision's own builder writes from the fetch cache into a
  scratch directory, as before the move, so a stale table installed in a pack cannot pass for the
  current builder; the ADB MRIO check reads the built pack's `countries.arrow`; the HMD checks
  validate the source data itself. A refusal other than a file missing from the cache fails the
  test.
- B. `ceteris-pack` takes `ceteris-score` as a dev-dependency and its tests call
  `heldout::open`: a dependency cycle through dev-dependencies, and it breaks ADR 0782 and the
  score SPEC's one-reader invariant, which counts dev-dependencies.
- C. The tests keep opening their files and first call `heldout::open` for the digest:
  `read_by` stays at test paths, so RFC 0314's acceptance is still unmet, and option B's
  dependency is needed anyway.

Recommendation: A, because it is the only option that meets RFC 0314's acceptance without a
dependency ADR 0782 forbids, and it checks the digest and the pre-registration on every read
where today nothing does. The econ checks keep their scratch build and their pass numbers.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-17 (#741).
Row: ADR 0796

### D2. How is "only the scorer reads" checked?

Options:

- A. A fourth rule in `check-sources`'s held-out guard (`holdout_guard_clean`): every `read_by`
  of a held-out file lies in `crates/ceteris-score/src/`, the scorer's library code. Rule 2
  already fails any other file that names the file.
- B. No new rule; review keeps `read_by` in the scorer.

Recommendation: A, because the guard then fails on the mistake RFC 0314 exists to prevent, at
the cost of one prefix test, and a scorer test cannot become a second reader either.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-17 (#741).
Row: ADR 0797

### D3. Are validation files with no `holdout` class held out?

Two files in `validation.toml` have a source with `use = "validation"` and no class: the
MAcMap-HS6 2001 tariffs, an input of the gravity estimator read by
`crates/ceteris-calibrate/src/gravity.rs` (#864) and kept out of the pack because the data are
CC BY-NC-SA, and the Yotov et al. (2016) sample, the estimator's replication check.

Options:

- A. No. RFC 0314's rules and D1's routing cover H and R sources only, as RFC 0314 D1 defines
  held out; calibration keeps opening these two directly, and `heldout::open` still accepts them
  for a scorer that needs them.
- B. Route them through the scorer too: calibration would have to depend on `ceteris-score`,
  which ADR 0782 forbids, or the estimator would move into the scorer.
- C. Give them a new `use` (for example cache-only): a change to ADR 0050's schema that alters
  no read and no check today.

Recommendation: A, because neither file is a validation target: one is a calibration input and
the other a check of the estimator's code, and scoring calibration against either is not what
the held-out rule guards against.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-17 (#741).
Row: ADR 0798

## Spec changes

- 15.6: held-out files open only through `ceteris_score::files`; the guard's scorer rule; files
  with no class are not held out (ADRs 0796 to 0798).
- 17.1: P160 names the scorer test that holds `BENCHMARK_TOLERANCE` (ADR 0796).
- 19.3: `ceteris-score/` in the crate tree (ADR 0796).
- specs/score/SPEC.md: the `files` readers, the invariant and its tests (ADRs 0796, 0797).
- specs/econ/SPEC.md and specs/pre-p3/PLAN.md: where the real GDP check now runs (ADR 0796).

## Tests

- `crates/ceteris-pack/tests/check_sources.rs`
  `a_held_out_file_read_outside_the_scorer_is_reported`: a `read_by` outside
  `crates/ceteris-score/src/`, a scorer test included, is reported; the other fixtures name a
  scorer path.
- `holdout_guard_clean` and `hmd_never_feeds_calibration` pass on the real register with every
  held-out `read_by` at `crates/ceteris-score/src/files.rs`.
- The moved checks keep their assertions; without the pack or the file in the cache they skip,
  as before.
