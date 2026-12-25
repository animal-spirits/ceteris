"""Tests for estimate_default_hazard.py. Run: python3 scripts/test_estimate_default_hazard.py"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import estimate_default_hazard as edh  # noqa: E402

KNOWN = {"argentina", "russianfederation", "mexico"}
COUNTRIES = ["Argentina", "Russia", "Mexico"]


def table(header: list[str], rows: list[list[str]]) -> list[dict[int, str]]:
    return [{c: t for c, t in enumerate(row) if t} for row in [header, *rows]]


def test_headed_columns() -> None:
    rows = [[n, str(y), "7", "3", str(y - 1990)] for n in COUNTRIES for y in range(1990, 1995)]
    stock, _ = edh.read_sheet(table(["Country", "Year", "Id", "IMF", "Total debt"], rows), KNOWN)
    assert len(stock) == 15 and stock["russianfederation", 1994] == 4.0, stock


def test_no_country_heading_and_no_total() -> None:
    # the columns of the workbook the Mac read (#217): two headed `year`, none headed for the country or a total
    rows = [
        [str(y), n, str(100 + i), str(y), "0" if y < 1993 else "2.5", "1" if y == 1994 else ""]
        for i, n in enumerate(COUNTRIES)
        for y in range(1990, 1995)
    ]
    stock, how = edh.read_sheet(table(["debt_year", "", "", "year", "", ""], rows), KNOWN)
    want = {1990: 0.0, 1991: 0.0, 1992: 0.0, 1993: 2.5, 1994: 3.5}
    assert stock == {(edh.plain(n), y): v for n in COUNTRIES for y, v in want.items()}, how


def test_the_sheet_with_the_most_country_years() -> None:
    notes = table(["year", "note"], [["1990", "Argentina"], ["1991", "text"]])
    long = table(["a", "b", "c"], [[n, str(y), str(y % 3)] for n in COUNTRIES for y in range(1990, 1999)])
    stock = edh.defaults(iter([("notes", notes), ("long", long)]), KNOWN)
    assert len(stock) == 27, stock


if __name__ == "__main__":
    for name, test in list(globals().items()):
        if name.startswith("test_"):
            test()
            print("ok", name)
