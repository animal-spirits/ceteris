#!/usr/bin/env bash
# Ceteris #1529: factories of Latvia, Slovenia and North Macedonia by their official regions, with the tables of the public finances and
# the fuel taxes, in the pack of the rebuild of 30 December; then the trade fit on it, the calibration and what they change.
#  1. It stops at once if finance-tables.sh, rebuild-1974.sh, another run of ours or a calibration is still going. It ends none of them.
#  2. A new worktree wt-1529c beside WT at commit SHA, with a clone of the rebuild's cache. The files of the public finances are checked
#     against their sha256 and tested; if they do not pass, their tables are left out and the rest goes on.
#  3. The economic tables again, in a clone of the rebuild's pack. Every other table must stay the same byte for byte, and only the
#     factories of these three countries may move, inside each country. Else it stops before the fit.
#  4. The check of RFC 0690 for every country: at most 1% from its accounts, and a list of the provinces where an older region stands on
#     under half or over twice its people.
#  5. The fit at the rebuild's distance cost. The small map says that the elasticity of coal and mining moves by about 0.0003, over the
#     fit's tolerance of 0.0001. If the distance cost itself is over 0.001 off on the new pack, the whole search follows.
#  6. The new elasticity in the code of wt-1529c, a second build, the calibration, the small map with its trade gate, and the moves: 29
#     December to the rebuild's data at the old fit, that to now, the rebuild to now, and 29 December to now.
#  7. One commit on one new branch, claude/1529-towns-result: small map, elasticity, fetch list, and the reports in handover/, with the
#     logs that the earlier run of finance-tables.sh left.
#   SHA=<commit> WT=<wt-data1529> nohup caffeinate -imsu bash towns-1529.sh >> ~/ceteris-logs/towns-1529.log 2>&1 &
# About 5 hours, 6 more if the whole search has to follow (estimates). Six short requests to the OECD for the addresses of its files; nothing else
# is downloaded but the commit. A step that prints nothing for QUIET minutes (90) or runs over its limit is stopped. Started again, it
# goes on from the pack and the finished steps of the fit. It deletes nothing, changes nothing in the other worktrees or packs, and never
# touches main. The rest is in ~/ceteris-logs/towns-1529.
set -uo pipefail
SHA=${SHA:?the commit that holds this script} WT=${WT:?path of the worktree wt-data1529}
QUIET=${QUIET:-90} NAP=${NAP:-10} LOGS=$HOME/ceteris-logs OUT=$HOME/ceteris-logs/towns-1529 BRANCH=claude/1529-towns-result
REBUILD=$LOGS/pack-1974 BEFORE=$LOGS/data-1529/pack CALIB0=$LOGS/data-1529/calib FROM=$(cd "$WT/.." && pwd)/wt-1974
BASE=$REBUILD/full FILES=$REBUILD/files-finances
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
      if (p[n] ~ /^(finance|rebuild|mac|p4b|p5|p5b|p8|calib|speed|data|stop|full|explain|province|measure|towns)-/) print p[n] " (process " $1 ")"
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

# 1. nothing else runs, and what the rebuild left is there
others > "$OUT/busy.txt"
BUSY=$(cat "$OUT/busy.txt")
[ -z "$BUSY" ] || stop "still running, and left alone: $(echo "$BUSY" | tr '\n' ',')"
for f in "$BASE/manifest.json" "$REBUILD/fit/epsilon.json" "$REBUILD/calib/econ_calib.arrow" "$REBUILD/calib-data/econ_calib.arrow" \
  "$CALIB0/econ_calib.arrow" "$BEFORE/manifest.json" "$FROM/data/cache"; do [ -e "$f" ] || stop "no $f"; done
[ -z "$(git -C "$WT" ls-remote --heads origin "$BRANCH")" ] || stop "the branch $BRANCH is there already"
FREE=$(df -k "$HOME" | awk 'NR == 2 {print int($4 / 1048576)}')
[ "$FREE" -ge 20 ] || stop "$FREE GB free, 20 needed"

# 2. the worktree, the cache, and the files of the public finances
git -C "$WT" fetch --quiet origin claude/project-thread-tx4a6z || stop "cannot fetch the branch"
[ "$(git -C "$WT" show "$SHA:mac/towns-1529.sh" | shasum -a 256 | cut -d' ' -f1)" = "$(sum "$0")" ] || stop "$0 is not the script of $SHA"
TREE=$(cd "$WT/.." && pwd)/wt-1529c
[ -d "$TREE" ] || git -C "$WT" worktree add --quiet --detach "$TREE" "$SHA" || stop "no worktree $TREE"
cd "$TREE" || exit 1
[ "$(git rev-parse HEAD)" = "$(git rev-parse "$SHA")" ] || stop "$TREE is not at $SHA"
# an earlier start leaves the small map, the elasticity and the fetch list; the fit begins from the commit's
git checkout --quiet HEAD -- tests/fixtures/pack-ci crates/ceteris-trade/src/params.rs crates/ceteris-pack/config/fetch.toml
[ -z "$(git status --porcelain --untracked-files=no)" ] || stop "uncommitted changes in $TREE"
say "code $(git log -1 --format='%h %s')"
if [ ! -e data/cache ]; then
  mkdir -p data && cp -Rc "$(cd "$FROM/data/cache" && pwd -P)" data/cache || stop "cannot clone the cache"
fi
[ ! -L data ] && [ ! -L data/cache ] || stop "data of $TREE is a link to another checkout"
export CARGO_TARGET_DIR
CARGO_TARGET_DIR=$(cd "$WT" && cargo metadata --offline --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
BIN=$CARGO_TARGET_DIR/release/ceteris E=$CARGO_TARGET_DIR/release/examples
MONEY=yes
while IFS=$'\t' read -r set sha name _; do
  [ "$set" = finances ] || continue
  if [ ! -f "$FILES/$name" ] || [ "$(sum "$FILES/$name")" != "$sha" ]; then say "$name is missing or has another sha256"; MONEY=; fi
done < mac/files-1974.txt
if [ -n "$MONEY" ]; then
  step test-finances 60 env CETERIS_FILES="$FILES" cargo test --release -p ceteris-pack --test optional_tables -- --ignored --nocapture finances
  grep -q '^test result: ok. 1 passed' "$OUT/test-finances.log" || { last test-finances; MONEY=; }
fi
if [ -n "$MONEY" ]; then
  PYTHONDONTWRITEBYTECODE=1 python3 - scripts "$FILES" > "$OUT/pins.toml" <<'PY' || MONEY=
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
  [ -n "$MONEY" ] || say "no addresses of the OECD"
fi
if [ -n "$MONEY" ]; then
  while IFS=$'\t' read -r set _ name _; do
    if [ "$set" = finances ]; then cp -c "$FILES/$name" "data/cache/$name" || stop "cannot copy $name"; fi
  done < mac/files-1974.txt
  { echo; echo "# The public finances (RFC 0578) and the fuel taxes (RFC 0582)."; cat "$OUT/pins.toml"; } >> crates/ceteris-pack/config/fetch.toml
  say "the tables of the public finances and the fuel taxes go in"
else
  # files that no list pins would stop the build
  mkdir -p "$OUT/aside"
  while IFS=$'\t' read -r set _ name _; do
    if [ "$set" = finances ] && [ -f "data/cache/$name" ]; then mv "data/cache/$name" "$OUT/aside/"; fi
  done < mac/files-1974.txt
  say "WITHOUT the tables of the public finances and the fuel taxes"
fi

# 3. the economic tables again
step build 90 cargo build --release --bin ceteris || { last build; stop "the build failed"; }
step programs 60 cargo build --release -p ceteris-pack --examples || { last programs; stop "the small programs do not build"; }
NEW=$OUT/pack
[ -d "$NEW" ] || cp -Rc "$BASE" "$NEW" || stop "cannot clone the pack"
step tables 150 "$BIN" pack build --econ-only --pack "$NEW" || { last tables; stop "the tables do not build"; }
ODD=$(for f in "$BASE"/*.arrow; do cmp -s "$f" "$NEW/$(basename "$f")" || basename "$f"; done | tr '\n' ' ')
ADDED=$(for f in "$NEW"/*.arrow; do [ -f "$BASE/$(basename "$f")" ] || basename "$f"; done | tr '\n' ' ')
say "changed tables: $ODD; added tables: $ADDED"
step compare-rebuild 30 "$BIN" pack compare "$BASE" "$NEW"
[ "$ODD" = "econ_provinces.arrow " ] || stop "other tables changed than econ_provinces: $ODD"

# 4. factories, for every country
step factories 30 "$E/check_factories" "$NEW" data/cache "$BASE" || { last factories; stop "factories are over 1% from their accounts"; }
grep -vE ': [0-9]+ groups, ' "$OUT/factories.log" | cut -c1-200
MOVED=$(sed -n 's/^moved since OLD, good [0-9]: //p' "$OUT/factories.log" | tr ',' '\n' | awk '{print $1}' | sort -u | tr '\n' ' ')
[ "$MOVED" = "LVA MKD SVN " ] || stop "factories moved in other countries than LVA, MKD and SVN: $MOVED"
awk '/^moved since OLD/ { while (match($0, /total [^)]*/)) { x = substr($0, RSTART + 6, RLENGTH - 6) + 0; if (x > 1e-9 || x < -1e-9) bad = 1; $0 = substr($0, RSTART + RLENGTH) } } END { exit bad }' "$OUT/factories.log" || stop "a country's total changed"
step compare 30 "$BIN" pack compare "$BEFORE" "$NEW"
step lost-values 30 "$E/lost_values" "$BEFORE" "$NEW"

# 5. the fit at the rebuild's distance cost, and how far that is off on this pack
EPS=$(python3 -c 'import json,sys; print(repr(json.load(open(sys.argv[1]))["epsilon"]))' "$REBUILD/fit/epsilon.json")
FIT=$OUT/fit/epsilon.json
step fit 600 "$BIN" calibrate --pack "$NEW" --fit-at-epsilon "$EPS" --fit-cache "$OUT/fit-cache" --out "$OUT/fit" || { last fit; stop "no fit"; }
python3 - "$REBUILD/fit-cache" "$OUT/fit-cache" "$FIT" > "$OUT/distance.txt" <<'PY'
import json, pathlib, struct, sys
def tries(folder):
    found = {}
    for f in pathlib.Path(folder).glob("*.trial"):
        eps = struct.unpack(">d", bytes.fromhex(f.stem[-16:]))[0]
        for line in f.read_text().splitlines():
            if line.startswith("pooled "):
                found[eps] = struct.unpack(">d", bytes.fromhex(line.split()[1]))[0]
    return found
before, now = tries(sys.argv[1]), tries(sys.argv[2])
fit = json.load(open(sys.argv[3]))
eps, data = fit["epsilon"], fit["data_pooled"]
near = sorted((e for e in before if e != eps), key=lambda e: abs(e - eps))
slope = (before[near[0]] - before[eps]) / (near[0] - eps)
print(f"pooled distance coefficient at {eps}: {now[eps]:.9f}, on the rebuild's pack {before[eps]:.9f}, data {data:.9f}")
print(f"slope {slope:.4f} from the try at {near[0]}; the answer on this pack is about {(data - now[eps]) / slope:+.6f} away, tolerance 0.001")
sys.exit(0 if abs((data - now[eps]) / slope) <= 1e-3 else 3)
PY
RC=$?
cat "$OUT/distance.txt"
case $RC in
  0) say "the distance cost stands" ;;
  3) say "the distance cost moves, so the whole search follows"
     step fit-search 1080 "$BIN" calibrate --pack "$NEW" --fit-epsilon --fit-cache "$OUT/fit-cache" --out "$OUT/fit-search" || { last fit-search; stop "no fit"; }
     FIT=$OUT/fit-search/epsilon.json ;;
  *) stop "cannot read the tries" ;;
esac

# 6. the new elasticity, the calibration, the small map and the moves
THETA=$(python3 -c 'import json,sys; print(repr(json.load(open(sys.argv[1]))["theta2"]))' "$FIT")
say "elasticity of coal and mining $THETA"
sed -i '' "s/^pub const GOOD2_THETA_FITTED: f64 = .*;/pub const GOOD2_THETA_FITTED: f64 = $THETA;/" crates/ceteris-trade/src/params.rs
grep -n '^pub const GOOD2_THETA_FITTED' crates/ceteris-trade/src/params.rs
step rebuild 60 cargo build --release --bin ceteris || { last rebuild; stop "the second build failed"; }
step calibrate 360 "$BIN" calibrate --pack "$NEW" --epsilon-from "$FIT" --out "$OUT/calib" || { last calibrate; stop "no calibration"; }
step subset 30 "$BIN" pack subset --pack "$NEW" --out tests/fixtures/pack-ci || { last subset; stop "no small map"; }
step small-map 240 bash scripts/pack-ci.sh "$OUT/pack-ci" "" gate || last small-map
FAILED=
moves() { echo "######## $1"; "$E/calib_moves" "$2" "$3" "$NEW" || FAILED=yes; }
{
  moves "1. the data of the rebuild: 29 December to that pack at the old fit" "$CALIB0" "$REBUILD/calib-data"
  moves "2. that one to now: the new fit, and factories in LVA, MKD and SVN" "$REBUILD/calib-data" "$OUT/calib"
  moves "3. the rebuild with its own fit to now" "$REBUILD/calib" "$OUT/calib"
  moves "4. all: 29 December to now" "$CALIB0" "$OUT/calib"
} > "$OUT/moves.txt" 2>&1
[ -z "$FAILED" ] || say "the moves are not complete: $(grep -m1 panicked "$OUT/moves.txt" | cut -c1-200)"
shasum -a 256 "$NEW"/*.arrow "$OUT"/calib/*.arrow > "$OUT/full-digests.txt"

# 7. the hand-over, committed in an index of its own
H=$OUT/handover-$(date +%m%d-%H%M%S)
mkdir -p "$H" || exit 1
cp "$FIT" "$H/epsilon.json"; cp "$NEW/manifest.json" "$H/manifest-new.json"; cp "$OUT/distance.txt" "$OUT/moves.txt" "$H/"
sed -E 's#  .*/#  #' "$OUT/full-digests.txt" > "$H/full-digests.txt"
for f in compare compare-rebuild lost-values factories; do cp "$OUT/$f.log" "$H/$f.log"; done
if [ -f "$OUT/test-finances.log" ]; then cp "$OUT/test-finances.log" "$H/"; fi
cut -c1-600 "$OUT/tables.log" > "$H/tables.log"
# what the earlier run of finance-tables.sh left: its log, its exit file, the logs of its steps
for f in "$LOGS"/*finance* "$LOGS"/finance-tables/*.log; do
  if [ -f "$f" ]; then tail -n 400 "$f" | cut -c1-600 > "$H/earlier-$(basename "$f").txt"; fi
done
{
  echo "== fit"; grep -E 'class [0-9] s_c |theta_2 .* at the current scales|^(distance cost|border friction)' "$OUT/fit.log" | tail -n 12
  echo "== calibration"; grep -E '^(distance cost|border friction|pass )' "$OUT/calibrate.log" | tail -n 4
  echo "== small map"; cat "$OUT/pack-ci/timings.log"
} 2> /dev/null | cut -c1-600 > "$H/summary.log"
# the repository is public: no path or name of this Mac goes into it
mkdir -p "$OUT/kept"
for f in "$H"/*; do
  sed "s#$HOME#~#g" "$f" > "$OUT/plain.tmp" && cat "$OUT/plain.tmp" > "$f"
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
build(pack): factories by region in Latvia, Slovenia and North Macedonia, and the public finances, handed over (#1974)

The small map, the fitted elasticity of coal and mining, the fetch list, and
the reports. Not for merging: #1529 takes the files from here.

Co-Authored-By: Claude <noreply@anthropic.com>
Signed-off-by: Claude <noreply@anthropic.com>
MSG
) || stop "no commit"
unset GIT_INDEX_FILE
BAD=$(git diff --name-only HEAD "$COMMIT" | grep -vE '^(tests/fixtures/pack-ci/|handover/|crates/ceteris-trade/src/params\.rs$|crates/ceteris-pack/config/fetch\.toml$)')
[ -z "$BAD" ] || stop "the commit holds other files: $BAD"
git push --quiet origin "$COMMIT:refs/heads/$BRANCH" || stop "the push failed"
say "pushed $COMMIT to $BRANCH"
cat "$H/summary.log"; grep -E '^(########|== )' "$OUT/moves.txt" | cut -c1-300
say "done"
