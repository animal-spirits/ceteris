#!/usr/bin/env bash
# RFC 0353 D3 validation campaign (#588): the full pack and the small pack (tests/fixtures/pack-ci)
# on the same six settings, then scripts/pack_validation_compare.py fills in the D3 table.
# Settings: price anchor off, e1 and e3 at the fitted distance cost and border nu; border nu at its
# default (P_NU, --no-border-fit); storage on (P_ST); epsilon off (ADR 0272, --no-epsilon-fit).
# Both packs take the flagship run's epsilon, ln d_0 and s_c, so they share one distance cost. The
# full pack takes the fit's nu too, its own; the small pack fits nu to its own ICIO shares at that
# distance cost (--refit-border; RFC 0490 D1, ADR 0736), since nu is a per-pack fit (ADR 0092).
# Each setting gets the flagship's export, H2 and benchmark, scored by flagship_score.sh.
# Needs a finished flagship run and the data cache (BACI, CEPII), so it runs owner-side.
#   scripts/pack_validation.sh RUN OUT    start, detached (RUN: ~/ceteris-logs/flagship/run-STAMP)
#   scripts/pack_validation.sh status OUT progress, then the D3 table when done
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"
root=$PWD
settings=(off e1 e3 nu st eps0)

if [ "${1:-}" = status ]; then
  out=${2:?usage: pack_validation.sh status OUT}
  if [ -f "$out/exit" ]; then echo "exit $(cat "$out/exit")"; else echo "running (or killed)"; fi
  if [ -f "$out/d3.md" ]; then cat "$out/d3.md"; else tail -n 5 "$out/run.log"; fi
  exit 0
fi

if [ "${1:-}" != --detached ]; then
  run=$(cd "${1:?usage: pack_validation.sh RUN OUT}" && pwd)
  out=${2:?usage: pack_validation.sh RUN OUT}
  [ -f "$run/fit/epsilon.json" ] && [ -d "$run/pack" ] || { echo "$run has no fit/epsilon.json and pack" >&2; exit 2; }
  [ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "dirty tree: commit or stash first" >&2; exit 2; }
  [ ! -e "$out" ] || { echo "$out exists" >&2; exit 2; }
  mkdir -p "$out"
  out=$(cd "$out" && pwd)
  wrap=(nohup)
  command -v setsid >/dev/null && wrap=(setsid nohup)
  command -v caffeinate >/dev/null && wrap=(nohup caffeinate -imsu)
  "${wrap[@]}" "$root/scripts/pack_validation.sh" --detached "$run" "$out" > "$out/run.log" 2>&1 < /dev/null &
  echo "started: $out"
  echo "progress: tail -f $out/run.log"
  exit 0
fi

run=$2 out=$3
trap 'echo $? > "$out/exit"; [ -x scripts/notify.sh ] && scripts/notify.sh "$(cat "$out/exit")" "$out/run.log" pack-validation' EXIT
trap 'exit 143' TERM
trap 'exit 130' INT
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"

step() {
  local log=$1 start=$SECONDS
  shift
  echo "== $log $(date -u +%H:%M:%SZ)"
  local rc=0
  "$@" > "$log" 2>&1 || rc=$?
  echo "== $log: exit $rc, $((SECONDS - start)) s"
  return $rc
}

echo "commit $(git rev-parse HEAD), flagship run $run"
echo "host $(uname -sm), $(getconf _NPROCESSORS_ONLN) cores"
cargo build --release --bin ceteris
bin=$root/target/release/ceteris
fit=$run/fit/epsilon.json

# the calibration each setting reads
calibration() {
  case $1 in
    off | e1 | e3) echo fit ;;
    *) echo "$1" ;;
  esac
}
# the calibration arguments of calibration $1 on pack kind $2, into the array args; the small
# pack refits nu wherever it reads the flagship fit (RFC 0490 D1)
calib_args() {
  local refit=()
  if [ "$2" = small ]; then refit=(--refit-border); fi
  case $1 in
    fit) args=(--epsilon-from "$fit" ${refit[@]+"${refit[@]}"}) ;;
    nu) args=(--no-border-fit) ;;
    st) args=(--storage --epsilon-from "$fit" ${refit[@]+"${refit[@]}"}) ;;
    eps0) args=(--no-epsilon-fit) ;;
  esac
}

for kind in full small; do
  case $kind in
    # -P: copy the run's pack itself, never a link to it, so no step writes into the run (#893)
    full) src=$(cd "$run/pack" && pwd -P) ;;
    small) src=$root/tests/fixtures/pack-ci ;;
  esac
  for c in fit nu st eps0; do
    pack=$out/packs/$kind-$c
    mkdir -p "$out/packs"
    cp -R "$src" "$pack"
    [ ! -L "$pack" ] || { echo "$pack is a symlink: the campaign would write into $src" >&2; exit 2; }
    calib_args "$c" "$kind"
    step "$out/packs/$kind-$c.calibrate.log" "$bin" calibrate --pack "$pack" "${args[@]}" \
      --out "$pack.calib"
    # a calibration without distance writes no distance tables: the run's own would stay in the
    # copied pack and bring the distance cost back
    rm -f "$pack/econ_calib_distance.arrow" "$pack/econ_calib_distance_class.arrow"
    cp "$pack.calib"/* "$pack/"
  done
  for s in "${settings[@]}"; do
    dir=$out/$kind-$s
    mkdir -p "$dir"
    pack=$out/packs/$kind-$(calibration "$s")
    anchor=off
    case $s in e1 | e3) anchor=$s ;; esac
    storage=()
    if [ "$s" = st ]; then storage=(--storage); fi
    export CETERIS_PACK=$pack CETERIS_PACK_EXPORT=$dir/export CETERIS_PRICE_ANCHOR=$anchor
    step "$dir/export.log" "$bin" export --pack "$pack" ${storage[@]+"${storage[@]}"} --out "$CETERIS_PACK_EXPORT"
    # a failing test does not stop the campaign: a moment outside its band fails its test, and
    # the score reads what was printed
    step "$dir/h2.log" cargo test --release -p ceteris-cli --test p2_gate h2_distance_elasticity \
      -- --nocapture || true
    # x10_overflow_diagnosis names full-pack provinces
    skip=()
    if [ "$kind" = small ]; then skip=(--skip x10_overflow_diagnosis); fi
    step "$dir/benchmark.log" cargo test --release -p ceteris-calibrate --test benchmark -- \
      --include-ignored ${skip[@]+"${skip[@]}"} --nocapture || true
    scripts/flagship_score.sh "$dir" > "$dir/result.md"
    rm -rf "$CETERIS_PACK_EXPORT"
  done
done

python3 scripts/pack_validation_compare.py "$out" | tee "$out/d3.md"
