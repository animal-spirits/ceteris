#!/usr/bin/env python3
"""The default-onset logit of ADR 0490 (P21, DESIGN 9.4), on two workbooks of the download cache.

    python3 -I scripts/estimate_default_hazard.py <cache folder>

Onset: a year from 1990 to 2010 whose stock in default is positive after a zero year (BoC-BoE Sovereign Default
Database, the sheet with the most country-years). Covariates of the year before: the World Bank's fiscal space database, and the part of the
years since 1960 with a stock in default. Prints counts, coefficients and standard errors by country, no country's data.
Standard library only.
"""

import math
import re
import sys
import unicodedata
import zipfile
from pathlib import Path
from xml.etree import ElementTree

MAIN = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"
RELATION = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}id"
YEARS = range(1990, 2011)
# Names of the default database that differ from the fiscal space database's after `plain`.
ALIASES = {
    "burma": "myanmar",
    "capeverde": "caboverde",
    "congobrazzaville": "congorep",
    "congokinshasa": "congodemrep",
    "democraticrepublicofcongo": "congodemrep",
    "democraticrepublicofthecongo": "congodemrep",
    "egypt": "egyptarabrep",
    "gambia": "gambiathe",
    "iran": "iranislamicrep",
    "ivorycoast": "cotedivoire",
    "kyrgyzstan": "kyrgyzrepublic",
    "macedonia": "northmacedonia",
    "republicofcongo": "congorep",
    "russia": "russianfederation",
    "southkorea": "korearep",
    "syria": "syrianarabrepublic",
    "turkey": "turkiye",
    "venezuela": "venezuelarb",
    "yemen": "yemenrep",
}


def plain(name):
    ascii_name = unicodedata.normalize("NFKD", name).encode("ascii", "ignore").decode()
    key = re.sub(r"[^a-z]", "", ascii_name.lower())
    return ALIASES.get(key, key)


def number(text):
    try:
        return float(text.replace(",", ""))
    except (AttributeError, ValueError):
        return None


def column(ref):
    index = 0
    for letter in re.match(r"[A-Z]+", ref).group():
        index = 26 * index + ord(letter) - 64
    return index - 1


class Workbook:
    def __init__(self, path):
        self.zip = zipfile.ZipFile(path)
        self.shared = []
        if "xl/sharedStrings.xml" in self.zip.namelist():
            for item in self.xml("xl/sharedStrings.xml"):
                self.shared.append("".join(t.text or "" for t in item.iter(MAIN + "t")))
        targets = {r.get("Id"): r.get("Target") for r in self.xml("xl/_rels/workbook.xml.rels")}
        self.sheets = {}
        for sheet in self.xml("xl/workbook.xml").find(MAIN + "sheets"):
            target = targets[sheet.get(RELATION)].lstrip("/")
            self.sheets[sheet.get("name")] = target if target.startswith("xl/") else "xl/" + target

    def xml(self, name):
        return ElementTree.fromstring(self.zip.read(name))

    def rows(self, sheet):
        """The rows of a sheet as {column: text}."""
        for row in self.xml(self.sheets[sheet]).iter(MAIN + "row"):
            cells = {}
            for cell in row.iter(MAIN + "c"):
                value = cell.find(MAIN + "v")
                text = value.text if value is not None else "".join(t.text or "" for t in cell.iter(MAIN + "t"))
                if cell.get("t") == "s" and text:
                    text = self.shared[int(text)]
                if text:
                    cells[column(cell.get("r"))] = text.strip()
            yield cells


def panel(book, sheet):
    """{(country name, year): value} and {country name: ISO code} of a sheet of the fiscal space database."""
    rows = book.rows(sheet)
    header = next(rows)
    years = {c: int(number(t)) for c, t in header.items() if number(t) and 1900 < number(t) < 2100}
    name = next(c for c, t in header.items() if t == "Country")
    code = next(c for c, t in header.items() if t == "Country Code")
    values, codes = {}, {}
    for row in rows:
        if name not in row:
            continue
        country = plain(row[name])
        codes[country] = row.get(code, "")
        for c, year in years.items():
            value = number(row.get(c))
            if value is not None:
                values[country, year] = value
    return values, codes


def read_sheet(rows, known):
    """{(country, year): amount} of a long sheet whose columns are told by what they hold, and a line on how it was read.

    The country column has the most names in `known`; the year column has the most years, the first of equals. The amount is
    the column headed "total" or, without one, the sum of the columns of numbers that vary within a country, which is
    positive where a total is.
    """
    columns, heads = {}, {}
    for r, row in enumerate(rows):
        for c, text in row.items():
            columns.setdefault(c, {})[r] = text
            if number(text) is None and r < 10:
                heads.setdefault(c, text.lower())
    described = " | ".join(f"{c}: {heads.get(c, '-')[:40]}" for c in sorted(columns)[:40])
    names = {c: sum(plain(t) in known for t in cells.values()) for c, cells in columns.items()}
    numbers = {c: {r: number(t) for r, t in cells.items() if number(t) is not None} for c, cells in columns.items()}
    years = {c: sum(1960 <= v <= 2024 and v == int(v) for v in cells.values()) for c, cells in numbers.items()}
    country, year = (max(sorted(d), key=d.get, default=None) for d in (names, years))
    if country is None or not names[country] or years[year] < names[country] / 2:
        return {}, f"no countries by year; columns {described}"
    place = {r: plain(t) for r, t in columns[country].items() if r in numbers[year]}
    total = [c for c in numbers if "total" in heads.get(c, "") and numbers[c]]
    if not total:
        for c, cells in numbers.items():
            seen = {}
            for r, name in place.items():
                seen.setdefault(name, set()).add(cells.get(r, 0.0))
            year_like = years[c] > len(cells) / 2 and years[c] > names[country] / 2
            if not year_like and any(len(v) > 1 for v in seen.values()):
                total.append(c)
    else:
        total = total[:1]
    stock = {}
    for r, name in place.items():
        key = name, int(numbers[year][r])
        stock[key] = stock.get(key, 0.0) + sum(numbers[c].get(r, 0.0) for c in total)
    return stock, f"country {country}, year {year}, amount {total}, {len(stock)} country-years; columns {described}"


def defaults(sheets, known):
    """{(country, year): stock in default} from the sheet with the most country-years of the countries in `known`."""
    best = {}
    for name, rows in sheets:
        stock, how = read_sheet(rows, known)
        print(f"sheet {name}: {how}")
        if sum(c in known for c, _ in stock) > sum(c in known for c, _ in best):
            best = stock
    if not best:
        sys.exit("no sheet lists countries by year")
    return best


def solve(a, b):
    """The solutions of a x = b for each column of b, by Gauss-Jordan elimination."""
    n = len(a)
    m = [list(a[i]) + list(b[i]) for i in range(n)]
    for i in range(n):
        pivot = max(range(i, n), key=lambda r: abs(m[r][i]))
        m[i], m[pivot] = m[pivot], m[i]
        m[i] = [v / m[i][i] for v in m[i]]
        for r in range(n):
            if r != i:
                m[r] = [v - m[r][i] * w for v, w in zip(m[r], m[i])]
    return [row[n:] for row in m]


def logit(x, y, groups):
    """Coefficients, standard errors clustered by group, and log likelihood, by Newton's method."""
    k = len(x[0])
    beta = [0.0] * k
    for _ in range(60):
        p = [1 / (1 + math.exp(-sum(b * v for b, v in zip(beta, row)))) for row in x]
        gradient = [sum((t - q) * row[i] for t, q, row in zip(y, p, x)) for i in range(k)]
        information = [[sum(q * (1 - q) * row[i] * row[j] for q, row in zip(p, x)) for j in range(k)] for i in range(k)]
        step = [s[0] for s in solve(information, [[g] for g in gradient])]
        beta = [b + s for b, s in zip(beta, step)]
        if max(map(abs, step)) < 1e-9:
            break
    else:
        return None
    inverse = solve(information, [[float(i == j) for j in range(k)] for i in range(k)])
    scores = {}
    for t, q, row, g in zip(y, p, x, groups):
        s = scores.setdefault(g, [0.0] * k)
        for i in range(k):
            s[i] += (t - q) * row[i]
    n = len(scores)
    meat = [[n / (n - 1) * sum(s[i] * s[j] for s in scores.values()) for j in range(k)] for i in range(k)]
    half = [[sum(inverse[i][l] * meat[l][j] for l in range(k)) for j in range(k)] for i in range(k)]
    errors = [math.sqrt(sum(half[i][l] * inverse[l][i] for l in range(k))) for i in range(k)]
    likelihood = sum(math.log(q if t else 1 - q) for t, q in zip(y, p))
    ranked = sorted(zip(p, y))
    ones = sum(y)
    area = sum(r for r, (_, t) in enumerate(ranked, 1) if t) - ones * (ones + 1) / 2
    return beta, errors, likelihood, area / (ones * (len(y) - ones))


def fit(title, names, data):
    """Prints the fit on the country-years that have every covariate."""
    rows = [(c, onset, [v[n] for n in names]) for c, onset, v in data if all(v[n] is not None for n in names)]
    y = [onset for _, onset, _ in rows]
    print(f"\n{title}: {len(rows)} country-years, {len({c for c, _, _ in rows})} countries, {sum(y)} onsets")
    if sum(y) < 5 * len(names):
        print("  fewer than 5 onsets per covariate: not fitted")
        return
    result = logit([[1.0] + v for _, _, v in rows], y, [c for c, _, _ in rows])
    if result is None:
        print("  no maximum found")
        return
    beta, errors, likelihood, area = result
    for name, b, e in zip(["constant", *names], beta, errors):
        print(f"  {name:20} {b:9.4f}  se {e:8.4f}  z {b / e:6.2f}")
    base = sum(y) / len(y)
    null = sum(math.log(base if t else 1 - base) for t in y)
    print(f"  mean hazard {base:.4f}, pseudo R2 {1 - likelihood / null:.3f}, area under the ROC curve {area:.3f}")
    for i, name in enumerate(names):
        middle = sorted(v[i] for _, _, v in rows)
        print(f"  {name:20} quartiles {[round(middle[len(middle) * q // 4], 3) for q in (1, 2, 3)]}")


def main(cache):
    def find(name):
        found = sorted(cache.rglob(name))
        return Workbook(found[0]) if found else sys.exit(f"no {name} under {cache}")

    space, database = find("Fiscal-space-data.xlsx"), find("boc-boe-database.xlsx")
    for row in space.rows("Variable_List"):
        print("  ", " | ".join(row.values())[:160])
    series, codes = {}, {}
    for sheet in ["ggdy", "dfggd", "fby", "fxsovsh", "xtdebtres", "stdebtres"]:
        series[sheet], names = panel(space, sheet)
        codes |= names
    stock = defaults(((name, database.rows(name)) for name in database.sheets), codes.keys())
    countries = {c for c, _ in stock}
    print(f"\n{len(countries)} countries in the default database, {len(countries & codes.keys())} of them matched")
    print("not matched:", ", ".join(sorted(countries - codes.keys())))

    part = lambda sheet, key: series[sheet][key] / 100 if key in series[sheet] else None
    data = []
    for country in sorted(codes):
        for year in YEARS:
            # a country that the database never lists has no default in it; one it lists has a row or a zero
            if stock.get((country, year - 1), 0.0) > 0:
                continue
            before = [stock.get((country, t), 0.0) > 0 for t in range(1960, year)]
            key = country, year - 1
            over = part("xtdebtres", key)
            data.append((country, stock.get((country, year), 0.0) > 0, {
                "debt/revenue": part("dfggd", key),
                "debt/GDP": part("ggdy", key),
                "balance/GDP": part("fby", key),
                "foreign currency": part("fxsovsh", key),
                "reserves/ext. debt": 1 / over if over else None,
                "history": sum(before) / len(before),
            }))
    print(f"{sum(o for _, o, _ in data)} in {len(data)} country-years without a stock the year before")
    core = ["debt/revenue", "balance/GDP"]
    fit("all of ADR 0490 but institutions", [*core, "foreign currency", "reserves/ext. debt", "history"], data)
    fit("without the currency share", [*core, "reserves/ext. debt", "history"], data)
    fit("without currency share and reserves", [*core, "history"], data)
    fit("debt over GDP in place of revenue", ["debt/GDP", "balance/GDP", "history"], data)
    fit("history alone", ["history"], data)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(Path(sys.argv[1]))
