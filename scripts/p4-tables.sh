#!/usr/bin/env bash
# What two issues of the population model need from files that only the Mac can reach. About a minute, and it changes nothing in WT.
# 1. #2045: births per woman and mothers' mean age from 1950 to 2015 by country, from the United Nations' file in data/cache.
# 2. #2227: the licence of Yildiz and Abel (2026), who moves by age, sex and schooling, and the list of their files.
#
#   WT=<worktree with data/cache> bash scripts/p4-tables.sh
set -uo pipefail
OUT=${OUT:-$HOME/ceteris-logs/p4-tables/$(date +%m%d-%H%M%S)}
mkdir -p "$OUT"
file=$(find "${WT:?path of a worktree with data/cache}/data/cache/" -name '*Demographic_Indicators_Medium*.csv.gz' | head -n 1)
echo "== births and mothers' age, ${file:-no file}"
[ -z "$file" ] || python3 - "$file" <<'PY'
import csv, gzip, sys
years = range(1950, 2016, 5)
rows = {}
for r in csv.DictReader(gzip.open(sys.argv[1], "rt", encoding="utf-8-sig")):
    y = int(float(r["Time"]))
    if r["ISO3_code"] and y in years:
        rows.setdefault(r["ISO3_code"], {})[y] = (float(r["TPopulation1July"]), float(r["TFR"]), float(r["MAC"]))
for c, v in sorted(rows.items()):
    print(c, round(v[2000][0]), *(f"{v[y][1]:.2f}" for y in years), *(f"{v[y][2]:.2f}" for y in years))
PY
echo "== who moves, zenodo.org/records/20814220"
curl -fsSL --max-time 120 https://zenodo.org/api/records/20814220 -o "$OUT/record.json" && python3 - "$OUT/record.json" <<'PY'
import json, sys
r = json.load(open(sys.argv[1]))
print("licence", r["metadata"].get("license"), "access", r["metadata"].get("access_right"), "version", r["metadata"].get("version"))
for f in r["files"]:
    print(f["key"], f["size"], f["checksum"])
PY
echo "done, $OUT"
