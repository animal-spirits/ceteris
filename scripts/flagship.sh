#!/usr/bin/env bash
# Flagship rerun against the RFC 0350 bands (reports/flagship-plan-2026-11-17.md): refresh the
# econ tables, refit and calibrate, export, H2, benchmark, radius, the US-China envelope, then
# score the spec 15.7 hard gates (scripts/flagship_score.sh).
# Works on macOS (caffeinate) and Linux. Verifies the sources in the foreground, then runs
# detached; logs under ~/ceteris-logs/flagship/.
#   scripts/flagship.sh [PACK_DIR]     start (default data/packs/2000; the pack is not modified);
#                                      GOODS=50 gives its copy the fifty goods of RFC 0711
#   scripts/flagship.sh status         latest run's state and result
#   scripts/flagship.sh rescore [RUN]  export, H2, benchmark and score again on a finished run's
#                                      calibrated pack at the checked-out commit (default: latest run);
#                                      stops before touching the run if its calibration format is
#                                      not the checkout's, or if the run never installed a
#                                      calibration of its own (its fit or calibrate failed: the
#                                      pack would hold the source pack's tables, #1426)
#   scripts/flagship.sh resume [RUN]   the steady state onward from the run's saved epsilon fit, at
#                                      the checked-out commit: after a refusal of the fitted theta_2
#                                      (set GOOD2_THETA_FITTED to it first) or a failure past the fit
# The epsilon fit (hours) and the steady state are two steps: the fit is saved in RUN/fit before
# the steady state is solved, so nothing after it costs a second fit.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"
root=$PWD
logs=$HOME/ceteris-logs/flagship
sha() { if command -v sha256sum >/dev/null; then sha256sum "$@"; else shasum -a 256 "$@"; fi; }

if [ "${1:-}" = status ]; then
  run=$(ls -td "$logs"/run-* 2>/dev/null | head -1 || true)
  [ -n "$run" ] || { echo "no flagship run yet"; exit 2; }
  echo "$run"
  if [ -f "$run/exit" ]; then echo "exit $(cat "$run/exit")"; else echo "running (or killed)"; fi
  if [ -f "$run/result.md" ]; then cat "$run/result.md"; else tail -n 5 "$run/run.log"; fi
  exit 0
fi

if [ "${1:-}" != --detached ]; then
  [ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "dirty tree: commit or stash first" >&2; exit 2; }
  [ -z "$(find data/cache -type l 2>/dev/null)" ] || { echo "symlinks in data/cache" >&2; exit 2; }
  if [ "${1:-}" = rescore ] || [ "${1:-}" = resume ]; then
    mode=$1
    run=${2:-$(ls -td "$logs"/run-* 2>/dev/null | head -1 || true)}
    [ -n "$run" ] && [ -d "$run/pack" ] && [ -f "$run/exit" ] || { echo "no finished run to $mode" >&2; exit 2; }
    [ "$mode" = rescore ] || [ -f "$run/fit/epsilon.json" ] || { echo "no saved fit in $run/fit" >&2; exit 2; }
    run=$(cd "$run" && pwd) src=$run/pack
    # rescore reuses the run's calibration, so it must be at this checkout's format; checked
    # before the rotation below, which would otherwise leave a VOID result.md in place of the
    # report (#1191). The format is the `"format"` of econ_calib.arrow's calibration metadata.
    if [ "$mode" = rescore ]; then
      want=$(sed -n 's/^pub const FORMAT: &str = "\([0-9]*\)";$/\1/p' crates/ceteris-econ-io/src/calibration.rs)
      have=$(LC_ALL=C grep -aoE '"format": "[0-9]+"' "$src/econ_calib.arrow" 2>/dev/null \
        | sed 's/.*"\([0-9]*\)"$/\1/' | sort -u || true)
      [ -n "$want" ] || { echo "cannot read this checkout's calibration format" >&2; exit 2; }
      [ -n "$have" ] && [ "$(printf '%s\n' "$have" | wc -l)" -eq 1 ] || {
        echo "cannot read the calibration format of $src/econ_calib.arrow" >&2
        exit 2
      }
      [ "$have" = "$want" ] || {
        echo "$src is calibrated at format $have; this checkout reads format $want." >&2
        echo "Recalibrate at this commit (scripts/flagship.sh resume $run) or check out a commit at format $have." >&2
        exit 2
      }
      # the run's calibrate wrote calib/ and copied it into the pack; a run that stopped before
      # that holds the tables it was copied with, which a score would report as its own (#1426).
      # The pack's calibration tables must be exactly the installed ones: a table the calibration
      # left out (cleared distance tables) must be absent too (#1429).
      present=$(cd "$src" && ls econ_calib*.arrow 2>/dev/null | sort || true)
      if [ "$(wc -l 2>/dev/null < "$run/calibrated" || echo 0)" -gt 1 ]; then
        # written after the install: the commit, then the digest of every table it installed
        listed=$(tail -n +2 "$run/calibrated" | sed 's/^[0-9a-f]* [ *]//' | sort)
        installed=yes
        [ -n "$listed" ] && [ "$listed" = "$present" ] || installed=no
        (cd "$src" && sha -c --status <(tail -n +2 "$run/calibrated")) || installed=no
      else
        # a run before #1429: calib/ written in place, no digests
        installed=$([ -n "$(ls -A "$run/calib" 2>/dev/null)" ] && echo yes || echo no)
        [ "$(cd "$run/calib" 2>/dev/null && ls econ_calib*.arrow | sort)" = "$present" ] || installed=no
        for f in "$run"/calib/*; do
          [ "$installed" = yes ] || break
          cmp -s "$f" "$src/$(basename "$f")" || installed=no
        done
      fi
      [ "$installed" = yes ] || {
        echo "$run installed no calibration of its own (exit $(cat "$run/exit")): its pack holds the tables it was copied with." >&2
        echo "Calibrate it first (scripts/flagship.sh resume $run)." >&2
        exit 2
      }
    fi
    stamp=$(date -u +%Y%m%dT%H%M%SZ)
    for f in run.log econ.log calibrate.log export.log h2.log benchmark.log radius.log envelope.log result.md exit; do
      [ -f "$run/$f" ] && mv "$run/$f" "$run/$f.$stamp"
    done
  else
    mode=full
    # -P: a symlinked pack (data/packs/2000 -> another checkout) is copied, not linked (#893)
    src=$(cd "${1:-data/packs/2000}" && pwd -P)
    # in the foreground, so a missing or changed source stops here and not after the detach
    [ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
    cargo build -q --release --bin ceteris
    echo "checking every source file against its pin (downloads what is missing)"
    "$root/target/release/ceteris" pack fetch || {
      echo "pack fetch failed: fix the files named above, then run again" >&2
      exit 2
    }
    run=$logs/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir -p "$run"
  fi
  # macOS: caffeinate keeps the Mac awake; Linux: setsid detaches from the terminal
  wrap=(nohup)
  command -v setsid >/dev/null && wrap=(setsid nohup)
  command -v caffeinate >/dev/null && wrap=(nohup caffeinate -imsu)
  "${wrap[@]}" "$root/scripts/flagship.sh" --detached "$mode" "$src" "$run" > "$run/run.log" 2>&1 < /dev/null &
  echo "started: $run"
  echo "progress: tail -f $run/run.log"
  echo "result:   scripts/flagship.sh status"
  exit 0
fi

mode=$2 src=$3 run=$4
trap 'echo $? > "$run/exit"; [ -x scripts/notify.sh ] && scripts/notify.sh "$(cat "$run/exit")" "$run/run.log" flagship' EXIT
# a killed run records 143 or 130, not the last command's 0 (#893)
trap 'exit 143' TERM
trap 'exit 130' INT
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
echo "source pack $src: $(find "$src" -type f -print0 | sort -z | xargs -0 cat | sha | cut -d' ' -f1)"

cargo build --release --bin ceteris
bin=$root/target/release/ceteris
pack=$run/pack
if [ "$mode" = full ]; then
  cp -R "$src" "$pack"
  [ ! -L "$pack" ] || { echo "$pack is a symlink: the run would write into $src" >&2; exit 2; }
  # the econ tables follow the code at this commit; the geo tables are kept
  step econ "$bin" pack build --econ-only --pack "$pack" ${GOODS:+--goods "$GOODS"}
  cache=$HOME/ceteris-fit-cache/$(git rev-parse 'HEAD^{tree}')
  mkdir -p "$cache"
  # FLAGSHIP_SEED_CACHE=DIR starts an empty cache from an earlier revision's trials, for changes
  # known to leave every completed trial bit for bit the same: the trial key covers the inputs,
  # targets and limits, not the code (fit_cache.rs)
  if [ -n "${FLAGSHIP_SEED_CACHE:-}" ] && [ -z "$(ls -A "$cache")" ]; then
    cp -R "$FLAGSHIP_SEED_CACHE"/. "$cache"/
    echo "fit cache seeded from $FLAGSHIP_SEED_CACHE: $(ls "$cache" | wc -l) trials"
  fi
  # preflight checks first, then the fit, saved as fit/epsilon.json
  step fit "$bin" calibrate --pack "$pack" --fit-epsilon --fit-cache "$cache" --out "$run/fit"
fi
if [ "$mode" != rescore ]; then
  # a resume that stops before the copy below leaves no calibration a rescore would take as its own
  rm -rf "$run/calib" "$run/calib.part" "$run/calibrated"
  [ "$mode" = full ] || step econ "$bin" pack build --econ-only --pack "$pack"
  # refuses at once when the fitted theta_2 is not GOOD2_THETA_FITTED (then: set it, resume);
  # written aside so a calibrate that stops partway leaves no calib/ (#1429)
  step calibrate "$bin" calibrate --pack "$pack" --epsilon-from "$run/fit/epsilon.json" --out "$run/calib.part"
  mv "$run/calib.part" "$run/calib"
  # the pack's calibration tables become exactly the run's: one it left out goes (#1429)
  find "$pack" -maxdepth 1 -name 'econ_calib*.arrow' -exec rm -f {} +
  cp "$run"/calib/* "$pack/"
  # written last, so its presence marks a complete install; binds the commit to the tables
  { git rev-parse HEAD; (cd "$pack" && sha econ_calib*.arrow); } > "$run/calibrated.part"
  mv "$run/calibrated.part" "$run/calibrated"
elif [ -f "$run/calibrated" ]; then
  echo "rescore of $run: calibrated at commit $(head -1 "$run/calibrated")"
else
  echo "rescore of $run: calibrated before runs recorded the commit; the first run's $(head -1 "$(ls "$run"/run.log.* | head -1)")"
fi
rm -rf "$run/export"

export CETERIS_PACK=$pack CETERIS_PACK_EXPORT=$run/export CETERIS_PRICE_ANCHOR=off
step export "$bin" export --pack "$pack" --out "$CETERIS_PACK_EXPORT"
# a failing test does not stop the run (a Brexit case outside its band fails, the x10 case may
# panic); the score decides
step h2 cargo test --release -p ceteris-cli --test p2_gate h2_distance_elasticity -- --nocapture || true
step benchmark cargo test --release -p ceteris-calibrate --test benchmark -- \
  --include-ignored --nocapture || true
# #776: the tick map's stability radius at the calibrated state, reported beside the gates
step radius cargo test --release -p ceteris-calibrate --test stability_radius \
  stability_radius_of_the_switch_set -- --ignored --nocapture || true
# #896: the US-China welfare envelope (terms of trade by partner, tariff revenue), kept in the run
step envelope cargo test --release -p ceteris-calibrate --test us_china_envelope -- \
  --ignored --nocapture || true

scripts/flagship_score.sh "$run" | tee "$run/result.md"
