# Parser fuzzing (#794)

libFuzzer targets over the harnesses in `crates/ceteris-fuzz`, one per parser of an untrusted
file: `scenario` (scenario TOML), `interventions` (a scenario's edits applied to the fixture
world), `tape` (replay tape) and `manifest` (store manifest). A harness passes when it returns;
a panic is a finding.

The pinned toolchain runs them; `RUSTC_BOOTSTRAP=1` admits cargo-fuzz's `-Z` flags.

```
cargo install --locked cargo-fuzz
mkdir -p fuzz/corpus/scenario && cp scenarios/*.toml fuzz/corpus/scenario/
RUSTC_BOOTSTRAP=1 cargo fuzz run scenario -- -max_total_time=600
```

`cargo test -p ceteris-fuzz` runs the same harnesses on stable over the shipped scenarios, their
truncations and byte flips, and random input; it is part of `cargo test --workspace`. A crash
file from `fuzz/artifacts/` becomes a case in `crates/ceteris-fuzz/tests/harness.rs` in the PR
that fixes it.
