"""Prints what the files of the public finances hold for each country in 2000 (RFC 0578, #1529). It only reads: python3 -I budgets-look.py DIR

One line a country, in percent of GDP but for the shares of WDI's revenue: the latest value from 1995 to 2000 and its year where that is not 2000.
"""
import csv, io, pathlib, re, sys, zipfile
import xml.etree.ElementTree as ET

D = pathlib.Path(sys.argv[1])
N = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"
R = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}"


def wdi(name):
    z = zipfile.ZipFile(D / f"wdi_{name}.zip")
    text = z.read(next(n for n in z.namelist() if n.startswith("API_"))).decode("utf-8-sig")
    rows = csv.DictReader(io.StringIO(text[text.index('"Country Name"'):]))
    return {r["Country Code"]: {int(y): float(v) for y, v in r.items() if y and y.isdigit() and v} for r in rows}


def space(sheet):
    z = zipfile.ZipFile(D / "Fiscal-space-data.xlsx")
    strings = "xl/sharedStrings.xml"
    listed = ET.fromstring(z.read(strings)) if strings in z.namelist() else []
    shared = ["".join(t.text or "" for t in s.iter(N + "t")) for s in listed]
    rel = next(s.get(R + "id") for s in ET.fromstring(z.read("xl/workbook.xml")).iter(N + "sheet") if s.get("name") == sheet)
    path = next(r.get("Target") for r in ET.fromstring(z.read("xl/_rels/workbook.xml.rels")) if r.get("Id") == rel)
    head, out = None, {}
    for row in ET.fromstring(z.read("xl/" + path.removeprefix("/xl/"))).iter(N + "row"):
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
        years = {}
        for y, v in r.items():
            try:
                years[int(y)] = float(v)
            except ValueError:
                pass
        if r.get("Country Code"):
            out[r["Country Code"]] = years
    return out


def sdmx(name, key, code):
    out = {}
    for r in csv.DictReader(open(D / name, encoding="utf-8-sig")):
        if r[key] == code and r["OBS_VALUE"] and r.get("SECTOR", "S13") == "S13" and r.get("UNIT_MEASURE") == "PT_B1GQ":
            out.setdefault(r["REF_AREA"], {})[int(r["TIME_PERIOD"])] = float(r["OBS_VALUE"])
    return out


def last(series, code, since=1995):
    found = {y: v for y, v in series.get(code, {}).items() if since <= y <= 2000}
    if not found:
        return "-"
    y = max(found)
    return f"{found[y]:.1f}" + ("" if y == 2000 else f"'{y % 100}")


mil = {}
for r in csv.DictReader(open(D / "gmsd_military_burden.csv", encoding="utf-8-sig")):
    if r["Code"] and r["Military expenditure (% of GDP)"]:
        mil.setdefault(r["Code"], {})[int(r["Year"])] = float(r["Military expenditure (% of GDP)"])
columns = {
    "oecd_tax": sdmx("oecd_rsglobal.csv", "STANDARD_REVENUE", "_T"),
    "revenue": wdi("GC.REV.XGRT.GD.ZS"),
    "income%": wdi("GC.TAX.YPKG.RV.ZS"),
    "goods%": wdi("GC.TAX.GSRV.RV.ZS"),
    "trade%": wdi("GC.TAX.INTT.RV.ZS"),
    "social%": wdi("GC.REV.SOCL.ZS"),
    "other%": wdi("GC.REV.GOTR.ZS"),
    "interest%": wdi("GC.XPN.INTP.RV.ZS"),
    "primary": space("pby"),
    "overall": space("fby"),
    "debt": space("ggdy"),
    "school": wdi("SE.XPD.TOTL.GD.ZS"),
    "health": wdi("SH.XPD.GHED.GD.ZS"),
    "military": mil,
}
print("code", *columns)
for code in sorted(set(columns["primary"]) | set(columns["oecd_tax"])):
    print(code, *(last(s, code) for s in columns.values()))
