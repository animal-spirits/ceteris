#!/usr/bin/env bash
# The tables of the public finances (RFC 0578) and of the fuel taxes (RFC 0582) for a pack that the rebuild of #1974 made without them.
#  1. A new worktree wt-finances beside FROM, at FROM's commit, with the readers of FIX laid over it and a clone of FROM's cache.
#  2. The encoding of each text file, then the test that reads all of them. If it does not pass, the script ends here.
#  3. The economic tables again, in a clone of the pack BASE: each table of BASE must come out the same, byte for byte.
#  4. That the new tables do not reach the trade fit: the fit started on the new pack finds the finished tries of the rebuild.
#  5. The small map with the new tables, and one commit on one new branch, claude/finances-result: small map, fetch list, reports.
#   FROM=<wt-1974> TARGET=<its cargo target> FIX=<commit> nohup caffeinate -imsu bash finance-tables.sh > ~/ceteris-logs/finance-tables.log 2>&1 &
# Under an hour (an estimate). Six short requests to the OECD, for the addresses of its files, and nothing else is downloaded. Started
# again, it goes on from what is there. It deletes nothing, changes nothing in FROM or BASE, and never touches main.
set -uo pipefail
FROM=${FROM:?the worktree of the rebuild} FIX=${FIX:?the commit on main with the readers} TARGET=${TARGET:?the cargo target of the rebuild}
LOGS=$HOME/ceteris-logs REBUILD=$HOME/ceteris-logs/pack-1974 OUT=$HOME/ceteris-logs/finance-tables BRANCH=claude/finances-result
FILES=$REBUILD/files-finances LIST=$FROM/mac/files-1974.txt
# the pack that the rebuild took further: with the other optional tables, or without
BASE=${BASE:-$REBUILD/$(sed -n 's/.* pack used: //p' "$LOGS/rebuild-1974.log" | tail -n 1)}
READERS="Cargo.lock crates/ceteris-pack/Cargo.toml crates/ceteris-pack/src/econ/fiscal.rs crates/ceteris-pack/src/read/fiscal.rs"
say() { echo "$(date -u +%H:%M:%SZ) $1"; }
stop() { say "stopped, nothing pushed: $1"; exit 1; }
# step NAME COMMAND...: the command with its log and its minutes
step() {
  local name=$1 start=$SECONDS rc; shift
  "$@" > "$OUT/$name.log" 2>&1; rc=$?
  say "$name exit $rc after $(((SECONDS - start) / 60)) min"
  [ "$rc" -eq 0 ] || tail -n 20 "$OUT/$name.log" | cut -c1-300
  return "$rc"
}
sum() { shasum -a 256 "$1" | cut -d' ' -f1; }

! pgrep -f 'bash .*rebuild-1974\.sh' > /dev/null || stop "the rebuild is still running"
for f in "$BASE/manifest.json" "$LIST" "$FROM/data/cache"; do [ -e "$f" ] || stop "no $f"; done
[ -z "$(git -C "$FROM" ls-remote --heads origin "$BRANCH")" ] || stop "the branch $BRANCH is there already"
mkdir -p "$OUT"

# 1. the worktree, the readers, the cache and the files
git -C "$FROM" fetch --quiet origin main || stop "cannot fetch main"
AT=$(git -C "$FROM" rev-parse HEAD) TREE=$(cd "$FROM/.." && pwd)/wt-finances
[ -d "$TREE" ] || git -C "$FROM" worktree add --quiet --detach "$TREE" "$AT" || stop "no worktree $TREE"
cd "$TREE" || exit 1
[ "$(git rev-parse HEAD)" = "$AT" ] || stop "$TREE is not at $AT"
git checkout --quiet HEAD -- . || stop "cannot reset the files of $TREE"
# shellcheck disable=SC2086
git diff "$FIX^" "$FIX" -- $READERS | git apply || stop "the readers of $FIX do not fit $AT"
say "code $(git log -1 --format='%h %s'), readers of $(git log -1 --format=%h "$FIX")"
if [ ! -e data/cache ]; then
  mkdir -p data && cp -Rc "$(cd "$FROM/data/cache" && pwd -P)" data/cache || stop "cannot clone the cache"
fi
[ ! -L data ] && [ ! -L data/cache ] || stop "data of $TREE is a link to another checkout"
NAMES=
while IFS=$'\t' read -r set sha name _; do
  [ "$set" = finances ] || continue
  [ -f "$FILES/$name" ] && [ "$(sum "$FILES/$name")" = "$sha" ] || stop "$name is missing or has another sha256"
  cp -c "$FILES/$name" "data/cache/$name" || stop "cannot copy $name"
  NAMES="$NAMES $name"
done < "$LIST"
export CARGO_TARGET_DIR=$TARGET

# 2. the encodings, and the test on the real files
# shellcheck disable=SC2086
(cd "$FILES" && python3 -I - $NAMES) <<'PY'
import collections, sys, zipfile
for name in sys.argv[1:]:
    if name.endswith(".xlsx"):
        continue
    if name.endswith(".zip"):
        with zipfile.ZipFile(name) as z:
            texts = [(f"{name}: {m}", z.read(m)) for m in z.namelist() if m.startswith("API_")]
    else:
        texts = [(name, open(name, "rb").read())]
    for what, data in texts:
        try:
            data.decode("utf-8")
            continue
        except UnicodeDecodeError:
            pass
        odd = collections.Counter(b for b in data if b > 127)
        print(f"{what} is not UTF-8:", " ".join(f"{b:02x}x{n}" for b, n in odd.most_common(12)))
        lines = [l for l in data.splitlines() if any(b > 127 for b in l) and l.split()[:1] and l.split()[0].isdigit()]
        for line in lines[:12]:
            print("  ", ascii(line)[:160])
PY
step test env CETERIS_FILES="$FILES" cargo test --release -p ceteris-pack --test optional_tables -- --ignored --nocapture finances
grep -E 'economies$' "$OUT/test.log" | grep -vE ' [A-Z0-9_.]+: ' | cut -c1-120
grep -q '^test result: ok. 1 passed' "$OUT/test.log" || stop "the test did not pass"

# 3. the economic tables again, in a clone of the pack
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
# FROM's list has the pins of the other optional tables
{ git show "HEAD:crates/ceteris-pack/config/fetch.toml"; echo; echo "# The public finances (RFC 0578) and the fuel taxes (RFC 0582)."; cat "$OUT/pins.toml"; } > crates/ceteris-pack/config/fetch.toml
NEW=$OUT/pack
[ -d "$NEW" ] || cp -Rc "$BASE" "$NEW" || stop "cannot clone the pack"
step build cargo build --release --bin ceteris || stop "the build failed"
BIN=$TARGET/release/ceteris
step tables "$BIN" pack build --econ-only --pack "$NEW" || stop "the tables do not build"
ODD=$(for f in "$BASE"/*.arrow; do cmp -s "$f" "$NEW/$(basename "$f")" || basename "$f"; done | tr '\n' ' ')
ADDED=$(for f in "$NEW"/*.arrow; do [ -f "$BASE/$(basename "$f")" ] || basename "$f"; done | tr '\n' ' ')
[ -z "$ODD" ] || stop "other tables changed: $ODD"
[ -n "$ADDED" ] || stop "no table was added"
say "added tables: $ADDED; the other $(find "$BASE" -maxdepth 1 -name '*.arrow' | wc -l | tr -d ' ') are the same, byte for byte"

# 4. the trade fit does not read them
if [ -d "$REBUILD/fit-cache" ]; then
  "$BIN" calibrate --pack "$NEW" --fit-epsilon --fit-cache "$REBUILD/fit-cache" --out "$OUT/fit" > "$OUT/fit.log" 2>&1 &
  P=$! HITS=0
  for _ in $(seq 120); do
    sleep 10
    HITS=$(grep -c 'trial from the cache' "$OUT/fit.log")
    if [ "$HITS" -ge 1 ] || ! kill -0 "$P" 2> /dev/null; then break; fi
  done
  kill "$P" 2> /dev/null; wait "$P" 2> /dev/null
  [ "$HITS" -ge 1 ] || stop "the fit read no finished try, so the new tables may reach it"
  say "the fit reads the finished tries of the rebuild: the new tables do not reach it"
fi

# 5. the small map and the hand-over, committed in an index of its own
step subset "$BIN" pack subset --pack "$NEW" --out tests/fixtures/pack-ci || stop "no small map"
H=$OUT/handover-$(date +%m%d-%H%M%S)
mkdir -p "$H" || exit 1
for f in test tables; do cut -c1-600 "$OUT/$f.log" > "$H/$f.log"; done
cp "$NEW/manifest.json" "$H/manifest.json"
(cd "$NEW" && shasum -a 256 ./*.arrow) > "$H/digests.txt"
# the repository is public: no path or name of this Mac goes into it
for f in "$H"/*; do
  sed "s#$HOME#~#g" "$f" > "$OUT/plain.tmp" && cat "$OUT/plain.tmp" > "$f"
  ! grep -qE "/Users/|\b$(id -un)\b" "$f" || stop "$f names this Mac"
done
export GIT_INDEX_FILE=$H.index
git read-tree HEAD || stop "no index"
git add -A -f -- tests/fixtures/pack-ci crates/ceteris-pack/config/fetch.toml || stop "cannot add the small map"
for f in "$H"/*; do
  git update-index --add --cacheinfo "100644,$(git hash-object -w "$f"),handover/$(basename "$f")" || stop "cannot add $f"
done
export GIT_AUTHOR_NAME=Claude GIT_AUTHOR_EMAIL=noreply@anthropic.com GIT_COMMITTER_NAME=Claude GIT_COMMITTER_EMAIL=noreply@anthropic.com
COMMIT=$(git commit-tree "$(git write-tree)" -p HEAD -F - <<'MSG'
build(pack): the public finances and the fuel taxes of 2000, handed over

The small map with the two groups of tables, the fetch list with their pins,
and the reports. Not for merging: a pull request takes the files from here.

Co-Authored-By: Claude <noreply@anthropic.com>
Signed-off-by: Claude <noreply@anthropic.com>
MSG
) || stop "no commit"
unset GIT_INDEX_FILE
git push --quiet origin "$COMMIT:refs/heads/$BRANCH" || stop "the push failed"
say "pushed $COMMIT to $BRANCH"
say "done"
