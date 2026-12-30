#!/usr/bin/env bash
# Ceteris #1974 and #1975, before the one rebuild: two measurements that decide how factories are placed where no accounts exist.
#  1. It reads the new pack and its source files on this Mac and writes, for every province, its output by good, the gridded GDP
#     and DOSE's industry, and for every country the oil and gas extraction in the input-output table.
#  2. It downloads one public file, GDP by industry and province of Statistics Canada (Open Government Licence), and cuts it to 1997-2001.
#  3. It pushes ONE commit to ONE new branch, claude/1974-proxies, folder sources-2000b/. Nobody merges that branch.
#   WT=<wt-data1529> bash measure-1974.sh
# 10 to 30 minutes. It changes no pack and no source file, deletes nothing, never touches main or another branch. It adds one untracked
# file to WT, crates/ceteris-pack/examples/province_proxies.rs, and writes the rest to ~/ceteris-logs/data-1529/measure-<time>.
set -uo pipefail
WT=${WT:?path of the worktree wt-data1529}
FROM=claude/project-thread-tx4a6z LOGS=$HOME/ceteris-logs/data-1529 BRANCH=claude/1974-proxies
NEW=${NEW:-$LOGS/pack} CACHE=${CACHE:-$WT/data/cache} OUT=$LOGS/measure-$(date +%m%d-%H%M%S)
say() { echo "$(date -u +%H:%M:%SZ) $1"; }
stop() { say "stopped, nothing pushed: $1"; exit 1; }
others() { ps -axo command= | grep -E 'sh [^ ]*(mac|p4b|p5b|calib|speed|data|stop|full|explain|province)-[^ ]*\.sh$'; }
cd "$WT" || exit 1
for f in "$NEW/econ_provinces.arrow" "$NEW/cells.arrow" "$CACHE/DOSE_V2.14.csv" "$CACHE/kummu_gdp_ppp_2000_5arcmin.tif"; do [ -f "$f" ] || stop "no $f"; done
[ -z "$(git ls-remote --heads origin "$BRANCH")" ] || stop "the branch $BRANCH is there already"
until [ -z "$(others)" ]; do
  [ "$SECONDS" -lt 21600 ] || stop "another run has not ended: $(others | head -1)"
  sleep 30
done
H=$OUT/files
mkdir -p "$H" crates/ceteris-pack/examples || exit 1
git fetch --quiet origin "$FROM" || stop "cannot fetch $FROM"
git show "FETCH_HEAD:crates/ceteris-pack/examples/province_proxies.rs" > crates/ceteris-pack/examples/province_proxies.rs || stop "no program"
TARGET=$(cargo metadata --offline --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
say "build the small program"
cargo build --offline --release -p ceteris-pack --example province_proxies > "$OUT/build.log" 2>&1 || { tail -n 20 "$OUT/build.log"; stop "it does not build"; }
say "measure"
"$TARGET/release/examples/province_proxies" "$NEW" "$CACHE" "$H" > "$OUT/measure.log" 2>&1 || { tail -n 10 "$OUT/measure.log"; stop "the measurement failed"; }
say "download 36100402-eng.zip"
curl -fsSL --proto '=https' --proto-redir '=https' --retry 3 -m 1800 -A ceteris-packs -o "$OUT/36100402-eng.zip" \
  https://www150.statcan.gc.ca/n1/tbl/csv/36100402-eng.zip || say "the Canadian file did not come"
{
  [ -f "$OUT/36100402-eng.zip" ] && echo "$(shasum -a 256 "$OUT/36100402-eng.zip" | cut -d' ' -f1) $(wc -c < "$OUT/36100402-eng.zip" | tr -d ' ') 36100402-eng.zip"
  python3 - "$OUT/36100402-eng.zip" "$H/statcan-gdp-by-province.tsv" <<'PY'
# GDP by industry and province of Canada, the aggregates only, 1997 to 2001.
import csv, io, sys, zipfile
try:
    z = zipfile.ZipFile(sys.argv[1])
    rows = csv.DictReader(io.TextIOWrapper(z.open("36100402.csv"), encoding="utf-8-sig"))
    ind = next(h for h in rows.fieldnames if "NAICS" in h)
    print("columns:", " | ".join(rows.fieldnames))
    keep = ("[T001]", "[11]", "[21]", "[211]", "[213]", "[22]", "[23]", "[31-33]")
    n = 0
    with open(sys.argv[2], "w", encoding="utf-8", newline="") as f:
        w = csv.writer(f, delimiter="\t", lineterminator="\n")
        w.writerow(["year", "place", "value_type", "industry", "value"])
        for r in rows:
            if "1997" <= r["REF_DATE"][:4] <= "2001" and r[ind].strip().endswith(keep):
                w.writerow([r["REF_DATE"], r["GEO"], r["Value"], r[ind], r["VALUE"]])
                n += 1
    print(n, "rows of Canada")
except Exception as e:
    print("Canada: NOT THERE,", type(e).__name__, str(e)[:200])
PY
} > "$H/files.txt" 2>&1
cat > "$H/README.md" <<'MD'
# Province proxies and Canadian accounts, for the check of RFC 0690

Not for merging. `files.txt` has the digest of the Canadian file as it came.

- provinces-all.tsv, extraction.tsv: computed from the pack of #1529 (OECD ICIO, WorldPop, Kummu et al., DOSE V2.14, Global Energy
  Monitor, Natural Earth)
- statcan-gdp-by-province.tsv: Statistics Canada, table 36-10-0402-01, Open Government Licence - Canada
MD
for f in "$H"/*; do sed "s#$HOME#~#g" "$f" > "$OUT/plain" && cat "$OUT/plain" > "$f"; done
! grep -rqE "/Users/" "$H" || stop "a path of this Mac is in the files"
[ "$(du -sk "$H" | cut -f1)" -le 20000 ] || stop "the files are over 20 MB"
[ "$(wc -l < "$H/provinces-all.tsv")" -gt 4000 ] || stop "too few provinces"

# the commit is made in an index of its own, so WT keeps its state
export GIT_INDEX_FILE=$OUT/index
git read-tree HEAD || stop "no index"
for f in "$H"/*; do
  git update-index --add --cacheinfo "100644,$(git hash-object -w "$f"),sources-2000b/$(basename "$f")" || stop "cannot add $f"
done
export GIT_AUTHOR_NAME=Claude GIT_AUTHOR_EMAIL=noreply@anthropic.com GIT_COMMITTER_NAME=Claude GIT_COMMITTER_EMAIL=noreply@anthropic.com
COMMIT=$(git commit-tree "$(git write-tree)" -p HEAD -F - <<'MSG'
build(pack): province proxies of 2000, handed over (#1974, #1975)

For the check of RFC 0690. Not for merging.

Co-Authored-By: Claude <noreply@anthropic.com>
Signed-off-by: Claude <noreply@anthropic.com>
MSG
) || stop "no commit"
unset GIT_INDEX_FILE
BAD=$(git diff --name-only HEAD "$COMMIT" | grep -v '^sources-2000b/')
[ -z "$BAD" ] || stop "the commit holds other files: $BAD"
git push --quiet origin "$COMMIT:refs/heads/$BRANCH" || stop "the push failed"
say "pushed $COMMIT to $BRANCH"
cat "$H/files.txt"
(cd "$H" && wc -l ./*)
say "done"
