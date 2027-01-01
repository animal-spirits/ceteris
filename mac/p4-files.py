"""What P4's gate still needs from outside (#1920, #2041, #2040): the United Nations' births and lives since 1950, and its people by degree of
urbanisation.

    python3 -I p4-files.py CACHE/WPP2024_Demographic_Indicators_Medium.csv.gz

Reads that file, fetches two workbooks of the World Urbanization Prospects 2025 (CC BY 3.0 IGO), and a third if the page links one, into
~/ceteris-logs/p4-files. A file that is there stays as it is. Nothing is deleted.

How the figures come back: everything is printed, about 60 kB, and is also in ~/ceteris-logs/p4-files/out.txt, which a second run
leaves alone. The thread of the Ceteris queue reads it from this session's output, so please print it whole.
"""

from __future__ import annotations

import csv
import gzip
import hashlib
import re
import subprocess
import sys
import xml.etree.ElementTree as xml
import zipfile
from pathlib import Path

OUT = Path.home() / "ceteris-logs" / "p4-files"
PAGE = "https://population.un.org/wup/downloads"
FOLDER = "https://population.un.org/wup/assets/Download/Countries%20and%20Aggregates/"
BOOKS = [
    FOLDER + "WUP2025-F01-Degree-of-Urbanization_Pop_by_category.xlsx",
    FOLDER + "WUP2025-F02-Degree-of-Urbanization_percPop_by_category.xlsx",
]
YEARS = ["2000", "2005", "2010"]
MAIN = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"
LINES: list[str] = []


def say(*words: object) -> None:
    LINES.append(" ".join(map(str, words)))
    print(LINES[-1], flush=True)


def history(path: str) -> None:
    """Births per woman, then life expectancy, every five years from 1950 to 2015, by country."""
    of: dict[str, dict[int, tuple[str, str, str]]] = {}
    with gzip.open(path, "rt", encoding="utf-8-sig") as f:
        for r in csv.DictReader(f):
            year = int(float(r["Time"]))
            if r["ISO3_code"] and 1950 <= year <= 2015 and year % 5 == 0:
                of.setdefault(r["ISO3_code"], {})[year] = r["TPopulation1July"], r["TFR"], r["LEx"]
    say("== code, people in 2000 (thousands), births per woman 1950 to 2015, life expectancy 1950 to 2015")
    for code, v in sorted(of.items()):
        births, lives = ([f"{float(v[y][k]):.{3 - k}f}" for y in sorted(v)] for k in (1, 2))
        say(code, round(float(v[2000][0])), *births, *lives)


def get(url: str) -> Path | None:
    """The file at `url`, fetched once."""
    path = OUT / url.rsplit("/", 1)[1]
    if not path.exists():
        part = path.with_suffix(".part")
        done = subprocess.run(["curl", "-fsSL", "--retry", "3", "-m", "600", "-o", part, url], check=False)
        if done.returncode != 0:
            say("!! not fetched, curl", done.returncode, url)
            return None
        part.rename(path)
    data = path.read_bytes()
    say("==", path.name, len(data), "bytes, sha256", hashlib.sha256(data).hexdigest())
    return path


def rows(book: zipfile.ZipFile, name: str, strings: list[str]):
    """The rows of a sheet, each a map from its column's letters to the text of a cell."""
    for _, row in xml.iterparse(book.open(name)):
        if row.tag != MAIN + "row":
            continue
        cells = {}
        for c in row:
            v = c.find(MAIN + "v")
            text = "".join(t.text or "" for t in c.iter(MAIN + "t"))
            if v is not None and v.text:
                text = strings[int(v.text)] if c.get("t") == "s" else v.text
            if text:
                cells[re.sub(r"\d", "", c.get("r", ""))] = text.strip()
        yield cells
        row.clear()


def sheets(path: Path) -> None:
    """Each sheet's name and first rows, and the countries' figures of `YEARS`."""
    with zipfile.ZipFile(path) as book:
        names = book.namelist()
        strings = []
        if "xl/sharedStrings.xml" in names:
            table = xml.parse(book.open("xl/sharedStrings.xml")).getroot()
            strings = ["".join(t.text or "" for t in s.iter(MAIN + "t")) for s in table]
        titles = [s.get("name") for s in xml.parse(book.open("xl/workbook.xml")).getroot().iter(MAIN + "sheet")]
        say("sheets in the book's order:", titles)
        for name in sorted(n for n in names if n.startswith("xl/worksheets/sheet")):
            say("--", name)
            head: dict[str, str] = {}
            for i, cells in enumerate(rows(book, name, strings)):
                values = list(cells.values())
                if i < 20:
                    say(i + 1, " | ".join(v[:60] for v in values[:16]), "..." if len(values) > 16 else "")
                plain = [v.removesuffix(".0") for v in values]
                if not head and set(YEARS) <= set(plain):
                    head = {v.removesuffix(".0"): k for k, v in cells.items()}
                    first = min(len(k) * 100 + ord(k[-1]) for t, k in head.items() if t.isdigit())
                    continue
                if not head and len(plain) > 2 and set(YEARS) & set(plain):
                    say(" | ".join(v[:30] for v in values[:16]))
                if head and cells.get(head["2000"]):
                    words = [v[:30] for k, v in cells.items() if len(k) * 100 + ord(k[-1]) < first]
                    say(" | ".join(words), "=", *(cells.get(head.get(y, ""), "?")[:9] for y in YEARS))


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    history(sys.argv[1])
    for url in BOOKS:
        if (path := get(url)) is not None:
            sheets(path)
    page = subprocess.run(["curl", "-fsSL", "-m", "120", PAGE], capture_output=True, text=True, check=False).stdout
    links = sorted(set(re.findall(r'["\']([^"\']+\.(?:xlsx|csv|csv\.gz|zip|json))["\']', page)))
    say("== links on the page itself:", *(links or ["none"]))
    for link in links:
        if "ational" in link and link.startswith("https://population.un.org/") and link.endswith(".xlsx"):
            if (path := get(link)) is not None:
                sheets(path)
    out = OUT / "out.txt"
    if not out.exists():
        out.write_text("\n".join(LINES) + "\n")


if __name__ == "__main__":
    main()
