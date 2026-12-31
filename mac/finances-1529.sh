#!/usr/bin/env bash
# Ceteris #1529: the tables of the public finances (RFC 0578) and of the fuel taxes (RFC 0582) in the pack that towns-1529.sh made
# without them. No new fit.
#  1. It stops at once if another run of ours or a calibration is still going, or if towns-1529.sh has not pushed its result. It ends none.
#  2. A new worktree wt-1529d beside WT at commit SHA, which may differ from the commit of that run only in the readers of these tables.
#     A clone of its cache; the files checked against their sha256, then read by the test. If it does not pass, the script ends here.
#  3. The economic tables again, in a clone of that run's pack. Every table there must come out the same byte for byte.
#  4. That the new tables do not reach the trade fit: the same fit on the new pack finds the finished try of that run, and is ended there.
#  5. The small map with its trade gate at that run's elasticity.
#  6. One commit on one new branch, claude/finances-result: small map, elasticity, fetch list, and the reports in handover/.
#   SHA=<commit> WT=<wt-data1529> nohup caffeinate -imsu bash finances-1529.sh >> ~/ceteris-logs/finances-1529.log 2>&1 &
# Under an hour (an estimate). Six short requests to the OECD for the addresses of its files; nothing else is downloaded but the commit. A
# step that prints nothing for QUIET minutes (90) or runs over its limit is stopped. Started again, it goes on from what is there. It
# deletes nothing, changes nothing in the other worktrees, packs or the fit's tries, and never touches main. The rest is in
# ~/ceteris-logs/finances-1529.
set -uo pipefail
SHA=${SHA:?the commit that holds this script} WT=${WT:?path of the worktree wt-data1529}
QUIET=${QUIET:-90} NAP=${NAP:-10} LOGS=$HOME/ceteris-logs OUT=$HOME/ceteris-logs/finances-1529 BRANCH=claude/finances-result
TOWNS=$LOGS/towns-1529 FROM=$(cd "$WT/.." && pwd)/wt-1529c BASE=$LOGS/towns-1529/pack FILES=$LOGS/pack-1974/files-finances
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
FIT=$TOWNS/fit/epsilon.json SEARCH=(--fit-at-epsilon)
if [ -f "$TOWNS/fit-search/epsilon.json" ]; then FIT=$TOWNS/fit-search/epsilon.json SEARCH=(--fit-epsilon); fi
for f in "$BASE/manifest.json" "$FIT" "$TOWNS/calib/econ_calib.arrow" "$FROM/data/cache"; do [ -e "$f" ] || stop "no $f"; done
[ -n "$(git -C "$WT" ls-remote --heads origin claude/1529-towns-result)" ] || stop "towns-1529.sh has pushed no result"
[ -z "$(git -C "$WT" ls-remote --heads origin "$BRANCH")" ] || stop "the branch $BRANCH is there already"
FREE=$(df -k "$HOME" | awk 'NR == 2 {print int($4 / 1048576)}')
[ "$FREE" -ge 15 ] || stop "$FREE GB free, 15 needed"

# 2. the worktree, the cache and the files
git -C "$WT" fetch --quiet origin claude/project-thread-tx4a6z || stop "cannot fetch the branch"
[ "$(git -C "$WT" show "$SHA:mac/finances-1529.sh" | shasum -a 256 | cut -d' ' -f1)" = "$(sum "$0")" ] || stop "$0 is not the script of $SHA"
AT=$(git -C "$FROM" rev-parse HEAD) TREE=$(cd "$WT/.." && pwd)/wt-1529d
ODD=$(git -C "$WT" diff --name-only "$AT" "$SHA" | grep -vE '^(crates/ceteris-pack/(src/(read|econ)/fiscal\.rs|tests/(fiscal|optional_tables)\.rs|config/shadow_names\.toml)|mac/.*|rfcs/.*|specs?/.*|CHANGELOG\.md)$')
[ -z "$ODD" ] || stop "$SHA changes more than the readers since $AT: $(echo "$ODD" | tr '\n' ' ')"
[ -d "$TREE" ] || git -C "$WT" worktree add --quiet --detach "$TREE" "$SHA" || stop "no worktree $TREE"
cd "$TREE" || exit 1
[ "$(git rev-parse HEAD)" = "$(git rev-parse "$SHA")" ] || stop "$TREE is not at $SHA"
# an earlier start leaves the small map, the elasticity and the fetch list
git checkout --quiet HEAD -- tests/fixtures/pack-ci crates/ceteris-trade/src/params.rs crates/ceteris-pack/config/fetch.toml
[ -z "$(git status --porcelain --untracked-files=no)" ] || stop "uncommitted changes in $TREE"
say "code $(git log -1 --format='%h %s')"
if [ ! -e data/cache ]; then
  mkdir -p data && cp -Rc "$(cd "$FROM/data/cache" && pwd -P)" data/cache || stop "cannot clone the cache"
fi
[ ! -L data ] && [ ! -L data/cache ] || stop "data of $TREE is a link to another checkout"
export CARGO_TARGET_DIR
CARGO_TARGET_DIR=$(cd "$WT" && cargo metadata --offline --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
BIN=$CARGO_TARGET_DIR/release/ceteris
while IFS=$'\t' read -r set sha name _; do
  [ "$set" = finances ] || continue
  [ -f "$FILES/$name" ] && [ "$(sum "$FILES/$name")" = "$sha" ] || stop "$name is missing or has another sha256"
done < mac/files-1974.txt
step test-finances 60 env CETERIS_FILES="$FILES" cargo test --release -p ceteris-pack --test optional_tables -- --ignored --nocapture finances
grep -A 2 panicked "$OUT/test-finances.log" | cut -c1-900
grep -q '^test result: ok. 1 passed' "$OUT/test-finances.log" || stop "the test did not pass"
grep -E '^(shadow economy|military spending|pump price|fuel used|corporate rate|VAT rate)' "$OUT/test-finances.log"
PYTHONDONTWRITEBYTECODE=1 python3 - scripts "$FILES" > "$OUT/pins.toml" <<'PY' || stop "no addresses of the OECD"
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
while IFS=$'\t' read -r set _ name _; do
  if [ "$set" = finances ]; then cp -c "$FILES/$name" "data/cache/$name" || stop "cannot copy $name"; fi
done < mac/files-1974.txt
{ echo; echo "# The public finances (RFC 0578) and the fuel taxes (RFC 0582)."; cat "$OUT/pins.toml"; } >> crates/ceteris-pack/config/fetch.toml

# 3. the economic tables again, in a clone of the pack
step build 90 cargo build --release --bin ceteris || { last build; stop "the build failed"; }
NEW=$OUT/pack
[ -d "$NEW" ] || cp -Rc "$BASE" "$NEW" || stop "cannot clone the pack"
step tables 150 "$BIN" pack build --econ-only --pack "$NEW" || { last tables; stop "the tables do not build"; }
ODD=$(for f in "$BASE"/*.arrow; do cmp -s "$f" "$NEW/$(basename "$f")" || basename "$f"; done | tr '\n' ' ')
ADDED=$(for f in "$NEW"/*.arrow; do [ -f "$BASE/$(basename "$f")" ] || basename "$f"; done | tr '\n' ' ')
[ -z "$ODD" ] || stop "other tables changed: $ODD"
[ "$ADDED" = "econ_energy_wedges.arrow econ_fiscal.arrow econ_revenue.arrow econ_spending.arrow " ] || stop "added tables: $ADDED"
say "added tables: $ADDED; the other $(find "$BASE" -maxdepth 1 -name '*.arrow' | wc -l | tr -d ' ') are the same, byte for byte"

# 4. the trade fit does not read them. The commit has the elasticity that the fit of that run began from
[ -d "$OUT/fit-cache" ] || cp -Rc "$TOWNS/fit-cache" "$OUT/fit-cache" || stop "cannot clone the tries"
if [ "${SEARCH[0]}" = --fit-at-epsilon ]; then SEARCH+=("$(python3 -c 'import json,sys; print(repr(json.load(open(sys.argv[1]))["epsilon"]))' "$FIT")"); fi
"$BIN" calibrate --pack "$NEW" "${SEARCH[@]}" --fit-cache "$OUT/fit-cache" --out "$OUT/fit" > "$OUT/fit.log" 2>&1 &
P=$! HITS=0
for _ in $(seq 120); do
  sleep "$NAP"
  HITS=$(grep -c 'trial from the cache' "$OUT/fit.log")
  if [ "$HITS" -ge 1 ] || ! kill -0 "$P" 2> /dev/null; then break; fi
done
kill "$P" 2> /dev/null; wait "$P" 2> /dev/null
[ "$HITS" -ge 1 ] || { last fit; stop "the fit read no finished try, so the new tables may reach it"; }
say "the fit reads the finished try of that run: the new tables do not reach it"

# 5. the small map with its trade gate, at that run's elasticity
THETA=$(python3 -c 'import json,sys; print(repr(json.load(open(sys.argv[1]))["theta2"]))' "$FIT")
sed -i '' "s/^pub const GOOD2_THETA_FITTED: f64 = .*;/pub const GOOD2_THETA_FITTED: f64 = $THETA;/" crates/ceteris-trade/src/params.rs
grep -n '^pub const GOOD2_THETA_FITTED' crates/ceteris-trade/src/params.rs
step subset 30 "$BIN" pack subset --pack "$NEW" --out tests/fixtures/pack-ci || { last subset; stop "no small map"; }
step small-map 240 bash scripts/pack-ci.sh "$OUT/pack-ci" "" gate || last small-map

# 6. the hand-over, committed in an index of its own
H=$OUT/handover-$(date +%m%d-%H%M%S)
mkdir -p "$H" || exit 1
cp "$NEW/manifest.json" "$H/manifest-new.json"
shasum -a 256 "$NEW"/*.arrow "$TOWNS"/calib/*.arrow | sed -E 's#  .*/#  #' > "$H/full-digests.txt"
for f in test-finances tables; do cut -c1-600 "$OUT/$f.log" > "$H/$f.log"; done
cp "$OUT/pack-ci/timings.log" "$H/small-map.log"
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
say "done"
