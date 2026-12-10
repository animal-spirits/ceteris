#!/usr/bin/env bash
# Small-pack CI job (RFC 0353 D2, ADRs 0371, 0372): calibrate tests/fixtures/pack-ci with the
# fit cache, then run P3 gate items 1 to 3 and the benchmark on it, and outside the PR workflow
# the run's block limits (RFC 0438) and gate item 6 (the tariff experiment against the
# reference, RFC 0434). Report-only: the caller decides whether to fail.
# The epsilon fit is off: hosted runners have no BACI/CEPII cache (#609).
# PART splits the work over two PR jobs, each calibrating on its own: `bench` runs the benchmark
# and the x10 restart, `gate` runs gate items 1 to 3; `all` (the default) runs both.
set -euo pipefail

logs=${1:?usage: scripts/pack-ci.sh LOG_DIR [FIT_CACHE_DIR [all|bench|gate]]}
cache=${2:-}
part=${3:-all}
case $part in all | bench | gate) ;; *) echo "unknown part: $part" >&2; exit 2 ;; esac
root=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$logs"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cp -R "$root/tests/fixtures/pack-ci" "$work/pack"
calib_args=(--pack "$work/pack" --out "$work/calib" --no-epsilon-fit)
[ -n "$cache" ] && calib_args+=(--fit-cache "$cache")

step() {
  local name=$1; shift
  local start=$SECONDS
  echo "== $name"
  "$@" 2>&1 | tee "$logs/$name.log"
  echo "== $name: $((SECONDS - start)) s" | tee -a "$logs/timings.log"
}

step calibrate cargo run --release --bin ceteris -- calibrate "${calib_args[@]}"
cp "$work"/calib/* "$work/pack/"
export CETERIS_PACK="$work/pack"
if [ "$part" != bench ]; then
  step p3-gate cargo test --release -p ceteris-calibrate --test p3_gate_ci -- --nocapture
fi
if [ "$part" = gate ]; then exit 0; fi
# border x10 is reported on the full pack only: on this pack it ends in the ledger overflow of
# #975, and since the wage floor it takes longer than the job's timeout to get there (#1009);
# x10_overflow_diagnosis names full-pack provinces (#942); ADR 0207's openness criterion is the
# full pack's: here the rest of the world cannot export, so goods 2 and 1 cannot reach ICIO's
# import shares at any nu or theta (#1009); benchmark_cases_are_reported still prints them
step benchmark cargo test --release -p ceteris-calibrate --test benchmark -- --include-ignored \
  --skip border_x10_is_reported --skip x10_overflow_diagnosis \
  --skip openness_within_1_5_of_icio --nocapture
step x10-restart cargo test --release -p ceteris-calibrate --test x10_restart -- --nocapture
# RFC 0438: member 3's blocks stable at its draws, the run measuring its own limits; about 14
# minutes on 4 threads, which with ADR 0598's segment check (calibration 1,025 s to 1,273 s on
# 4 threads, #1053) the PR workflow's job does not hold: nightly and local like gate item 6
if [ "${GITHUB_WORKFLOW:-}" != pack-ci ]; then
  step run-limits cargo test --release -p ceteris-calibrate --test run_limits -- --nocapture
fi
# gate item 6 takes about 7 minutes on 4 threads; the PR workflow's job already runs near its 45-minute limit,
# so it runs in the nightly and locally
if [ "${GITHUB_WORKFLOW:-}" != pack-ci ]; then
  step p3-reference cargo test --release -p ceteris-calibrate --test p3_reference_ci -- --nocapture
fi
# RFC 0435's fit takes about 5 minutes on 4 threads; report-only, nightly and local like gate item 6
if [ "${GITHUB_WORKFLOW:-}" != pack-ci ]; then
  step short-run cargo test --release -p ceteris-calibrate --test short_run_ci -- --nocapture
fi
