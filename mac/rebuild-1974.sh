#!/usr/bin/env bash
# Ceteris #1529 with #1974 and #1975: the one rebuild of the 2000 pack and the one trade fit, and what they change.
#  1. A new worktree wt-1974 beside WT, at commit SHA, with a clone of WT's cache and the files of mac/files-1974.txt, each checked
#     against its sha256. Nothing is downloaded but the commit and six addresses of the OECD.
#  2. The tests on real files of the settlement classes, the migrants, and the budgets with the fuel taxes. A set that fails or lacks a
#     file is named and left out; the rest goes on.
#  3. The pack without those tables, then with them: every other table must be the same in both, else the build without them is used.
#  4. The check of RFC 0690: factories by province at most 1% from the accounts they come from. Over that it stops before the fit.
#  5. What changes against the pack of 29 December; the small map with its trade gate; the calibration of the new data at the old fit.
#  6. The fit of the distance cost, the borders and the elasticity of coal and mining. Then the pack without the optional tables goes
#     into the fit too: that it finds the finished tries shows that those tables do not reach the fit.
#  7. The new elasticity in the code of wt-1974, a second build, the calibration, and its moves: every row over 5% and the ten largest
#     of each column.
#  8. One commit on one new branch, claude/1974-result: small map, elasticity, fetch list, and the reports in handover/.
#   SHA=<commit> WT=<wt-data1529> OLD=<wt-1529b>/data/packs/2000 nohup caffeinate -imsu bash rebuild-1974.sh >> ~/ceteris-logs/rebuild-1974.log 2>&1 &
# About 15 hours from nothing, about 5 after the start of 30 December, which left both packs and the tries (estimates). A step that
# prints nothing for QUIET minutes (90) or runs over its limit is stopped. Started again, it keeps the packs and the finished tries,
# also at a commit that changes nothing but the search for the classes' distance scales. It deletes nothing, changes nothing in WT or
# OLD, and never touches main. The rest is in ~/ceteris-logs/pack-1974.
set -uo pipefail
SHA=${SHA:?the commit that holds this script} WT=${WT:?path of the worktree wt-data1529} OLD=${OLD:?pack of 27 December}
QUIET=${QUIET:-90} NAP=${NAP:-10} LOGS=$HOME/ceteris-logs OUT=$HOME/ceteris-logs/pack-1974 BRANCH=claude/1974-result
BEFORE=$LOGS/data-1529/pack FIT0=$LOGS/data-1529/fit/epsilon.json CALIB0=$LOGS/data-1529/calib
mkdir -p "$OUT"
say() { echo "$(date -u +%H:%M:%SZ) $1"; }
stop() { say "stopped, nothing pushed: $1"; exit 1; }
# other runs: a shell whose first argument is a script with such a file name. Never this one, its caffeinate, or a shell whose text
# only names a script
others() {
  ps -axo command= | awk '$1 ~ /(^|\/)-?(ba|z)?sh$/ && $2 ~ /\.sh$/ {n = split($2, p, "/"); print p[n]}' |
    grep -E '^(mac|p4b|p5b|calib|speed|data|stop|full|explain|province|measure)-' | sort -u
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

for f in "$BEFORE/manifest.json" "$OLD/manifest.json" "$FIT0" "$CALIB0/econ_calib.arrow"; do [ -f "$f" ] || stop "no $f"; done
[ -z "$(git -C "$WT" ls-remote --heads origin "$BRANCH")" ] || stop "the branch $BRANCH is there already"
FREE=$(df -k "$HOME" | awk 'NR == 2 {print int($4 / 1048576)}')
[ "$FREE" -ge 40 ] || stop "$FREE GB free, 40 needed"
if [ -n "$(others)" ]; then say "waiting for: $(others | tr '\n' ' ')"; fi
until [ -z "$(others)" ]; do
  [ "$SECONDS" -lt 43200 ] || stop "another run has not ended: $(others | head -1)"
  sleep 60
done

# 1. the worktree, the cache and the files
git -C "$WT" fetch --quiet origin claude/project-thread-tx4a6z || stop "cannot fetch the branch"
[ "$(git -C "$WT" show "$SHA:mac/rebuild-1974.sh" | shasum -a 256 | cut -d' ' -f1)" = "$(sum "$0")" ] || stop "$0 is not the script of $SHA"
TREE=$(cd "$WT/.." && pwd)/wt-1974
[ -d "$TREE" ] || git -C "$WT" worktree add --quiet --detach "$TREE" "$SHA" || stop "no worktree $TREE"
cd "$TREE" || exit 1
# an earlier start leaves the small map, the elasticity and the fetch list; the fit begins from the commit's
git checkout --quiet HEAD -- tests/fixtures/pack-ci crates/ceteris-trade/src/params.rs crates/ceteris-pack/config/fetch.toml
[ -z "$(git status --porcelain --untracked-files=no)" ] || stop "uncommitted changes in $TREE"
if [ "$(git rev-parse HEAD)" != "$(git rev-parse "$SHA")" ]; then
  # The start of 30 December ended in a false answer of the search for the classes' distance scales. Only that search may differ
  # here, so the packs and the tries of epsilon stand, and the steps that the old search took are set aside, with its log.
  ODD=$(git diff --name-only HEAD "$SHA" | grep -vE '^(crates/ceteris-calibrate/(src/epsilon\.rs|tests/.*)|mac/.*|rfcs/.*|specs?/.*|CHANGELOG\.md)$')
  [ -z "$ODD" ] || stop "$SHA changes more than the search, so nothing can be kept: $(echo "$ODD" | tr '\n' ' ')"
  ASIDE=$OUT/aside-$(git rev-parse --short HEAD)
  mkdir -p "$ASIDE"
  for f in "$OUT"/fit-cache/*.steps "$OUT/fit.log"; do [ ! -f "$f" ] || mv "$f" "$ASIDE/" || stop "cannot set $f aside"; done
  say "the earlier fit, in $(basename "$ASIDE"):"
  [ ! -f "$ASIDE/fit.log" ] || grep -E 'trial from the cache|pooled distance|class fit, pass|class [0-9] s_c|no epsilon fit' "$ASIDE/fit.log" | cut -c1-260 | tail -n 60
  git checkout --quiet --detach "$SHA" || stop "cannot move $TREE to $SHA"
fi
say "code $(git log -1 --format='%h %s')"
if [ ! -e data/cache ]; then
  mkdir -p data && cp -Rc "$(cd "$WT/data/cache" && pwd -P)" data/cache || stop "cannot clone the cache"
fi
[ ! -L data ] && [ ! -L data/cache ] || stop "data of $TREE is a link to another checkout"
# find SET FOLDER: puts the set's files into FOLDER, each with its sha256 checked
find_files() {
  local set sha name old f got ok=0
  mkdir -p "$2"
  while IFS=$'\t' read -r set sha name old; do
    [ "$set" = "$1" ] || continue
    if [ -f "$2/$name" ] && [ "$(sum "$2/$name")" = "$sha" ]; then continue; fi
    got=
    while read -r f; do [ "$(sum "$f")" = "$sha" ] && got=$f && break; done < <(find "$LOGS" "$WT/data/cache/" -type f -name "$old" 2> /dev/null)
    if [ -n "$got" ]; then cp -c "$got" "$2/$name" || ok=1; else echo "  $1: $old is missing or has another sha256"; ok=1; fi
  done < mac/files-1974.txt
  return "$ok"
}
find_files needed data/cache || stop "a needed file is missing"
export CARGO_TARGET_DIR
CARGO_TARGET_DIR=$(cd "$WT" && cargo metadata --offline --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
BIN=$CARGO_TARGET_DIR/release/ceteris

# 2. the optional tables, on their real files
PASS=
for set in settlement migrants finances; do
  D=$OUT/files-$set
  if ! find_files "$set" "$D"; then say "$set left out: a file is missing"; continue; fi
  for f in WPP2024_Demographic_Indicators_Medium.csv.gz ne_10m_admin_0_countries.zip INTL.zip; do cp -c "data/cache/$f" "$D/" 2> /dev/null || cp "data/cache/$f" "$D/"; done
  step "test-$set" 60 env CETERIS_FILES="$D" cargo test --release -p ceteris-pack --test optional_tables -- --ignored --nocapture "$set"
  if grep -q '^test result: ok. 1 passed' "$OUT/test-$set.log"; then
    PASS="$PASS $set"; grep -E 'billion|million' "$OUT/test-$set.log" | cut -c1-200 | head -n 6
  else
    say "$set left out: its test did not pass"; grep -E 'panicked|assert|too few|error' -A2 "$OUT/test-$set.log" | head -n 12 | cut -c1-300
  fi
done
say "optional tables that pass:${PASS:- none}"

# 3. the packs: PLAIN without the optional tables, FULL with them
pack() { step "$1" 150 cargo run --release --features ceteris-cli/geos --bin ceteris -- pack build --out "$2" || { last "$1"; return 1; }; }
PLAIN=$OUT/plain FULL=$OUT/full
[ -f "$PLAIN/manifest.json" ] || pack pack-plain "$PLAIN" || stop "no pack"
NEW=$PLAIN
if [ -n "$PASS" ]; then
  for set in $PASS; do
    while IFS=$'\t' read -r s _ name _; do [ "$s" = "$set" ] && cp -c "$OUT/files-$set/$name" data/cache/; done < mac/files-1974.txt
  done
  case $PASS in *finances*)
    python3 -B - scripts "$OUT/files-finances" > "$OUT/pins.toml" <<'PY' || { say "no addresses of the OECD, budgets and fuel taxes left out"; PASS=${PASS/ finances/}; }
import hashlib, pathlib, sys
sys.path.insert(0, sys.argv[1])
import fetch_table_sources as t
urls = t.urls()
for path in sorted(pathlib.Path(sys.argv[2]).iterdir()):
    if path.name not in urls:
        continue
    source, url = urls[path.name]
    data = path.read_bytes()
    print(f'[[file]]\nsource = "{source}"\nname = "{path.name}"\nsha256 = "{hashlib.sha256(data).hexdigest()}"\n'
          f'bytes = {len(data)}\noptional = true\nurl = "{url or t.oecd_url(*t.OECD_FILES[path.name])}"\n')
PY
    case $PASS in
      *finances*) { echo; echo "# The public finances (RFC 0578) and the fuel taxes (RFC 0582)."; cat "$OUT/pins.toml"; } >> crates/ceteris-pack/config/fetch.toml ;;
      # files that no list pins would stop the build
      *) mkdir -p "$OUT/aside"; while IFS=$'\t' read -r s _ name _; do [ "$s" = finances ] && mv "data/cache/$name" "$OUT/aside/"; done < mac/files-1974.txt ;;
    esac ;;
  esac
fi
if [ -n "$PASS" ]; then
  if [ -f "$FULL/manifest.json" ] || pack pack-full "$FULL"; then
    ODD=$(for f in "$PLAIN"/*.arrow; do cmp -s "$f" "$FULL/$(basename "$f")" || basename "$f"; done)
    ADDED=$(for f in "$FULL"/*.arrow; do [ -f "$PLAIN/$(basename "$f")" ] || basename "$f"; done | tr '\n' ' ')
    if [ -z "$ODD" ]; then NEW=$FULL; say "added tables: $ADDED; every other table is the same with and without them"
    else say "the optional tables change others, so they are left out: $(echo "$ODD" | tr '\n' ' ')"; fi
  else say "the pack with the optional tables does not build, so they are left out"; fi
fi
if [ "$NEW" = "$PLAIN" ]; then git checkout --quiet HEAD -- crates/ceteris-pack/config/fetch.toml; fi
say "pack used: $(basename "$NEW")"
grep -hiE 'DOSE regions|share of world VA|manufacturing|wear|warning' "$OUT/pack-$(basename "$NEW").log" | head -n 20 | cut -c1-300

# 4. factories against the accounts they come from
step build 90 cargo build --release --bin ceteris || { last build; stop "the build failed"; }
step programs 60 cargo build --release -p ceteris-pack --examples || { last programs; stop "the small programs do not build"; }
E=$CARGO_TARGET_DIR/release/examples
step factories 30 "$E/check_factories" "$NEW" data/cache || { last factories; stop "factories are over 1% from their accounts"; }
cat "$OUT/factories.log"

# 5. what changes before the fit
step compare 30 "$BIN" pack compare "$BEFORE" "$NEW"
step compare-old 30 "$BIN" pack compare "$OLD" "$NEW"
step lost-values 30 "$E/lost_values" "$BEFORE" "$NEW"
tail -n 1 "$OUT/lost-values.log" | cut -c1-300
step subset 30 "$BIN" pack subset --pack "$NEW" --out tests/fixtures/pack-ci || { last subset; stop "no small map"; }
shasum -a 256 tests/fixtures/pack-ci/*.arrow > "$OUT/ci-digests.txt"
step small-map 240 bash scripts/pack-ci.sh "$OUT/pack-ci" "" gate
step calibrate-data 360 "$BIN" calibrate --pack "$NEW" --epsilon-from "$FIT0" --out "$OUT/calib-data" || last calibrate-data

# 6. the fit, and that the optional tables do not reach it
step fit 1080 "$BIN" calibrate --pack "$NEW" --fit-epsilon --fit-cache "$OUT/fit-cache" --out "$OUT/fit" || { last fit; stop "no fit"; }
FIT=$OUT/fit/epsilon.json
if [ "$NEW" = "$FULL" ]; then
  TRIES=$(find "$OUT/fit-cache" -name '*.trial' | wc -l | tr -d ' ')
  say "the fit of the pack without the optional tables, until it has read the $TRIES tries"
  "$BIN" calibrate --pack "$PLAIN" --fit-epsilon --fit-cache "$OUT/fit-cache" --out "$OUT/fit-plain" > "$OUT/fit-plain.log" 2>&1 &
  P=$!
  for _ in $(seq 60); do
    sleep "$NAP"
    HITS=$(grep -c 'trial from the cache' "$OUT/fit-plain.log")
    if [ "$HITS" -ge 1 ] || ! kill -0 "$P" 2> /dev/null; then break; fi
  done
  kill "$P" 2> /dev/null; wait "$P" 2> /dev/null
  if [ "$HITS" -ge 1 ]; then say "same inputs: it reads a finished try, so the optional tables do not reach the fit"
  else say "NOT the same inputs: no finished try was read"; fi
fi

# 7. the new elasticity, the calibration and its moves
THETA=$(python3 -c 'import json,sys; print(repr(json.load(open(sys.argv[1]))["theta2"]))' "$FIT")
say "elasticity of coal and mining $THETA, epsilon $(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["epsilon"])' "$FIT")"
sed -i '' "s/^pub const GOOD2_THETA_FITTED: f64 = .*;/pub const GOOD2_THETA_FITTED: f64 = $THETA;/" crates/ceteris-trade/src/params.rs
grep -n '^pub const GOOD2_THETA_FITTED' crates/ceteris-trade/src/params.rs
step rebuild 60 cargo build --release --bin ceteris || { last rebuild; stop "the second build failed"; }
step calibrate 360 "$BIN" calibrate --pack "$NEW" --epsilon-from "$FIT" --out "$OUT/calib" || { last calibrate; stop "no calibration"; }
{
  if [ -f "$OUT/calib-data/econ_calib.arrow" ]; then
    echo "######## 1. the data: 29 December to the new pack at the old fit"; "$E/calib_moves" "$CALIB0" "$OUT/calib-data" "$NEW"
    echo "######## 2. the fit: that one to the new fit"; "$E/calib_moves" "$OUT/calib-data" "$OUT/calib" "$NEW"
  fi
  echo "######## 3. both: 29 December to now"; "$E/calib_moves" "$CALIB0" "$OUT/calib" "$NEW"
} > "$OUT/moves.txt" 2>&1 || { tail -n 5 "$OUT/moves.txt"; say "the moves are not complete"; }
shasum -a 256 "$NEW"/*.arrow "$OUT"/calib/*.arrow > "$OUT/full-digests.txt"

# 8. the hand-over, committed in an index of its own
H=$OUT/handover-$(date +%m%d-%H%M%S)
mkdir -p "$H" || exit 1
cp "$FIT" "$H/epsilon.json"; cp "$NEW/manifest.json" "$H/manifest-new.json"; cp "$BEFORE/manifest.json" "$H/manifest-before.json"
for f in compare compare-old lost-values factories; do cp "$OUT/$f.log" "$H/$f.log"; done
cp "$OUT/moves.txt" "$H/moves.txt"; sed -E 's#  .*/#  #' "$OUT/full-digests.txt" > "$H/full-digests.txt"
for f in "$OUT"/test-*.log; do [ -f "$f" ] && cp "$f" "$H/"; done
for f in pack-plain pack-full; do [ -f "$OUT/$f.log" ] && tail -n 200 "$OUT/$f.log" | cut -c1-600 > "$H/$f.log"; done
{
  echo "== fit"; grep -E 'class [0-9] s_c |^(distance cost|border friction)' "$OUT/fit.log" | tail -n 12
  echo "== calibration"; grep -E '^(distance cost|border friction|pass )' "$OUT/calibrate.log" | tail -n 4
  echo "== small map"; cat "$OUT/pack-ci/timings.log"
} 2> /dev/null | cut -c1-600 > "$H/summary.log"
# the repository is public: no path or name of this Mac goes into it
for f in "$H"/*; do sed "s#$HOME#~#g" "$f" > "$OUT/plain.tmp" && cat "$OUT/plain.tmp" > "$f"; done
mkdir -p "$OUT/kept"
for f in "$H"/*; do
  if grep -qE "/Users/|\b$(id -un)\b" "$f"; then say "$(basename "$f") names this Mac, so it stays here"
  elif [ "$(du -k "$f" | cut -f1)" -gt 9000 ]; then say "$(basename "$f") is over 9 MB, so it stays here"
  else continue; fi
  mv "$f" "$OUT/kept/"
done
export GIT_INDEX_FILE=$H.index
git read-tree HEAD || stop "no index"
git add -A -f -- tests/fixtures/pack-ci crates/ceteris-trade/src/params.rs crates/ceteris-pack/config/fetch.toml || stop "cannot add the small map"
for f in "$H"/*; do
  git update-index --add --cacheinfo "100644,$(git hash-object -w "$f"),handover/$(basename "$f")" || stop "cannot add $f"
done
export GIT_AUTHOR_NAME=Claude GIT_AUTHOR_EMAIL=noreply@anthropic.com GIT_COMMITTER_NAME=Claude GIT_COMMITTER_EMAIL=noreply@anthropic.com
COMMIT=$(git commit-tree "$(git write-tree)" -p HEAD -F - <<'MSG'
build(pack): the 2000 rebuild with factories from regional accounts, handed over (#1974)

The small map, the fitted elasticity of coal and mining, the fetch list, and
the reports of the rebuild. Not for merging: #1529 takes the files from here.

Co-Authored-By: Claude <noreply@anthropic.com>
Signed-off-by: Claude <noreply@anthropic.com>
MSG
) || stop "no commit"
unset GIT_INDEX_FILE
BAD=$(git diff --name-only HEAD "$COMMIT" | grep -vE '^(tests/fixtures/pack-ci/|handover/|crates/ceteris-trade/src/params\.rs$|crates/ceteris-pack/config/fetch\.toml$)')
[ -z "$BAD" ] || stop "the commit holds other files: $BAD"
git push --quiet origin "$COMMIT:refs/heads/$BRANCH" || stop "the push failed"
say "pushed $COMMIT to $BRANCH"
cat "$H/summary.log"; grep -E '^(########|== )' "$H/moves.txt" | cut -c1-300
say "done"
