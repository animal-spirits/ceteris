#!/usr/bin/env bash
# Kani bounded model checks of the accounting identities (#911): the `verification` modules
# under `#[cfg(kani)]`. Needs Kani: `cargo install --locked kani-verifier && cargo kani setup`.
#   scripts/kani.sh [HARNESS]   every harness, or the one named
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
cargo kani -p ceteris-core ${1:+--harness "$1"}
