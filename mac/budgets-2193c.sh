#!/usr/bin/env bash
# Ceteris #2193: the four tables of budgets-2193b.sh once more, with an oil state's income tax paid by its oil companies, and the first
# year of the full map on them, whose start no longer stops at a tax that is too high (RFC 0723). No fit, no calibration and no download but
# the commit.
#  1. It stops at once if another run of ours or a calibration is still going. It ends none.
#  2. In the worktree wt-2193 that budgets-2193.sh made, at commit SHA: the economic tables in a new clone of the pack BASE. Every table there
#     must come out the same byte for byte.
#  3. The small map from that pack.
#  4. The calibrated full map, in a clone, with its own budgets and fuel taxes switched on for twelve months: one test. If it fails, the rest
#     is pushed all the same, with its log.
#  5. One commit on one new branch, claude/2193-result-3: small map, the four new tables, reports.
#   SHA=<commit> WT=<wt-data1529> nohup caffeinate -imsu bash budgets-2193c.sh >> ~/ceteris-logs/budgets-2193c.log 2>&1 &
# About a quarter of an hour (an estimate; the last one took under ten minutes). A step that prints nothing for QUIET minutes (60) or runs
# over its limit is stopped. Started again, it goes on from what is there. It deletes nothing, changes nothing in the other worktrees or
# packs, and never touches main. The rest is in ~/ceteris-logs/budgets-2193c.
set -uo pipefail
SHA=${SHA:?the commit that holds this script} WT=${WT:?path of the worktree wt-data1529}
QUIET=${QUIET:-60} NAP=${NAP:-10} LOGS=$HOME/ceteris-logs OUT=$HOME/ceteris-logs/budgets-2193c BRANCH=claude/2193-result-3
TREE=$(cd "$WT/.." && pwd)/wt-2193 BASE=$LOGS/towns-1529/pack CALIB=$LOGS/finances-1529/calib FIRST=$LOGS/budgets-2193b/pack
ADDED_WANTED="econ_energy_wedges.arrow econ_fiscal.arrow econ_revenue.arrow econ_spending.arrow "
mkdir -p "$OUT"
say() { echo "$(date -u +%H:%M:%SZ) $1"; }
stop() { say "stopped, nothing pushed: $1"; exit 1; }
# other runs: a shell whose first argument is a script with such a file name, or a calibration. Never this one, its own children or its
# caffeinate
others() {
  local all
  all=$(ps -axo pid=,ppid=,command=)
  awk -v me="$$" '$1 != me && $2 != me {
    if ($3 ~ /(^|\/)-?(ba|z)?sh$/ && $4 ~ /\.sh$/) {
      n = split($4, p, "/")
      if (p[n] ~ /^(finance|finances|rebuild|mac|p[0-9]+[a-z]*|calib|speed|data|stop|full|explain|province|measure|towns|budgets)-/) print p[n] " (process " $1 ")"
    } else if ($3 ~ /(^|\/)ceteris$/ && $4 == "calibrate") print "ceteris calibrate (process " $1 ")"
  }' <<< "$all" | sort -u
}
# step NAME MINUTES COMMAND...: the command with its log, ended when it is silent or late; a line here every 10 minutes
step() {
  local name=$1 limit=$2 log=$OUT/$1.log start=$SECONDS told=0 why=; shift 2
  say "$name"
  "$@" > "$log" 2>&1 &
  local pid=$!
  while kill -0 "$pid" 2> /dev/null; do
    sleep "$NAP"
    local ran=$(((SECONDS - start) / 60)) idle=$((($(date +%s) - $(stat -f %m "$log")) / 60))
    [ "$idle" -lt "$QUIET" ] || why="nothing printed for $idle minutes"
    [ "$ran" -lt "$limit" ] || why="over its $limit minutes"
    [ -z "$why" ] || { kill "$pid"; break; }
    [ "$ran" -lt $((told + 10)) ] || { told=$ran; say "  $ran min: $(tail -n 1 "$log" | cut -c1-160)"; }
  done
  wait "$pid"; local rc=$?
  say "$name exit $rc after $(((SECONDS - start) / 60)) min${why:+, $why}"
  [ -z "$why" ] && return "$rc"
  return 1
}
last() { tail -n 20 "$OUT/$1.log" | cut -c1-300; }
sum() { shasum -a 256 "$1" | cut -d' ' -f1; }

# 1. nothing else runs, and what this needs is there
others > "$OUT/busy.txt"
BUSY=$(cat "$OUT/busy.txt")
[ -z "$BUSY" ] || stop "still running, and left alone: $(echo "$BUSY" | tr '\n' ',')"
for f in "$BASE/manifest.json" "$CALIB/econ_calib.arrow" "$FIRST/econ_fiscal.arrow" "$TREE/data/cache/wdi_NE.CON.GOVT.ZS.zip"; do [ -e "$f" ] || stop "no $f"; done
[ -z "$(git -C "$WT" ls-remote --heads origin "$BRANCH")" ] || stop "the branch $BRANCH is there already"
FREE=$(df -k "$HOME" | awk 'NR == 2 {print int($4 / 1048576)}')
[ "$FREE" -ge 15 ] || stop "$FREE GB free, 15 needed"

# 2. the code, and the economic tables in a clone of the pack
git -C "$WT" fetch --quiet origin claude/2193-mac-3 || stop "cannot fetch the branch"
[ "$(git -C "$WT" show "$SHA:mac/budgets-2193c.sh" | shasum -a 256 | cut -d' ' -f1)" = "$(sum "$0")" ] || stop "$0 is not the script of $SHA"
cd "$TREE" || exit 1
# the script before this one left its small map here; it is on claude/2193-result-2, and this takes the commit's instead
git checkout --quiet --force --detach "$SHA" || stop "$TREE cannot go to $SHA"
[ -z "$(git status --porcelain --untracked-files=no)" ] || stop "uncommitted changes in $TREE"
say "code $(git log -1 --format='%h %s')"
export CARGO_TARGET_DIR
CARGO_TARGET_DIR=$(cd "$WT" && cargo metadata --offline --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
BIN=$CARGO_TARGET_DIR/release/ceteris
step build 90 cargo build --release --bin ceteris || { last build; stop "the build failed"; }
NEW=$OUT/pack
[ -d "$NEW" ] || cp -Rc "$BASE" "$NEW" || stop "cannot clone the pack"
step tables 150 "$BIN" pack build --econ-only --pack "$NEW" || { last tables; stop "the tables do not build"; }
ODD=$(for f in "$BASE"/*.arrow; do cmp -s "$f" "$NEW/$(basename "$f")" || basename "$f"; done | tr '\n' ' ')
ADDED=$(for f in "$NEW"/*.arrow; do [ -f "$BASE/$(basename "$f")" ] || basename "$f"; done | tr '\n' ' ')
[ -z "$ODD" ] || stop "other tables changed: $ODD"
[ "$ADDED" = "$ADDED_WANTED" ] || stop "added tables: $ADDED"
say "added tables: $ADDED; the other $(find "$BASE" -maxdepth 1 -name '*.arrow' | wc -l | tr -d ' ') are the same, byte for byte"
for t in $ADDED_WANTED; do cmp -s "$FIRST/$t" "$NEW/$t" && say "$t is as in the build before" || say "$t differs from the build before"; done

# 3. the small map
step subset 30 "$BIN" pack subset --pack "$NEW" --out tests/fixtures/pack-ci || { last subset; stop "no small map"; }

# 4. a year of the full map on its own budgets
FULL=$OUT/calibrated
if [ ! -d "$FULL" ]; then cp -Rc "$NEW" "$FULL" || stop "cannot clone the new pack"; fi
for f in "$CALIB"/*; do cp -c "$f" "$FULL/" || stop "cannot copy the calibration"; done
step year 90 env CETERIS_PACK="$FULL" CETERIS_REQUIRE_DATA=1 cargo test --release -p ceteris-calibrate --test section_switches -- --exact the_packs_own_budgets_run --nocapture
grep "its whole base" "$OUT/year.log" | cut -c1-160
if grep -q '^test result: ok. 1 passed' "$OUT/year.log"; then say "the full map's year on its own budgets passes"
else say "the full map's year on its own budgets fails"; grep -A 2 panicked "$OUT/year.log" | cut -c1-900; fi

# 5. the hand-over, committed in an index of its own
git status --porcelain --untracked-files=all tests/fixtures/pack-ci > "$OUT/small-map.txt"
H=$OUT/handover-$(date +%m%d-%H%M%S)
mkdir -p "$H" || exit 1
cp "$NEW/manifest.json" "$H/manifest-new.json"
cp "$OUT/small-map.txt" "$H/"
for t in $ADDED_WANTED; do cp "$NEW/$t" "$H/full-$t"; done
shasum -a 256 "$NEW"/*.arrow | sed -E 's#  .*/#  #' > "$H/full-digests.txt"
for f in year tables subset; do cut -c1-6000 "$OUT/$f.log" > "$H/$f.log"; done
# the repository is public: no path or name of this Mac goes into it
mkdir -p "$OUT/kept"
for f in "$H"/*; do
  case $f in *.arrow) continue ;; esac
  sed "s#$HOME#~#g" "$f" > "$OUT/plain.tmp" && cat "$OUT/plain.tmp" > "$f"
  if grep -qE "/Users/|\b$(id -un)\b" "$f"; then
    say "$(basename "$f") names this Mac, so it stays here"
    mv "$f" "$OUT/kept/"
  fi
done
export GIT_INDEX_FILE=$H.index
git read-tree HEAD || stop "no index"
git add -A -f -- tests/fixtures/pack-ci || stop "cannot add the small map"
for f in "$H"/*; do
  git update-index --add --cacheinfo "100644,$(git hash-object -w "$f"),handover/$(basename "$f")" || stop "cannot add $f"
done
export GIT_AUTHOR_NAME=Claude GIT_AUTHOR_EMAIL=noreply@anthropic.com GIT_COMMITTER_NAME=Claude GIT_COMMITTER_EMAIL=noreply@anthropic.com
COMMIT=$(git commit-tree "$(git write-tree)" -p HEAD -F - <<'MSG'
build(pack): the public finances and the fuel taxes of 2000, built a third time (#2193)

The small map with the four new tables, the tables of the full pack and the
reports. Not for merging: #2193 takes the files from here.

Co-Authored-By: Claude <noreply@anthropic.com>
Signed-off-by: Claude <noreply@anthropic.com>
MSG
) || stop "no commit"
unset GIT_INDEX_FILE
BAD=$(git diff --name-only HEAD "$COMMIT" | grep -vE '^(tests/fixtures/pack-ci/|handover/)')
[ -z "$BAD" ] || stop "the commit holds other files: $BAD"
git push --quiet origin "$COMMIT:refs/heads/$BRANCH" || stop "the push failed"
say "pushed $COMMIT to $BRANCH"
say "done"
