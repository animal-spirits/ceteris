#!/usr/bin/env bash
# Small-pack CI job (RFC 0353 D2, ADRs 0371, 0372): calibrate tests/fixtures/pack-ci with the
# fit cache, then run P3 gate items 1 to 3, the benchmark, the run's block limits (RFC 0438) and
# gate item 6 (the tariff experiment against the reference, RFC 0434). Every step runs and a failed
# one fails the job at the end. On a pull request only the moments that this pack predicts for the
# full pack and its goldens do; the rest is reported (RFC 0353 D3, ADR 0372, #1237).
# The epsilon fit is off: hosted runners have no BACI/CEPII cache (#609).
# PART splits the work over jobs, each calibrating on its own: `gate` runs gate items 1 to 3,
# `bench` the benchmark, the x10 restart and the sector matrices, `reference` the run limits,
# gate item 6 and the border refit; `all` (the default) runs every part. `golden` is the
# calibration and the hashes alone, for other platforms (#1464). The PR workflow runs
# `gate` and `bench`, the nightly all three parts as three jobs (#1055). The short-run fit, 51
# minutes in a job that takes two hours with it, runs in the nightly's `gate`, which has the room
# (#1834).
set -euo pipefail

logs=${1:?usage: scripts/pack-ci.sh LOG_DIR [FIT_CACHE_DIR [all|gate|bench|reference|golden]]}
cache=${2:-}
part=${3:-all}
case $part in all | gate | bench | reference | golden) ;; *) echo "unknown part: $part" >&2; exit 2 ;; esac
root=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$logs"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cp -R "$root/tests/fixtures/pack-ci" "$work/pack"
calib_args=(--pack "$work/pack" --out "$work/calib" --no-epsilon-fit)
[ -n "$cache" ] && calib_args+=(--fit-cache "$cache")

step() {
  local name=$1; shift
  local start=$SECONDS rc=0
  echo "== $name"
  "$@" 2>&1 | tee "$logs/$name.log" || rc=$?
  echo "== $name: $((SECONDS - start)) s, exit $rc" | tee -a "$logs/timings.log"
  return "$rc"
}
failed=()
check() { step "$@" || failed+=("$1"); }
report() {
  if [ "${GITHUB_WORKFLOW:-}" = pack-ci ]; then
    step "$@" || echo "::warning::$1 failed; reported only (ADR 0372)"
  else
    check "$@"
  fi
}

step calibrate cargo run --release --bin ceteris -- calibrate "${calib_args[@]}"
cp "$work"/calib/* "$work/pack/"
export CETERIS_PACK="$work/pack"
# a test that finds no pack fails here instead of skipping (#1454)
export CETERIS_REQUIRE_DATA=1
runs() { [ "$part" = all ] || [ "$part" = "$1" ]; }
if runs gate; then
  # one test at a time: the three items share one load, so a draw's block limits measured by
  # item 3 (which runs first, by name) are read by items 1 and 2, not measured again (#1121)
  report p3-gate cargo test --release -p ceteris-calibrate --test p3_gate_ci -- --nocapture \
    --test-threads=1
fi
if [ "$part" = all ] || { [ "$part" = gate ] && [ "${GITHUB_WORKFLOW:-}" = nightly ]; }; then
  report short-run cargo test --release -p ceteris-calibrate --test short_run_ci -- --nocapture
fi
if runs bench; then
  check moments cargo test --release -p ceteris-calibrate --test benchmark -- --include-ignored \
    --exact moments_validated_on_the_ci_pack_hold --nocapture
  # border x10 is reported on the full pack only: on this pack it ends in the ledger overflow of
  # #975, and since the wage floor it takes longer than the job's timeout to get there (#1009);
  # x10_overflow_diagnosis names full-pack provinces (#942); ADR 0207's openness criterion is
  # not gated here: whether CI gates it on this pack is RFC 0353 D3's rule (B, ADR 0372). The
  # rest of the world does export (it ships 56 and 69 percent of cross-border value in groups
  # [2] and [1]); goods 2 and 1 fell short of ICIO's import shares because its home share target
  # was the mean of its members' shares, which counts trade among them as foreign (#1009, #1383;
  # RFC 0490 D2 makes it the consolidated ICIO share from the next cut of this pack);
  # benchmark_cases_are_reported still prints them
  report benchmark cargo test --release -p ceteris-calibrate --test benchmark -- --include-ignored \
    --skip border_x10 --skip x10_overflow_diagnosis \
    --skip openness_within_1_5_of_icio --skip moments_validated_on_the_ci_pack_hold --nocapture
  report x10-restart cargo test --release -p ceteris-calibrate --test x10_restart -- --nocapture
  # P5a gate item 1 (RFC 0453): every state's matrices close every tick, release and P5a sections
  report sfc cargo test --release -p ceteris-calibrate --test sfc_ci -- --nocapture
  # a run without a shock swings less than the record (RFC 0648, ADR 1150), half a minute
  report calm-run cargo test --release -p ceteris-calibrate --test swings_report -- --nocapture
  # every finished section at once, two worlds for 40 years within limits (RFC 0698)
  check every-part cargo test --release -p ceteris-calibrate --test growth_report -- --exact \
    every_part_together --nocapture
  # basic food and energy reach people first in a shortage, and a calm run keeps its bits (RFC 0720), a minute
  check essentials cargo test --release -p ceteris-calibrate --test essentials_ci -- --nocapture
  # what diseases as deadly as the pandemics since 1918 cost (RFC 0697), two and a half minutes
  report pandemics cargo test --release -p ceteris-calibrate --test pandemics -- --nocapture
fi
# small-pack goldens (RFC 0353 item 3): the state hashes of a run from the calibrated steady
# state, their own set, moved only by a reviewed re-bless; after the rest of `bench`, so a move
# skips no other step
if runs bench || [ "$part" = golden ]; then
  check golden cargo test --release -p ceteris-calibrate --test pack_ci_golden -- --nocapture
fi
# The PR workflow's jobs do not hold this part: RFC 0438's run limits (member 3's blocks stable
# at its draws, the run measuring its own limits) take about 14 minutes on 4 threads on top of
# ADR 0598's segment check (calibration 1,025 s to 1,273 s on 4 threads, #1053), gate item 6
# about 44 minutes on the runners (2026-12-25); it runs nightly and locally
if runs reference; then
  report run-limits cargo test --release -p ceteris-calibrate --test run_limits -- --nocapture
  report p3-reference cargo test --release -p ceteris-compare --test p3_reference_ci -- --nocapture
  # RFC 0490 D1: the pack's own border fit at the full pack's distance cost (--refit-border),
  # about 2 minutes; reads the fixture, not the calibrated pack
  report refit-border cargo test --release -p ceteris-calibrate --test refit_border_ci -- \
    --include-ignored --nocapture
  # Z14's bullwhip measure, report-only until C4 is graded on it (#1169), about 3 minutes
  report bullwhip cargo test --release -p ceteris-calibrate --test bullwhip_ci -- --nocapture
  # dearer borders with currencies, central banks and banks on (#1904), about 3 minutes
  report dear-borders cargo test --release -p ceteris-calibrate --test dear_borders -- --nocapture
  # more inflation for good leaves output alone (#2060), about 2 minutes
  report neutral-money cargo test --release -p ceteris-calibrate --test neutral_money -- --nocapture
  # RFC 0373's switch-on tests, which law 9a relies on (#1454); the RE and iceberg ones need
  # packs calibrated under their switches (scripts/pack-ci-re.sh, scripts/pack-ci-iceberg.sh)
  report section-switches cargo test --release -p ceteris-calibrate --test section_switches -- \
    --skip re_storage --skip iceberg_paths --nocapture
  # the least-iceberg legs' own calibration and switch-on test; the pack above, on freight legs, is
  # the one that has to refuse the switch (#1559)
  report iceberg-paths "$root/scripts/pack-ci-iceberg.sh" "$logs" "$cache"
fi
if [ ${#failed[@]} -gt 0 ]; then
  echo "failed: ${failed[*]}" >&2
  exit 1
fi
