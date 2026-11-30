#!/usr/bin/env bash
# Flagship rerun against the RFC 0350 bands (reports/flagship-plan-2026-11-17.md): refresh the
# econ tables, refit and calibrate, export, H2, benchmark, then score F1 to F3 and G1 to G3.
# Works on macOS (caffeinate) and Linux. Starts detached; logs under ~/ceteris-logs/flagship/.
#   scripts/flagship.sh [PACK_DIR]     start (default data/packs/2000; the pack is not modified)
#   scripts/flagship.sh status         latest run's state and result
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"
root=$PWD
logs=$HOME/ceteris-logs/flagship

if [ "${1:-}" = status ]; then
  run=$(ls -td "$logs"/run-* 2>/dev/null | head -1 || true)
  [ -n "$run" ] || { echo "no flagship run yet"; exit 2; }
  echo "$run"
  if [ -f "$run/exit" ]; then echo "exit $(cat "$run/exit")"; else echo "running (or killed)"; fi
  if [ -f "$run/result.md" ]; then cat "$run/result.md"; else tail -n 5 "$run/run.log"; fi
  exit 0
fi

if [ "${1:-}" != --detached ]; then
  src=$(cd "${1:-data/packs/2000}" && pwd)
  [ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "dirty tree: commit or stash first" >&2; exit 2; }
  [ -z "$(find data/cache -type l 2>/dev/null)" ] || { echo "symlinks in data/cache" >&2; exit 2; }
  run=$logs/run-$(date -u +%Y%m%dT%H%M%SZ)
  mkdir -p "$run"
  # macOS: caffeinate keeps the Mac awake; Linux: setsid detaches from the terminal
  wrap=(nohup)
  command -v setsid >/dev/null && wrap=(setsid nohup)
  command -v caffeinate >/dev/null && wrap=(nohup caffeinate -imsu)
  "${wrap[@]}" "$root/scripts/flagship.sh" --detached "$src" "$run" > "$run/run.log" 2>&1 < /dev/null &
  echo "started: $run"
  echo "progress: tail -f $run/run.log"
  echo "result:   scripts/flagship.sh status"
  exit 0
fi

src=$2 run=$3
trap 'echo $? > "$run/exit"; [ -x scripts/notify.sh ] && scripts/notify.sh "$(cat "$run/exit")" "$run/run.log" flagship' EXIT
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"

step() {
  local name=$1 start=$SECONDS
  shift
  echo "== $name $(date -u +%H:%M:%SZ)"
  local rc=0
  "$@" > "$run/$name.log" 2>&1 || rc=$?
  echo "== $name: exit $rc, $((SECONDS - start)) s"
  return $rc
}

echo "commit $(git rev-parse HEAD) tree $(git rev-parse 'HEAD^{tree}')"
echo "host $(uname -sm), $(getconf _NPROCESSORS_ONLN) cores"
sha() { if command -v sha256sum >/dev/null; then sha256sum; else shasum -a 256; fi; }
echo "source pack $src: $(find "$src" -type f -print0 | sort -z | xargs -0 cat | sha | cut -d' ' -f1)"

cargo build --release --bin ceteris
bin=$root/target/release/ceteris
step fetch "$bin" pack fetch

pack=$run/pack
cp -R "$src" "$pack"
# the econ tables follow the code at this commit; the geo tables are kept
step econ "$bin" pack build --econ-only --pack "$pack"

cache=$HOME/ceteris-fit-cache/$(git rev-parse 'HEAD^{tree}')
mkdir -p "$cache"
step calibrate "$bin" calibrate --pack "$pack" --fit-cache "$cache" --out "$run/calib"
cp "$run"/calib/* "$pack/"

export CETERIS_PACK=$pack CETERIS_PACK_EXPORT=$run/export CETERIS_PRICE_ANCHOR=off
step export "$bin" export --pack "$pack" --out "$CETERIS_PACK_EXPORT"
# test failures are expected (the RFC 0370 pins fail when Brexit enters its band); the score decides
step h2 cargo test --release -p ceteris-cli --test p2_gate h2_distance_elasticity -- --nocapture || true
step benchmark cargo test --release -p ceteris-calibrate --test benchmark -- \
  --include-ignored --nocapture || true

scripts/flagship_score.sh "$run" | tee "$run/result.md"
