#!/usr/bin/env bash
# What three issues of the population model need from files that only the Mac can reach. About two minutes, and it changes nothing in WT.
# 1. #2045: births per woman and mothers' mean age from 1950 to 2015 by country, from the United Nations' file in data/cache.
# 2. #2227: the licence of Yildiz and Abel (2026), who moves by age, sex and schooling, and the list of their files.
# 3. #2226 and #2224: people of 20 to 39 by schooling in 2000, 2005, 2010 and 2015, from the reconstruction in data/cache that the
#    pack's people of 2000 come from.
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
file=$(find "$WT/data/cache/" -name 'BPJresult_AGE_V01.csv' | head -n 1)
echo "== schooling at 20 to 39, UN code of the country, then for 2000, 2005, 2010 and 2015 the share with some primary, lower secondary and higher school or more, ${file:-no file}"
[ -z "$file" ] || python3 - "$file" <<'PY'
import csv, sys
years = ("2000", "2005", "2010", "2015")
people = {}
for r in csv.DictReader(open(sys.argv[1], encoding="utf-8-sig")):
    if r["Time"] in years and r["sex"].lower() in "mf" and r["edu"] != "total" and 20 <= int(r["agest"]) < 40:
        level = int(r["edu"][1:])
        of = people.setdefault(r["region"], {y: [0.0] * 4 for y in years})[r["Time"]]
        for k, least in enumerate((1, 2, 4, 6)):
            of[k] += float(r["pop"]) * (level >= least)
for c, v in sorted(people.items()):
    print(c, *(f"{100 * v[y][k] / v[y][0]:.1f}" for y in years if v[y][0] for k in (1, 2, 3)))
PY
echo "done, $OUT"
