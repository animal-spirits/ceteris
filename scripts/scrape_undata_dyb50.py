#!/usr/bin/env python3
"""Scrape UN Demographic Yearbook table 50 from the UNdata record view into a CSV (#949).

Table 50 is "Households by age and sex of reference person and by size of household"
(data.un.org, datamart POP, table code 50). UNdata's official CSV download handler
(Handlers/DownloadHandler.ashx) now answers with the UN Data Commons web app, so no official file
can be fetched; the record view (Data.aspx) is still served and pages through `v=N`. This script
reads every page at a polite rate and writes the rows under the official download's column names.
The file is therefore a scrape, not UNdata's own export (sources.toml `un-dyb`, RFC 0492).

    python3 scripts/scrape_undata_dyb50.py OUT.csv [--delay 1.0] [--work DIR]

Pages are cached under --work (default OUT.csv.pages) so a stopped run resumes. Beside the CSV it
writes OUT.csv.manifest.json: the URL pattern, scrape dates, page and row counts as the site
reports them and as read, and the sha256 of the CSV. It stops without writing a CSV when a page
is missing, a page's row count is not the site's page size, or the reported total moves during
the scrape (UNdata revised the table: run again).

Standard library only. The client name is generic; no personal details are sent.
"""

import argparse
import csv
import hashlib
import html
import json
import re
import sys
import time
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

BASE = "https://data.un.org/Data.aspx?d=POP&f=tableCode%3a50"
AGENT = "ceteris-pack-scraper/1.0 (reproducible data fetch)"
# the official download's columns, in its order; the record view has the first ten, and a
# footnote cell that becomes `Value Footnotes`
COLUMNS = [
    "Country or Area",
    "Year",
    "Area",
    "Age of head of household or other reference member",
    "Sex of reference person",
    "Household size",
    "Record Type",
    "Reliability",
    "Source Year",
    "Value",
    "Value Footnotes",
]
PAGE_SIZE = 50


def get(page: int) -> str:
    url = f"{BASE}&v={page}"
    last = None
    for attempt in range(5):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": AGENT})
            with urllib.request.urlopen(req, timeout=90) as resp:
                return resp.read().decode("utf-8")
        except Exception as e:  # network and HTTP errors: retry with backoff
            last = e
            time.sleep(2 ** attempt)
    raise SystemExit(f"page {page}: {last}")


def span(text: str, name: str) -> int:
    m = re.search(rf'<span id="{name}">([\d,]+)</span>', text)
    if not m:
        raise SystemExit(f"no {name} in the page")
    return int(m.group(1).replace(",", ""))


def cell_text(raw: str) -> str:
    raw = re.sub(r"<[^>]+>", "", raw)
    raw = html.unescape(raw).replace("\xa0", " ")
    return raw.strip()


def rows_of(text: str) -> list[list[str]]:
    i = text.find('id="divData"')
    j = text.find("</table>", i)
    table = text[i:j]
    out = []
    for tr in re.findall(r"(?s)<tr>(.*?)</tr>", table):
        if "<th" in tr:
            continue
        cells = [cell_text(c) for c in re.findall(r"(?s)<td[^>]*>(.*?)</td>", tr)]
        if len(cells) != len(COLUMNS):
            raise SystemExit(f"a row has {len(cells)} cells, expected {len(COLUMNS)}: {cells}")
        value = cells[9].replace(",", "")
        cells[9] = value
        out.append(cells)
    return out


def main() -> None:
    ap = argparse.ArgumentParser(description="Scrape UN Demographic Yearbook table 50 from UNdata")
    ap.add_argument("out")
    ap.add_argument("--delay", type=float, default=1.0, help="seconds between requests")
    ap.add_argument("--work", help="page cache directory (default OUT.pages)")
    args = ap.parse_args()
    out = Path(args.out)
    work = Path(args.work) if args.work else Path(str(out) + ".pages")
    work.mkdir(parents=True, exist_ok=True)

    started = datetime.now(timezone.utc)
    first = get(1)
    records, pages = span(first, "spanRecordCountB"), span(first, "spanPageCountB")
    print(f"the site reports {records} records on {pages} pages", file=sys.stderr)
    last_rows = records - PAGE_SIZE * (pages - 1)
    if not 1 <= last_rows <= PAGE_SIZE:
        raise SystemExit(f"{records} records do not fit {pages} pages of {PAGE_SIZE}")

    rows: list[list[str]] = []
    for page in range(1, pages + 1):
        cache = work / f"page-{page:05d}.html"
        if cache.exists():
            text = cache.read_text(encoding="utf-8")
        else:
            text = first if page == 1 else get(page)
            cache.write_text(text, encoding="utf-8")
            time.sleep(args.delay)
        if span(text, "spanPageIndexB") != page:
            raise SystemExit(f"page {page}: the site returned page {span(text, 'spanPageIndexB')}")
        if span(text, "spanRecordCountB") != records:
            raise SystemExit(f"page {page}: the reported total moved; run again")
        got = rows_of(text)
        want = PAGE_SIZE if page < pages else last_rows
        if len(got) != want:
            raise SystemExit(f"page {page}: {len(got)} rows, expected {want}")
        rows += got
        if page % 100 == 0:
            print(f"{page}/{pages} pages, {len(rows)} rows", file=sys.stderr)

    if len(rows) != records:
        raise SystemExit(f"{len(rows)} rows read, the site reports {records}")
    again = span(get(1), "spanRecordCountB")
    if again != records:
        raise SystemExit(f"the total moved from {records} to {again} during the scrape; run again")

    with out.open("w", newline="", encoding="utf-8") as f:
        w = csv.writer(f, quoting=csv.QUOTE_ALL, lineterminator="\n")
        w.writerow(COLUMNS)
        w.writerows(rows)
    data = out.read_bytes()
    manifest = {
        "source": "UN Demographic Yearbook table 50 via UNdata (RFC 0492, sources.toml un-dyb)",
        "url_pattern": BASE + "&v=N",
        "scrape_started_utc": started.isoformat(timespec="seconds"),
        "scrape_finished_utc": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "pages_reported": pages,
        "pages_read": pages,
        "records_reported": records,
        "rows_written": len(rows),
        "page_size": PAGE_SIZE,
        "bytes": len(data),
        "sha256": hashlib.sha256(data).hexdigest(),
        "columns": COLUMNS,
        "note": "a scrape of the record view: the official download handler no longer returns a file",
    }
    Path(str(out) + ".manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print(json.dumps({k: manifest[k] for k in ("records_reported", "rows_written", "bytes", "sha256")}))


if __name__ == "__main__":
    main()
