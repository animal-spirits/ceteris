#!/usr/bin/env bash
# The storage switch's CI-pack job (RFC 0419 D7, #962): calibrate tests/fixtures/pack-ci under
# the rational-expectations storage switch, then run its switch-on test. Its own job because the
# switch needs its own calibration, which the small-pack job's budget does not hold.
# Report-only: the caller decides whether to fail.
set -euo pipefail

logs=${1:?usage: scripts/pack-ci-re.sh LOG_DIR [FIT_CACHE_DIR]}
cache=${2:-}
root=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$logs"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cp -R "$root/tests/fixtures/pack-ci" "$work/pack"
calib_args=(--pack "$work/pack" --out "$work/calib" --no-epsilon-fit --re-storage)
[ -n "$cache" ] && calib_args+=(--fit-cache "$cache")

step() {
  local name=$1; shift
  local start=$SECONDS
  echo "== $name"
  "$@" 2>&1 | tee "$logs/$name.log"
  echo "== $name: $((SECONDS - start)) s" | tee -a "$logs/timings.log"
}

step calibrate-re cargo run --release --bin ceteris -- calibrate "${calib_args[@]}"
cp "$work"/calib/* "$work/pack/"
export CETERIS_PACK_RE="$work/pack"
# a test that finds no pack fails here instead of skipping (#1454)
export CETERIS_REQUIRE_DATA=1
step re-storage cargo test --release -p ceteris-calibrate --test section_switches re_storage -- --nocapture
