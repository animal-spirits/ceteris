#!/usr/bin/env bash
# The fifty goods on the full data (#206, RFC 0711), after the builder's half:
# 1. tables (minutes): a copy of the pack built again with the ten goods, every table compared with the pack's to the bit, and a copy
#    built with the fifty.
# 2. fit (long): border costs and the cost of distance fitted for the fifty, then the steady state. Every finished trial is kept in OUT,
#    so a run with OUT=<that folder> ONLY="fit run" goes on where the last one stopped.
# 3. run: 24 months with the ten and with the fifty, for the time of a month, and the test of the distance elasticity (H2).
# It asserts nothing and gives no verdict.
#
#   mkdir -p ~/ceteris-logs/goods50; WT=<clean worktree at the commit, with data/cache> PACK=<full pack, calibrated> \
#     nohup caffeinate -imsu bash scripts/goods50.sh > ~/ceteris-logs/goods50/run.log 2>&1 &
#
# ONLY="tables" runs some of: tables fit run. Reads PACK and WT's cache. Writes to a new folder in ~/ceteris-logs and WT's build.
# Downloads, pushes, commits and deletes nothing, changes nothing in PACK, and blesses no golden.
set -uo pipefail
WT=${WT:?path of a clean worktree} PACK=${PACK:?path of the full pack}
OUT=${OUT:-$HOME/ceteris-logs/goods50/$(date +%m%d-%H%M%S)}
mkdir -p "$OUT"
. "$WT/scripts/gate_lib.sh"
wants() { case " ${ONLY:-tables fit run} " in *" $1 "*) ;; *) false ;; esac; }
cd "$WT" || exit 1
[ -z "$(git status --porcelain --untracked-files=no)" ] || stop "uncommitted changes in $WT"
[ -f "$PACK/econ_calib.arrow" ] || stop "$PACK is not calibrated"
say "code $(git log -1 --format='%H %s')"
export RUST_BACKTRACE=1
# the most memory that a step takes, in its log
most=(); [ "$(uname)" != Darwin ] || most=(/usr/bin/time -l)
measured() { local name=$1; shift; step "$name" ${most[@]+"${most[@]}"} "$@"; }
step build cargo build --release -p ceteris-cli --bin ceteris || stop "$(tail -n 5 "$OUT/build.log")"
cp "${CARGO_TARGET_DIR:-target}/release/ceteris" "$OUT/ceteris" || stop "no program"
bin=$OUT/ceteris

# copy FROM TO: a pack without its calibration, which belongs to the goods it was made for
copy() {
  mkdir "$2" || stop "$2 is there already"
  for f in "$1"/*; do
    case ${f##*/} in econ_calib*) ;; *) cp -R "$f" "$2/" ;; esac
  done
}

if wants tables; then
  copy "$PACK" "$OUT/ten"
  copy "$PACK" "$OUT/fifty"
  measured ten "$bin" pack build --econ-only --pack "$OUT/ten" --goods 10
  for f in "$OUT"/ten/*.arrow; do
    cmp -s "$f" "$PACK/${f##*/}" || echo "differs from the pack: ${f##*/}"
  done > "$OUT/ten.differs"
  measured fifty "$bin" pack build --econ-only --pack "$OUT/fifty" --goods 50
fi

if wants fit; then
  if [ ! -f "$OUT/fit/epsilon.json" ]; then
    mkdir -p "$OUT/trials"
    measured fit "$bin" calibrate --pack "$OUT/fifty" --fit-epsilon --fit-cache "$OUT/trials" --out "$OUT/fit"
  fi
  if [ -f "$OUT/fit/epsilon.json" ]; then
    measured calibrate "$bin" calibrate --pack "$OUT/fifty" --epsilon-from "$OUT/fit/epsilon.json" --out "$OUT/calib" \
      && cp "$OUT"/calib/* "$OUT/fifty/"
  fi
fi

if wants run && [ -f "$OUT/fifty/econ_calib.arrow" ]; then
  measured run-ten "$bin" run --pack "$PACK" --ticks 24 --timing --out "$OUT/run-ten"
  measured run-fifty "$bin" run --pack "$OUT/fifty" --ticks 24 --timing --out "$OUT/run-fifty"
  measured export "$bin" export --pack "$OUT/fifty" --out "$OUT/export"
  CETERIS_PACK=$OUT/fifty CETERIS_PACK_EXPORT=$OUT/export CETERIS_PRICE_ANCHOR=off \
    step h2 cargo test --release -p ceteris-cli --test p2_gate h2_distance_elasticity -- --nocapture
fi

[ ! -f "$OUT/ten.differs" ] || { echo "== the ten built again: $(wc -l < "$OUT/ten.differs" | tr -d ' ') tables differ"; cat "$OUT/ten.differs"; }
for s in ten fifty fit calibrate run-ten run-fifty h2; do
  [ ! -f "$OUT/$s.log" ] || { echo "== $s"; grep -v '^ *Compiling' "$OUT/$s.log" | tail -n 25 | cut -c1-300; }
done
for f in "$OUT"/*.exit; do echo "$(basename "$f" .exit) $(cat "$f")"; done
say done
