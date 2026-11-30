#!/usr/bin/env bash
# cargo-deny (advisories, bans, licences, sources) on both workspaces with the root deny.toml
# (#794). Advisories read the RustSec database, so a new advisory can fail an unchanged tree.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cargo deny --manifest-path "$root/Cargo.toml" --config "$root/deny.toml" check "$@"
cargo deny --manifest-path "$root/app/Cargo.toml" --config "$root/deny.toml" check "$@"
cargo deny --manifest-path "$root/fuzz/Cargo.toml" --config "$root/deny.toml" check "$@"
