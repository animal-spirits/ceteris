#!/usr/bin/env bash
# What each country buys at home against ICIO 2000, and who gains from the US-China tariffs of 2018, on a calibrated full pack (#2042).
# Reads only, but for cargo's build. About 15 minutes.
#
#   PACK=<calibrated pack> [OLD=<folder of an older flagship run>] bash scripts/trade_report.sh
set -euo pipefail
cd "$(dirname "$0")/.."
[ -f "${PACK:?path of the calibrated pack}/econ_calib.arrow" ] || { echo "$PACK is not calibrated" >&2; exit 1; }
export CETERIS_PACK=$PACK CETERIS_REQUIRE_DATA=1
echo "code $(git rev-parse HEAD)"
# the same case in the runs of the gates, old and new
for run in ${OLD:+"$OLD"} "$(dirname "$PACK")"; do
  echo "== $run"
  grep -hE '^US-China 2018|^border x10' "$run"/*.log | sort -u || echo "no such lines"
done
cargo test -p ceteris-calibrate --release --test trade_report -- --ignored --nocapture --test-threads 1 2>&1 | grep -E '^(home|gains|test|error)|panicked'
