#!/usr/bin/env bash
# Prints Canada's GDP by province and industry of 2000 from the zip that measure-1974.sh downloaded. Changes nothing.
Z=$(ls -t "$HOME"/ceteris-logs/data-1529/measure-*/36100402-eng.zip | head -1)
[ -f "$Z" ] || { echo "no zip"; exit 1; }
python3 - "$Z" <<'P'
import csv, io, sys, zipfile
rows = csv.DictReader(io.TextIOWrapper(zipfile.ZipFile(sys.argv[1]).open("36100402.csv"), encoding="utf-8-sig"))
ind = "North American Industry Classification System (NAICS)"
keep = {f"[{k}]": k for k in ("T001", "21", "211", "213", "22", "23", "31-33")}
out, kinds = {}, set()
for r in rows:
    code = r[ind].strip().split(" ")[-1]
    kinds.add(r["Prices"])
    if r["REF_DATE"][:4] == "2000" and code in keep:
        out.setdefault((r["Prices"], r["GEO"]), {})[keep[code]] = r["VALUE"]
print("prices:", sorted(kinds))
print("\t".join(["prices", "place", *keep.values()]))
for (p, g), v in sorted(out.items()):
    print("\t".join([p, g, *(v.get(k, "") for k in keep.values())]))
P
