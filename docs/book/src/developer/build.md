# Building and testing

The engine is a Rust workspace in [`crates/`](https://github.com/animal-spirits/ceteris/tree/main/crates); the desktop app in
[`app/`](https://github.com/animal-spirits/ceteris/tree/main/app) (Slint, wgpu) is a separate cargo workspace, so run its commands from `app/`
too. The repository-wide rules are in [`CLAUDE.md`](https://github.com/animal-spirits/ceteris/blob/main/CLAUDE.md) and
[`docs/development-laws.md`](https://github.com/animal-spirits/ceteris/blob/main/docs/development-laws.md).

## Before every push

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
scripts/check_clippy_bans.sh
cargo test --workspace
cargo run -p ceteris-rows -- check
scripts/check_missing_docs.sh
```

`check_clippy_bans.sh` proves the determinism bans in `clippy.toml` still fire.
`ceteris-rows check` checks the decision register, the spec cross-references and this book's
links. `check_missing_docs.sh` holds each crate's count of undocumented public items to its
baseline, so the count only falls (see below).

## Goldens

The golden hashes are in [`tests/golden/`](https://github.com/animal-spirits/ceteris/tree/main/tests/golden), checked by each crate's
`tests/golden.rs`. A golden that moves is a reviewed event: the commit and the changelog say why
(`### BEHAVIOUR: ...`) and the hashes change in the same commit. The acceptance suites run in
release:

```sh
cargo test -p ceteris-core --release --test golden --test p0_acceptance
cargo test -p ceteris-econ --release --test golden --test p2_acceptance
```

Tests that need the full data pack read its directory from `CETERIS_PACK` and are skipped
without it; the nightly gate runs them on the full pack.

## Supply chain

`cargo deny check` (wrapped by `scripts/check_deny.sh`) checks licences, advisories, bans and
sources against [`deny.toml`](https://github.com/animal-spirits/ceteris/blob/main/deny.toml). A new dependency must pass it.

## Documentation

This book is under [`docs/book/`](https://github.com/animal-spirits/ceteris/tree/main/docs/book). Build it with `mdbook build docs/book`; the
output goes to `target/book`. Links to repository files use their GitHub address, and
`ceteris-rows check` fails when a linked file or a page in `SUMMARY.md` does not exist.

Public items of the library crates get doc comments. Each crate's count of undocumented public
items is recorded in [`scripts/missing-docs.toml`](https://github.com/animal-spirits/ceteris/blob/main/scripts/missing-docs.toml);
`scripts/check_missing_docs.sh` fails when a count rises, and also when it falls without the
baseline being lowered in the same change. A crate that reaches zero drops out of the baseline
and gains `#![warn(missing_docs)]`, which clippy then enforces.
