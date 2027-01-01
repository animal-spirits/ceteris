#!/usr/bin/env bash
# Ceteris #2193: the tables of the public finances (RFCs 0578 and 0721) and of the fuel taxes (RFC 0582) in the pack that main has now.
# No fit and no calibration: neither reads these tables.
#  1. It stops at once if another run of ours or a calibration is still going. It ends none.
#  2. A new worktree wt-2193 beside WT at commit SHA with a clone of the last build's cache. The files of the public finances are there
#     since December and are checked against their sha256; three small files of the World Bank are downloaded. A test reads them all.
#  3. The economic tables again, in a clone of the pack BASE. Every table there must come out the same byte for byte.
#  4. The small map from that pack, and one commit on one new branch, claude/2193-result: small map, fetch list, the four new tables, reports.
#   SHA=<commit> WT=<wt-data1529> nohup caffeinate -imsu bash budgets-2193.sh >> ~/ceteris-logs/budgets-2193.log 2>&1 &
# About an hour (an estimate). Downloads: the commit, three files of under 1 MB each, six short requests to the OECD for the addresses of its
# files. A step that prints nothing for QUIET minutes (60) or runs over its limit is stopped. Started again, it goes on from what is there.
# It deletes nothing, changes nothing in the other worktrees or packs, and never touches main. The rest is in ~/ceteris-logs/budgets-2193.
set -uo pipefail
SHA=${SHA:?the commit that holds this script} WT=${WT:?path of the worktree wt-data1529}
QUIET=${QUIET:-60} NAP=${NAP:-10} LOGS=$HOME/ceteris-logs OUT=$HOME/ceteris-logs/budgets-2193 BRANCH=claude/2193-result
FROM=$(cd "$WT/.." && pwd)/wt-1529c BASE=$LOGS/towns-1529/pack FILES=$LOGS/pack-1974/files-finances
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
for f in "$BASE/manifest.json" "$FILES" "$FROM/data/cache"; do [ -e "$f" ] || stop "no $f"; done
[ -z "$(git -C "$WT" ls-remote --heads origin "$BRANCH")" ] || stop "the branch $BRANCH is there already"
FREE=$(df -k "$HOME" | awk 'NR == 2 {print int($4 / 1048576)}')
[ "$FREE" -ge 15 ] || stop "$FREE GB free, 15 needed"

# 2. the worktree, the cache and the files
git -C "$WT" fetch --quiet origin claude/2193-mac || stop "cannot fetch the branch"
[ "$(git -C "$WT" show "$SHA:mac/budgets-2193.sh" | shasum -a 256 | cut -d' ' -f1)" = "$(sum "$0")" ] || stop "$0 is not the script of $SHA"
TREE=$(cd "$WT/.." && pwd)/wt-2193
[ -d "$TREE" ] || git -C "$WT" worktree add --quiet --detach "$TREE" "$SHA" || stop "no worktree $TREE"
cd "$TREE" || exit 1
# an earlier start leaves the small map and the fetch list
git checkout --quiet HEAD -- tests/fixtures/pack-ci crates/ceteris-pack/config/fetch.toml
[ -z "$(git status --porcelain --untracked-files=no)" ] || stop "uncommitted changes in $TREE"
git checkout --quiet --detach "$SHA" || stop "$TREE cannot go to $SHA"
say "code $(git log -1 --format='%h %s')"
if [ ! -e data/cache ]; then
  mkdir -p data && cp -Rc "$(cd "$FROM/data/cache" && pwd -P)" data/cache || stop "cannot clone the cache"
fi
[ ! -L data ] && [ ! -L data/cache ] || stop "data of $TREE is a link to another checkout"
export CARGO_TARGET_DIR PYTHONDONTWRITEBYTECODE=1
CARGO_TARGET_DIR=$(cd "$WT" && cargo metadata --offline --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
BIN=$CARGO_TARGET_DIR/release/ceteris
[ -d "$OUT/files" ] || cp -Rc "$FILES" "$OUT/files" || stop "cannot clone the files"
while IFS=$'\t' read -r sha name; do
  [ -f "$OUT/files/$name" ] && [ "$(sum "$OUT/files/$name")" = "$sha" ] || stop "$name is missing or has another sha256"
done < mac/files-2193.txt
# the oil and gas rents, which the pack reads already
for s in PETR NGAS; do cp -c "data/cache/wdi_NY.GDP.$s.RT.ZS.zip" "$OUT/files/" || stop "no rents $s in the cache"; done
cat > "$OUT/download.py" <<'PY'
import pathlib, sys, zipfile
sys.path.insert(0, sys.argv[1])
import fetch_table_sources as t
for series in ("NE.CON.GOVT.ZS", "GC.XPN.TOTL.GD.ZS", "GC.NFN.TOTL.GD.ZS"):
    path = pathlib.Path(sys.argv[2], f"wdi_{series}.zip")
    if not path.exists():
        part = path.with_suffix(".part")
        t.curl(t.urls()[path.name][1], "--output", str(part))
        assert any(n.startswith("API_") for n in zipfile.ZipFile(part).namelist()), f"{path.name} holds no data"
        part.rename(path)
    print(path.name, path.stat().st_size, "bytes")
PY
step download 20 python3 "$OUT/download.py" scripts "$OUT/files" || { last download; stop "a download failed"; }
cat "$OUT/download.log"
step test-finances 60 env CETERIS_FILES="$OUT/files" cargo test --release -p ceteris-pack --test optional_tables -- --ignored --nocapture finances
grep -A 2 panicked "$OUT/test-finances.log" | cut -c1-900
grep -q '^test result: ok. 1 passed' "$OUT/test-finances.log" || { last test-finances; stop "the test did not pass"; }
python3 - scripts "$OUT/files" > "$OUT/pins.toml" <<'PY' || stop "no addresses of the OECD"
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
[ "$(grep -c '^\[\[file\]\]' "$OUT/pins.toml")" = 26 ] || stop "$(grep -c '^\[\[file\]\]' "$OUT/pins.toml") files in the fetch list, 26 wanted"

# 3. the economic tables again, in a clone of the pack
sed -n 's/^name = "\(.*\)"$/\1/p' "$OUT/pins.toml" > "$OUT/names.txt"
while read -r name; do cp -c "$OUT/files/$name" "data/cache/$name" || stop "cannot copy $name"; done < "$OUT/names.txt"
{ echo; echo "# The public finances (RFCs 0578 and 0721) and the fuel taxes (RFC 0582)."; sed '$d' "$OUT/pins.toml"; } >> crates/ceteris-pack/config/fetch.toml
step build 90 cargo build --release --bin ceteris || { last build; stop "the build failed"; }
NEW=$OUT/pack
[ -d "$NEW" ] || cp -Rc "$BASE" "$NEW" || stop "cannot clone the pack"
step tables 150 "$BIN" pack build --econ-only --pack "$NEW" || { last tables; stop "the tables do not build"; }
ODD=$(for f in "$BASE"/*.arrow; do cmp -s "$f" "$NEW/$(basename "$f")" || basename "$f"; done | tr '\n' ' ')
ADDED=$(for f in "$NEW"/*.arrow; do [ -f "$BASE/$(basename "$f")" ] || basename "$f"; done | tr '\n' ' ')
[ -z "$ODD" ] || stop "other tables changed: $ODD"
[ "$ADDED" = "$ADDED_WANTED" ] || stop "added tables: $ADDED"
say "added tables: $ADDED; the other $(find "$BASE" -maxdepth 1 -name '*.arrow' | wc -l | tr -d ' ') are the same, byte for byte"

# 4. the small map and the hand-over, committed in an index of its own
step subset 30 "$BIN" pack subset --pack "$NEW" --out tests/fixtures/pack-ci || { last subset; stop "no small map"; }
git status --porcelain --untracked-files=all tests/fixtures/pack-ci > "$OUT/small-map.txt"
say "small map: $(tr '\n' ',' < "$OUT/small-map.txt")"
H=$OUT/handover-$(date +%m%d-%H%M%S)
mkdir -p "$H" || exit 1
cp "$NEW/manifest.json" "$H/manifest-new.json"
cp "$OUT/small-map.txt" "$H/"
for t in $ADDED_WANTED; do cp "$NEW/$t" "$H/full-$t"; done
shasum -a 256 "$NEW"/*.arrow | sed -E 's#  .*/#  #' > "$H/full-digests.txt"
for f in test-finances tables subset; do cut -c1-6000 "$OUT/$f.log" > "$H/$f.log"; done
python3 -c 'import datetime as d,pathlib as p,sys; [print(d.date.fromtimestamp(f.stat().st_mtime), f.name) for f in sorted(p.Path(sys.argv[1]).iterdir())]' "$OUT/files" > "$H/fetched-on.txt"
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
git add -A -f -- tests/fixtures/pack-ci crates/ceteris-pack/config/fetch.toml || stop "cannot add the small map"
for f in "$H"/*; do
  git update-index --add --cacheinfo "100644,$(git hash-object -w "$f"),handover/$(basename "$f")" || stop "cannot add $f"
done
export GIT_AUTHOR_NAME=Claude GIT_AUTHOR_EMAIL=noreply@anthropic.com GIT_COMMITTER_NAME=Claude GIT_COMMITTER_EMAIL=noreply@anthropic.com
COMMIT=$(git commit-tree "$(git write-tree)" -p HEAD -F - <<'MSG'
build(pack): the public finances and the fuel taxes of 2000, handed over (#2193)

The small map with the four new tables, the fetch list with their pins, the
tables of the full pack and the reports. Not for merging: #2193 takes the files
from here.

Co-Authored-By: Claude <noreply@anthropic.com>
Signed-off-by: Claude <noreply@anthropic.com>
MSG
) || stop "no commit"
unset GIT_INDEX_FILE
BAD=$(git diff --name-only HEAD "$COMMIT" | grep -vE '^(tests/fixtures/pack-ci/|handover/|crates/ceteris-pack/config/fetch\.toml$)')
[ -z "$BAD" ] || stop "the commit holds other files: $BAD"
git push --quiet origin "$COMMIT:refs/heads/$BRANCH" || stop "the push failed"
say "pushed $COMMIT to $BRANCH"
say "done"
