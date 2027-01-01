"""The figures behind the 2000 budgets of every country, for Ceteris #2193, as one CSV on a branch of its own.

python3 -I budget-values.py DIR REPO OUT
DIR is the folder with the files of the public finances, REPO a checkout of the repository, OUT a folder that this makes.

1. It reads the files in DIR and keeps the annual values of 1994 to 2001: series, country, year, value.
2. It fetches 14 series of the World Bank's World Development Indicators and the licence that the World Bank states for each. A series whose
   licence is not CC BY-4.0 is left out.
3. It writes OUT/budget-values.csv.gz and OUT/summary.txt and pushes both as one commit without a parent to the new branch
   claude/2193-values. It stops if that branch is there. The checkout, its branches and its files stay as they are.

All sources are under CC BY 4.0 or CC0: OECD Revenue Statistics and National Accounts, Eurostat government finance statistics, the World
Bank's WDI and Cross-Country Database of Fiscal Space, and the Global Military Spending Dataset.
"""
import csv, gzip, io, json, pathlib, re, subprocess, sys, zipfile
import xml.etree.ElementTree as ET

D, REPO, OUT = (pathlib.Path(a) for a in sys.argv[1:4])
BRANCH = "claude/2193-values"
NEW = """NE.CON.GOVT.ZS NE.GDI.FTOT.ZS NE.GDI.FPRV.ZS GC.XPN.TOTL.GD.ZS GC.XPN.TRFT.ZS GC.XPN.COMP.ZS GC.XPN.GSRV.ZS GC.NFN.TOTL.GD.ZS
GC.NLD.TOTL.GD.ZS GC.TAX.TOTL.GD.ZS NY.GDP.PETR.RT.ZS NY.GDP.NGAS.RT.ZS NY.GDP.PCAP.PP.CD NY.GDP.MKTP.CD""".split()
API = "https://api.worldbank.org/v2"
N = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"
R = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}"
rows, notes = [], []


def keep(series, code, year, value):
    if 1994 <= int(year) <= 2001:
        rows.append((series, code, int(year), f"{float(value):.7g}"))


def curl(url):
    command = ["curl", "--fail", "--silent", "--show-error", "--location", "--retry", "3", "--connect-timeout", "30", "--max-time", "300"]
    return subprocess.run([*command, "--user-agent", "ceteris-packs", url], check=True, stdout=subprocess.PIPE).stdout


def wdi(series, data):
    z = zipfile.ZipFile(io.BytesIO(data))
    member = lambda start: z.read(next(n for n in z.namelist() if n.startswith(start))).decode("utf-8-sig")
    text = member("API_")
    for r in csv.DictReader(io.StringIO(text[text.index('"Country Name"'):])):
        for y, v in r.items():
            if y and y.isdigit() and v:
                keep(series, r["Country Code"], y, v)
    return member


def sdmx(name, prefix, key, area, fixed):
    seen = len(rows)
    for r in csv.DictReader(open(D / name, encoding="utf-8-sig")):
        if r["OBS_VALUE"] and all(r[k] == v for k, v in fixed.items()):
            keep(prefix + r[key], r[area], r["TIME_PERIOD"], float(r["OBS_VALUE"]) * 10 ** int(r.get("UNIT_MULT") or 0))
    notes.append(f"{name}: {len(rows) - seen} values")


def workbook(wanted):
    z = zipfile.ZipFile(D / "Fiscal-space-data.xlsx")
    strings = "xl/sharedStrings.xml"
    listed = ET.fromstring(z.read(strings)) if strings in z.namelist() else []
    shared = ["".join(t.text or "" for t in s.iter(N + "t")) for s in listed]
    sheets = {s.get("name"): s.get(R + "id") for s in ET.fromstring(z.read("xl/workbook.xml")).iter(N + "sheet")}
    paths = {r.get("Id"): r.get("Target") for r in ET.fromstring(z.read("xl/_rels/workbook.xml.rels"))}
    notes.append("sheets: " + " ".join(sheets))
    for sheet in wanted:
        head = None
        if sheet not in sheets:
            continue
        for row in ET.fromstring(z.read("xl/" + paths[sheets[sheet]].removeprefix("/xl/"))).iter(N + "row"):
            cells = {}
            for c in row.iter(N + "c"):
                v = c.find(N + "v")
                text = "".join(t.text or "" for t in c.iter(N + "t")) if c.get("t") == "inlineStr" else v.text if v is not None else None
                if text is not None:
                    cells[re.match("[A-Z]+", c.get("r"))[0]] = shared[int(text)] if c.get("t") == "s" else text
            if head is None:
                head = {k: v.removesuffix(".0") for k, v in cells.items()}
                continue
            r = {head[k]: v for k, v in cells.items() if k in head}
            for y, v in r.items():
                if y.isdigit() and re.fullmatch(r"-?\d+(\.\d*)?([eE][-+]?\d+)?", v) and r.get("Country Code"):
                    keep("space." + sheet, r["Country Code"], y, v)


def git(*args, data=None):
    return subprocess.run(["git", "-C", str(REPO), *args], check=True, input=data, stdout=subprocess.PIPE).stdout.decode().strip()


if git("ls-remote", "--heads", "origin", BRANCH):
    sys.exit(f"stopped, nothing fetched or pushed: the branch {BRANCH} is there")
OUT.mkdir(parents=True, exist_ok=True)

ratio = {"SECTOR": "S13", "FREQ": "A", "UNIT_MEASURE": "PT_B1GQ", "CTRY_SPECIFIC_REVENUE": "_T"}
money = {"SECTOR": "S13", "FREQ": "A", "UNIT_MEASURE": "XDC"}
sdmx("oecd_rsglobal.csv", "tax.", "STANDARD_REVENUE", "REF_AREA", ratio | {"MEASURE": "TAX_REV"})
for name in ("oecd_rsafrica.csv", "oecd_rsasap.csv"):
    sdmx(name, "nontax.", "STANDARD_REVENUE", "REF_AREA", ratio | {"MEASURE": "NONTAX_REV"})
sdmx("oecd_table11.csv", "oecd-spending.", "EXPENDITURE", "REF_AREA", money | {"TRANSACTION": "OTE", "ACCOUNTING_ENTRY": "D"})
sdmx("oecd_table12_rev.csv", "oecd-revenue.", "TRANSACTION", "REF_AREA", money | {"ACCOUNTING_ENTRY": "C"})
euro = {"sector": "S13", "freq": "A"}
sdmx("eurostat_gov_10a_exp.csv", "euro-spending.", "cofog99", "geo", euro | {"unit": "MIO_NAC", "na_item": "TE"})
sdmx("eurostat_gov_10a_main.csv", "euro-main.", "na_item", "geo", euro | {"unit": "MIO_NAC"})
sdmx("eurostat_gov_10a_main.csv", "euro-percent.", "na_item", "geo", euro | {"unit": "PC_GDP"})
workbook(["ggdy", "pby", "fby", "dfggd", "dffb"])
for r in csv.DictReader(open(D / "gmsd_military_burden.csv", encoding="utf-8-sig")):
    if r["Code"] and r["Military expenditure (% of GDP)"]:
        keep("military", r["Code"], r["Year"], r["Military expenditure (% of GDP)"])
for path in sorted(D.glob("wdi_*.zip")):
    wdi(path.stem.removeprefix("wdi_"), path.read_bytes())

for series in NEW:
    try:
        about = json.loads(curl(f"{API}/sources/2/series/{series}/metadata?format=json"))
        terms = {m["id"]: m["value"] for s in about["source"] for c in s["concept"] for v in c["variable"] for m in v["metatype"]}
        licence = next((v for k, v in terms.items() if k.replace(" ", "").replace("_", "").lower() == "licensetype"), "none stated")
        if "CC BY-4.0" not in licence:
            notes.append(f"{series}: left out, licence {licence[:80]!r} among {sorted(terms)}"[:300])
            continue
        before, member = len(rows), wdi(series, curl(f"{API}/en/indicator/{series}?downloadformat=csv"))
        notes.append(f"{series}: {licence}, {len(rows) - before} values")
    except Exception as e:
        notes.append(f"{series}: failed, {type(e).__name__}: {str(e)[:150]}")
if "member" in globals():
    for r in csv.DictReader(io.StringIO(member("Metadata_Country"))):
        if r["Region"]:
            rows.append(("region", r["Country Code"], 0, r["Region"]))

text = io.StringIO()
csv.writer(text, lineterminator="\n").writerows([("series", "code", "year", "value"), *sorted(set(rows))])
packed = gzip.compress(text.getvalue().encode(), mtime=0)
notes.append(f"{len(set(rows))} rows, {len(packed)} bytes")
(OUT / "budget-values.csv.gz").write_bytes(packed)
(OUT / "summary.txt").write_text("\n".join(notes) + "\n")
print("\n".join(notes))
if not any(r[0] == "NE.CON.GOVT.ZS" for r in rows):
    sys.exit("stopped, nothing pushed: no government consumption")
if len(packed) > 3_000_000:
    sys.exit("stopped, nothing pushed: over 3 MB")
tree = "".join(f"100644 blob {git('hash-object', '-w', str((OUT / f).resolve()))}\t{f}\n" for f in ("budget-values.csv.gz", "summary.txt"))
message = """chore(mac): the figures behind the 2000 budgets (#2193)

Co-Authored-By: Claude <noreply@anthropic.com>
Signed-off-by: Claude <noreply@anthropic.com>
"""
commit = git("commit-tree", git("mktree", data=tree.encode()), data=message.encode())
git("push", "--quiet", "origin", f"{commit}:refs/heads/{BRANCH}")
print("pushed", commit, "to", BRANCH)
