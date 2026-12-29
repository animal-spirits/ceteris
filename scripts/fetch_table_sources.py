#!/usr/bin/env python3
"""Downloads the sources of the fiscal tables (RFCs 0545 and 0578), of the migrants table (RFC
0579) and of the settlement classes (RFC 0581) and of the fuel taxes (RFC 0582) into data/cache and prints their fetch.toml entries, pins included, for review.

Usage: python3 scripts/fetch_table_sources.py [--out DIR]

Each OECD key is built from the dataflow's own dimension order, so a changed structure stops the
script. A file already in the cache is not downloaded again, only pinned. A download that fails is
reported and the rest go on; the script then exits 1. curl does the transfers, on the system's own
certificates.
"""

import argparse
import hashlib
import json
import pathlib
import subprocess
import sys

OECD = "https://sdmx.oecd.org/public/rest"
GHSL = "https://jeodpp.jrc.ec.europa.eu/ftp/jrc-opendata/GHSL"
EUROSTAT = "https://ec.europa.eu/eurostat/api/dissemination/sdmx/2.1/data"
WDI = "https://api.worldbank.org/v2/en/indicator"
ARCHIVE = "https://api.worldbank.org/v2/sources/57/country/all/series"
YEARS = "startPeriod=1994&endPeriod=2001"

TAXES = "_T T_1100 T_1200 T_1300 T_2000 T_3000 T_5100 T_5110 T_5111 T_5112 T_5113 T_5121 T_5123 T_5124"
COFOG = "GF01 GF02 GF03 GF04 GF05 GF06 GF07 GF08 GF09 GF10 GF0107 GF0403 GF1002 GF1003"
RATIO = {"FREQ": "A", "SECTOR": "S13", "UNIT_MEASURE": "PT_B1GQ", "CTRY_SPECIFIC_REVENUE": "_T"}
MONEY = {"FREQ": "A", "SECTOR": "S13", "UNIT_MEASURE": "XDC"}
NON_TAX = RATIO | {"MEASURE": "NONTAX_REV", "STANDARD_REVENUE": "T_NTR_BA T_NONTAX"}

# file name: agency, dataflow, the dimensions fixed
OECD_FILES = {
    "oecd_rsglobal.csv": (
        "OECD.CTP.TPS",
        "DSD_REV_COMP_GLOBAL@DF_RSGLOBAL",
        RATIO | {"MEASURE": "TAX_REV", "STANDARD_REVENUE": TAXES},
    ),
    "oecd_rsafrica.csv": ("OECD.CTP.TPS", "DSD_REV_COMP_AFRICA@DF_RSAFRICA", NON_TAX),
    "oecd_rsasap.csv": ("OECD.CTP.TPS", "DSD_REV_COMP_ASAP@DF_RSASAP", NON_TAX),
    "oecd_cit.csv": (
        "OECD.CTP.TPS",
        "DSD_TAX_CIT@DF_CIT",
        {"FREQ": "A", "MEASURE": "CIT_C", "TARGETING": "ST", "SECTOR": "S13"},
    ),
    "oecd_table11.csv": (
        "OECD.SDD.NAD",
        "DSD_NASEC10@DF_TABLE11",
        MONEY | {"ACCOUNTING_ENTRY": "D", "TRANSACTION": "OTE", "EXPENDITURE": f"_T {COFOG}"},
    ),
    "oecd_table12_rev.csv": (
        "OECD.SDD.NAD",
        "DSD_NASEC10@DF_TABLE12_REV",
        MONEY | {"ACCOUNTING_ENTRY": "C", "TRANSACTION": "OTR D2 D45 D5 D61 D91"},
    ),
}

INDICATORS = """GC.REV.XGRT.GD.ZS GC.TAX.YPKG.RV.ZS GC.TAX.GSRV.RV.ZS GC.TAX.INTT.RV.ZS GC.REV.SOCL.ZS
GC.REV.GOTR.ZS GC.XPN.INTP.RV.ZS SE.XPD.TOTL.GD.ZS SH.XPD.GHED.GD.ZS NY.GDP.MKTP.CN
NE.CON.GOVT.KD""".split()


def plus(codes: str) -> str:
    return "+".join(codes.split())


def curl(url: str, *options: str) -> bytes:
    command = ["curl", "--fail", "--silent", "--show-error", "--location", "--retry", "3"]
    command += ["--connect-timeout", "30", "--max-time", "3600", "--user-agent", "ceteris-packs"]
    return subprocess.run([*command, *options, url], check=True, stdout=subprocess.PIPE).stdout


def dimensions(agency: str, flow: str) -> list[str]:
    """The dataflow's dimensions in key order, time left out."""
    url = f"{OECD}/dataflow/{agency}/{flow}/?references=datastructure"
    accept = "application/vnd.sdmx.structure+json; version=1.0"
    structures = json.loads(curl(url, "--header", f"Accept: {accept}"))["data"]["dataStructures"]
    if len(structures) != 1:
        sys.exit(f"{flow}: {len(structures)} data structures")
    dims = structures[0]["dataStructureComponents"]["dimensionList"]["dimensions"]
    return [d["id"] for d in sorted(dims, key=lambda d: d["position"])]


def oecd_url(agency: str, flow: str, fixed: dict[str, str]) -> str:
    dims = dimensions(agency, flow)
    if unknown := fixed.keys() - set(dims):
        sys.exit(f"{flow}: no dimension {sorted(unknown)} in {dims}")
    key = ".".join(plus(fixed.get(d, "")) for d in dims)
    return f"{OECD}/data/{agency},{flow},/{key}?{YEARS}&dimensionAtObservation=AllDimensions&format=csvfile"


def urls() -> dict[str, tuple[str, str]]:
    """Every file with its manifest source and address; the OECD's are made on demand."""
    out = {name: ("oecd-stats", "") for name in OECD_FILES}
    functions = f"A.MIO_NAC.S13.{plus(f'TOTAL {COFOG}')}.TE."
    out["eurostat_gov_10a_exp.csv"] = (
        "eurostat-gov",
        f"{EUROSTAT}/gov_10a_exp/{functions}?{YEARS}&format=SDMX-CSV",
    )
    out["eurostat_gov_10a_main.csv"] = (
        "eurostat-gov",
        f"{EUROSTAT}/gov_10a_main/A.MIO_NAC+PC_GDP.S13.TR+D45REC.?{YEARS}&format=SDMX-CSV",
    )
    out["Fiscal-space-data.xlsx"] = (
        "wb-fiscal-space",
        "https://www.worldbank.org/content/dam/theworldbankgroupasset/document/2026/"
        "fiscal-space-database/Fiscal-space-data.xlsx",
    )
    out["WPS5356.txt"] = (
        "wb-shadow-2010",
        "https://documents1.worldbank.org/curated/en/311991468037132740/text/WPS5356.txt",
    )
    out["gmsd_military_burden.csv"] = (
        "gmsd",
        "https://ourworldindata.org/grapher/military-spending-as-a-share-of-gdp-gmsd.csv"
        "?v=1&csvType=full&useColumnShortNames=false",
    )
    out["undesa_pd_2024_ims_stock_by_sex_destination_and_origin.xlsx"] = (
        "un-ims",
        "https://www.un.org/development/desa/pd/sites/www.un.org.development.desa.pd/files/"
        "undesa_pd_2024_ims_stock_by_sex_destination_and_origin.xlsx",
    )
    out["abel_cohen_bilat_mig.csv"] = (
        "abel-cohen",
        "https://figshare.com/ndownloader/files/38016762",
    )
    for layer, version in (("POP", "1"), ("SMOD", "2")):
        for epoch in (1995, 2000):
            grid = f"GHS_{layer}_E{epoch}_GLOBE_R2023A_4326_30ss"
            name = f"{grid}_V{version}_0.zip"
            url = f"{GHSL}/GHS_{layer}_GLOBE_R2023A/{grid}/V{version}-0/{name}"
            out[name] = ("ghsl", url)
    for i in INDICATORS:
        out[f"wdi_{i}.zip"] = ("wdi", f"{WDI}/{i}?downloadformat=csv")
    for i in ("EP.PMP.SGAS.CD", "EP.PMP.DESL.CD"):
        query = "version/202407/time/YR2000/data?format=json&per_page=1000"
        out[f"wdi202407_{i}.json"] = ("wdi", f"{ARCHIVE}/{i}/{query}")
    return out


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=pathlib.Path, default=pathlib.Path("data/cache"))
    cache = parser.parse_args().out
    cache.mkdir(parents=True, exist_ok=True)
    failed = []
    for name, (source, url) in urls().items():
        path = cache / name
        try:
            url = url or oecd_url(*OECD_FILES[name])
            if not path.exists():
                print(f"fetching {name}", file=sys.stderr)
                part = path.with_name(name + ".part")
                curl(url, "--output", str(part))
                part.rename(path)
        except subprocess.CalledProcessError as e:
            print(f"{name}: curl exit {e.returncode}", file=sys.stderr)
            failed.append(name)
            continue
        data = path.read_bytes()
        print(
            f'[[file]]\nsource = "{source}"\nname = "{name}"\n'
            f'sha256 = "{hashlib.sha256(data).hexdigest()}"\nbytes = {len(data)}\n'
            f'optional = true\nurl = "{url}"\n'
        )
    if failed:
        sys.exit(f"{len(failed)} not fetched: {', '.join(failed)}")


if __name__ == "__main__":
    main()
