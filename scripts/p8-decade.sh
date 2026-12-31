#!/usr/bin/env bash
# The decade after 2000 against the record, the first line of P8's gate (RFCs 0695 and 0696), and the back-test of how poorer countries
# catch up (RFC 0691), on the full pack.
#  1. A clone of PACK gets the table econ_catch_up, if it has none. Each other table must stay the same, byte for byte.
#  2. The back-test on the Penn World Table.
#  3. Two runs from 2000 to 2010, and their growth, sectors and emissions beside the record: the gate reads the first, whose numbers
#     come from years up to 2000 alone. The second has the model's own.
#
#   mkdir -p ~/ceteris-logs/p8-decade; WT=<clean worktree at the commit, with the files of the pack in data/cache> PACK=<full pack, calibrated> \
#     nohup caffeinate -imsu bash scripts/p8-decade.sh > ~/ceteris-logs/p8-decade/run.log 2>&1 &
#
# Under an hour (an estimate). Reads PACK and writes to a new folder in ~/ceteris-logs/p8-decade and to WT's build. Pushes, commits,
# deletes and downloads nothing. The verdict on the gate is the owner's; this only prints which lines are within their limits.
set -uo pipefail
WT=${WT:?path of a clean worktree} PACK=${PACK:?path of the full pack}
OUT=${OUT:-$HOME/ceteris-logs/p8-decade/$(date +%m%d-%H%M%S)}
CACHE=$WT/data/cache
say() { echo "$(date -u +%H:%M:%SZ) $1"; }
stop() { say "stopped: $1"; exit 1; }
# step NAME COMMAND...: the command with its log and its minutes
step() {
  local name=$1 start=$SECONDS rc; shift
  "$@" > "$OUT/$name.log" 2>&1; rc=$?
  say "$name exit $rc after $(((SECONDS - start) / 60)) min"
  return "$rc"
}

mkdir -p "$OUT" && cd "$WT" || exit 1
for f in "$PACK/econ_calib.arrow" "$PACK/econ_emissions.arrow" "$CACHE/pwt110.xlsx" "$CACHE/wdi_NV.AGR.TOTL.ZS.zip"; do
  [ -f "$f" ] || stop "no $f"
done
[ -z "$(git status --porcelain --untracked-files=no)" ] || stop "uncommitted changes in $WT"
say "code $(git log -1 --format='%H %s')"

# 1. the table of catching up
if [ ! -f "$PACK/econ_catch_up.arrow" ]; then
  NEW=$OUT/pack
  cp -Rc "$PACK" "$NEW" || stop "cannot clone the pack"
  step tables cargo run --release --bin ceteris -- pack build --econ-only --pack "$NEW" \
    || { tail -n 20 "$OUT/tables.log" | cut -c1-300; stop "the tables do not build"; }
  ODD=$(for f in "$PACK"/*.arrow; do cmp -s "$f" "$NEW/$(basename "$f")" || basename "$f"; done | tr '\n' ' ')
  [ -z "$ODD" ] || stop "other tables changed: $ODD"
  [ -f "$NEW/econ_catch_up.arrow" ] || stop "no econ_catch_up was made"
  PACK=$NEW
fi

# 2. the back-test, 3. the decade
export RUST_BACKTRACE=1 CETERIS_REQUIRE_DATA=1 CETERIS_PACK=$PACK CETERIS_FILES=$CACHE CETERIS_PWT=$CACHE/pwt110.xlsx
step catch-up cargo test --release -p ceteris-pack --test catch_up_backtest -- --ignored --nocapture
step decade cargo test --release -p ceteris-calibrate --test decade_report -- --ignored --nocapture
for name in catch-up decade; do
  echo "--- $name"
  grep -vE '^ *(Compiling|Finished|Running|Downloaded|Downloading) ' "$OUT/$name.log" | tail -n 160 | cut -c1-240
done
say "done, logs in $OUT"
