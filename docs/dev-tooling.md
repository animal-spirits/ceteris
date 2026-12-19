# Developer tooling

## Tests: cargo-nextest

`cargo install cargo-nextest --locked`, then `cargo nextest run --workspace` (doctests stay
with `cargo test --workspace --doc`). Config in `.config/nextest.toml`:

- Default profile: no retries, so a flaky test fails locally.
- `--profile ci`: two retries; a pass on retry is reported FLAKY and is a bug to file. Golden
  and acceptance binaries, and every binary that compares hashes or runs at several thread
  counts, never retry, since a retry would hide drift or nondeterminism.

Tests that need a pack read it from an environment variable (`CETERIS_PACK` and its variants)
and skip with a note when it is unset. `CETERIS_REQUIRE_DATA=1` turns that skip into a failure
naming the variable; the pack jobs (`scripts/pack-ci*.sh`) set it, so a job meant to supply the
pack cannot pass by skipping.

## Builds: sccache

`cargo install sccache --locked`, then `export RUSTC_WRAPPER=sccache` in your shell profile
(not committed: the repo works without it). `sccache --show-stats` shows hits. It does not cache
incremental builds, so set `CARGO_INCREMENTAL=0` where you want hits. CI use is in the workflow
and is changed only by an approved PR (agents do not edit `.github/`).

## Profiling the tick

`scripts/profile_tick.sh hyperfine|samply|flamegraph [criterion filter]` builds the `goods`
bench with line tables and runs it; default filter `tick/45` (45 goods, target 160 ms; the
17 November profile in `reports/tick-profile-2026-11-17.md` has the current spans). Install
`samply`, `flamegraph` with `cargo install`, and `hyperfine` from the package manager. Use
`CETERIS_PACK` for the real pack. Numbers worth quoting come from `scripts/bench_quiet.sh`;
this script is for finding where the time goes and for before/after checks.

## Run notifications

`scripts/notify.sh STATUS [LOG] [LABEL]` posts to ntfy. Set `CETERIS_NTFY_TOPIC` in your own
environment (an unguessable topic name, never committed); without it the script does nothing.
`CETERIS_NTFY_SERVER` overrides `https://ntfy.sh`. In a detached run:

```
log=~/ceteris-logs/run.log
trap 'scripts/notify.sh $? "$log" run-name' EXIT
```

## Source URL drift

`scripts/check_source_urls.sh [MANIFEST ...]` sends a HEAD request for every non-manual entry of
`fetch.toml` and `validation.toml`, compares the advertised size to `bytes`, and re-hashes files up
to `MAX_BYTES` (default 5 MiB). It prints `ok`, `DRIFT` or `FAIL` per file and exits 1 on any
drift or dead URL. Run it monthly; the scheduled job itself lives in `.github/` and is Antonio's (#579).
