#!/usr/bin/env bash
# Ceteris #1529: the tables of the public finances (RFC 0578) and of the fuel taxes (RFC 0582) in the pack that towns-1529.sh made
# without them, and the trade fit again with its fault mended: it rebuilt only the border legs at the elasticity it tried, so its answer
# depended on the one it began from.
#  1. It stops at once if another run of ours or a calibration is still going, or if towns-1529.sh has not pushed its result. It ends none.
#  2. A new worktree wt-1529d beside WT at commit SHA with a clone of that run's cache; the files checked against their sha256, then read
#     by the test.
#  3. The economic tables again, in a clone of that run's pack. Every table there must come out the same byte for byte.
#     If 2 or 3 fails, the rest goes on without the new tables, and the logs say why.
#  4. The fit on that run's pack, since neither it nor the calibration reads the new tables, at that run's
#     distance cost, with no try taken over. If the distance cost is over 0.001 off, the whole search follows.
#  5. The new elasticity in the code of wt-1529d, a second build, the calibration, the small map with its trade gate, and what moves.
#  6. One commit on one new branch, claude/finances-result: small map, elasticity, fetch list, and the reports in handover/.
#   SHA=<commit> WT=<wt-data1529> nohup caffeinate -imsu bash finances-1529.sh >> ~/ceteris-logs/finances-1529.log 2>&1 &
# About 4 hours, 6 more if the whole search has to follow (estimates; the last fit took 3 hours). Six short requests to the OECD for the
# addresses of its files; nothing else is downloaded but the commit. A step that prints nothing for QUIET minutes (90) or runs over its
# limit is stopped. Started again, it goes on from what is there. It deletes nothing, changes nothing in the other worktrees, packs or
# tries, and never touches main. The rest is in ~/ceteris-logs/finances-1529.
set -uo pipefail
SHA=${SHA:?the commit that holds this script} WT=${WT:?path of the worktree wt-data1529}
QUIET=${QUIET:-90} NAP=${NAP:-10} LOGS=$HOME/ceteris-logs OUT=$HOME/ceteris-logs/finances-1529 BRANCH=claude/finances-result
TOWNS=$LOGS/towns-1529 FROM=$(cd "$WT/.." && pwd)/wt-1529c BASE=$LOGS/towns-1529/pack REBUILD=$LOGS/pack-1974 FILES=$LOGS/pack-1974/files-finances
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
      if (p[n] ~ /^(finance|rebuild|mac|p4b|p5|p5b|p8|calib|speed|data|stop|full|explain|province|measure|towns|finances)-/) print p[n] " (process " $1 ")"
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

# 1. nothing else runs, and that run has ended well
others > "$OUT/busy.txt"
BUSY=$(cat "$OUT/busy.txt")
[ -z "$BUSY" ] || stop "still running, and left alone: $(echo "$BUSY" | tr '\n' ',')"
for f in "$BASE/manifest.json" "$TOWNS/fit/epsilon.json" "$TOWNS/calib/econ_calib.arrow" "$REBUILD/fit-cache" "$FROM/data/cache"; do [ -e "$f" ] || stop "no $f"; done
[ -n "$(git -C "$WT" ls-remote --heads origin claude/1529-towns-result)" ] || stop "towns-1529.sh has pushed no result"
[ -z "$(git -C "$WT" ls-remote --heads origin "$BRANCH")" ] || stop "the branch $BRANCH is there already"
FREE=$(df -k "$HOME" | awk 'NR == 2 {print int($4 / 1048576)}')
[ "$FREE" -ge 15 ] || stop "$FREE GB free, 15 needed"

# 2. the worktree, the cache and the files
git -C "$WT" fetch --quiet origin claude/project-thread-tx4a6z || stop "cannot fetch the branch"
[ "$(git -C "$WT" show "$SHA:mac/finances-1529.sh" | shasum -a 256 | cut -d' ' -f1)" = "$(sum "$0")" ] || stop "$0 is not the script of $SHA"
TREE=$(cd "$WT/.." && pwd)/wt-1529d
[ -d "$TREE" ] || git -C "$WT" worktree add --quiet --detach "$TREE" "$SHA" || stop "no worktree $TREE"
cd "$TREE" || exit 1
# an earlier start leaves the small map, the elasticity and the fetch list
git checkout --quiet HEAD -- tests/fixtures/pack-ci crates/ceteris-trade/src/params.rs crates/ceteris-pack/config/fetch.toml
[ -z "$(git status --porcelain --untracked-files=no)" ] || stop "uncommitted changes in $TREE"
git checkout --quiet --detach "$SHA" || stop "$TREE cannot go to $SHA"
say "code $(git log -1 --format='%h %s')"
if [ ! -e data/cache ]; then
  mkdir -p data && cp -Rc "$(cd "$FROM/data/cache" && pwd -P)" data/cache || stop "cannot clone the cache"
fi
[ ! -L data ] && [ ! -L data/cache ] || stop "data of $TREE is a link to another checkout"
export CARGO_TARGET_DIR
CARGO_TARGET_DIR=$(cd "$WT" && cargo metadata --offline --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
BIN=$CARGO_TARGET_DIR/release/ceteris
MONEY=yes
without() { say "going on without the new tables: $1"; MONEY=; }
while IFS=$'\t' read -r set sha name _; do
  [ "$set" = finances ] || continue
  [ -f "$FILES/$name" ] && [ "$(sum "$FILES/$name")" = "$sha" ] || without "$name is missing or has another sha256"
done < mac/files-1974.txt
if [ -n "$MONEY" ]; then
  step test-finances 60 env CETERIS_FILES="$FILES" cargo test --release -p ceteris-pack --test optional_tables -- --ignored --nocapture finances
  grep -A 2 panicked "$OUT/test-finances.log" | cut -c1-900
  grep -q '^test result: ok. 1 passed' "$OUT/test-finances.log" || without "the test did not pass"
fi
if [ -n "$MONEY" ]; then
  grep -E '^(shadow economy|military spending|pump price|fuel used|corporate rate|VAT rate)' "$OUT/test-finances.log"
  PYTHONDONTWRITEBYTECODE=1 python3 - scripts "$FILES" > "$OUT/pins.toml" <<'PY' || without "no addresses of the OECD"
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
fi

# 3. the economic tables again, in a clone of the pack
NEW=$BASE
if [ -n "$MONEY" ]; then
  while IFS=$'\t' read -r set _ name _; do
    if [ "$set" = finances ]; then cp -c "$FILES/$name" "data/cache/$name" || stop "cannot copy $name"; fi
  done < mac/files-1974.txt
  { echo; echo "# The public finances (RFC 0578) and the fuel taxes (RFC 0582)."; cat "$OUT/pins.toml"; } >> crates/ceteris-pack/config/fetch.toml
  step build 90 cargo build --release --bin ceteris || { last build; stop "the build failed"; }
  NEW=$OUT/pack
  [ -d "$NEW" ] || cp -Rc "$BASE" "$NEW" || stop "cannot clone the pack"
  if step tables 150 "$BIN" pack build --econ-only --pack "$NEW"; then
    ODD=$(for f in "$BASE"/*.arrow; do cmp -s "$f" "$NEW/$(basename "$f")" || basename "$f"; done | tr '\n' ' ')
    ADDED=$(for f in "$NEW"/*.arrow; do [ -f "$BASE/$(basename "$f")" ] || basename "$f"; done | tr '\n' ' ')
    if [ -n "$ODD" ]; then without "other tables changed: $ODD"
    elif [ "$ADDED" != "econ_energy_wedges.arrow econ_fiscal.arrow econ_revenue.arrow econ_spending.arrow " ]; then without "added tables: $ADDED"
    else say "added tables: $ADDED; the other $(find "$BASE" -maxdepth 1 -name '*.arrow' | wc -l | tr -d ' ') are the same, byte for byte"; fi
  else
    last tables; without "the tables do not build"
  fi
fi
if [ -z "$MONEY" ]; then
  NEW=$BASE
  git checkout --quiet HEAD -- crates/ceteris-pack/config/fetch.toml
  step build-plain 90 cargo build --release --bin ceteris || { last build-plain; stop "the build failed"; }
fi

# 4. the fit at that run's distance cost, and how far that is off; the slope is the rebuild's
EPS=$(python3 -c 'import json,sys; print(repr(json.load(open(sys.argv[1]))["epsilon"]))' "$TOWNS/fit/epsilon.json")
FIT=$OUT/fit/epsilon.json
step fit 600 "$BIN" calibrate --pack "$BASE" --fit-at-epsilon "$EPS" --fit-cache "$OUT/fit-cache" --out "$OUT/fit" || { last fit; stop "no fit"; }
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
print(f"pooled distance coefficient at {eps}: {now[eps]:.9f}, in the rebuild's fit {before[eps]:.9f}, data {data:.9f}")
print(f"slope {slope:.4f} from the try at {near[0]}; the answer is about {(data - now[eps]) / slope:+.6f} away, tolerance 0.001")
sys.exit(0 if abs((data - now[eps]) / slope) <= 1e-3 else 3)
PY
RC=$?
cat "$OUT/distance.txt"
case $RC in
  0) say "the distance cost stands" ;;
  3) say "the distance cost moves, so the whole search follows"
     step fit-search 1080 "$BIN" calibrate --pack "$BASE" --fit-epsilon --fit-cache "$OUT/fit-cache" --out "$OUT/fit-search" || { last fit-search; stop "no fit"; }
     FIT=$OUT/fit-search/epsilon.json ;;
  *) stop "cannot read the tries" ;;
esac

# 5. the new elasticity, the calibration, the small map and the moves
THETA=$(python3 -c 'import json,sys; print(repr(json.load(open(sys.argv[1]))["theta2"]))' "$FIT")
say "elasticity of coal and mining $THETA"
sed -i '' "s/^pub const GOOD2_THETA_FITTED: f64 = .*;/pub const GOOD2_THETA_FITTED: f64 = $THETA;/" crates/ceteris-trade/src/params.rs
grep -n '^pub const GOOD2_THETA_FITTED' crates/ceteris-trade/src/params.rs
step rebuild 60 cargo build --release --bin ceteris || { last rebuild; stop "the second build failed"; }
step calibrate 360 "$BIN" calibrate --pack "$BASE" --epsilon-from "$FIT" --out "$OUT/calib" || { last calibrate; stop "no calibration"; }
step subset 30 "$BIN" pack subset --pack "$NEW" --out tests/fixtures/pack-ci || { last subset; stop "no small map"; }
step small-map 240 bash scripts/pack-ci.sh "$OUT/pack-ci" "" gate || last small-map
step programs 60 cargo build --release -p ceteris-pack --example calib_moves || last programs
"$CARGO_TARGET_DIR/release/examples/calib_moves" "$TOWNS/calib" "$OUT/calib" "$NEW" > "$OUT/moves.txt" 2>&1 || say "the moves are not complete"

# 6. the hand-over, committed in an index of its own
H=$OUT/handover-$(date +%m%d-%H%M%S)
mkdir -p "$H" || exit 1
cp "$FIT" "$H/epsilon.json"; cp "$NEW/manifest.json" "$H/manifest-new.json"; cp "$OUT/distance.txt" "$H/"
# the headings and the first 40 rows of each column; the whole list stays here
awk '/^==/ { n = 0 } n++ < 41' "$OUT/moves.txt" | cut -c1-300 > "$H/moves.txt"
shasum -a 256 "$NEW"/*.arrow "$OUT"/calib/*.arrow | sed -E 's#  .*/#  #' > "$H/full-digests.txt"
for f in test-finances tables; do
  if [ -f "$OUT/$f.log" ]; then cut -c1-6000 "$OUT/$f.log" > "$H/$f.log"; fi
done
{
  echo "== fit"; grep -E 'class [0-9] s_c |theta_2 ' "$OUT/fit.log" | tail -n 24
  echo "== calibration"; grep -E '^(distance cost|border friction|pass )' "$OUT/calibrate.log" | tail -n 4
  echo "== small map"; cat "$OUT/pack-ci/timings.log"
  echo "== files fetched on"; python3 -c 'import datetime as d,pathlib as p,sys; [print(d.date.fromtimestamp(f.stat().st_mtime), f.name) for f in sorted(p.Path(sys.argv[1]).iterdir())]' "$FILES"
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
build(pack): the public finances and the fuel taxes of 2000, handed over (#1529)

The small map with the two groups of tables, the fetch list with their pins,
the elasticity of coal and mining, and the reports. Not for merging: #1529
takes the files from here.

Co-Authored-By: Claude <noreply@anthropic.com>
Signed-off-by: Claude <noreply@anthropic.com>
MSG
) || stop "no commit"
unset GIT_INDEX_FILE
BAD=$(git diff --name-only HEAD "$COMMIT" | grep -vE '^(tests/fixtures/pack-ci/|handover/|crates/ceteris-trade/src/params\.rs$|crates/ceteris-pack/config/fetch\.toml$)')
[ -z "$BAD" ] || stop "the commit holds other files: $BAD"
git push --quiet origin "$COMMIT:refs/heads/$BRANCH" || stop "the push failed"
say "pushed $COMMIT to $BRANCH"
say "done${MONEY:+, with the new tables}"
