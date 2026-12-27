"""RFC 0353 D3 (#588): does the small pack predict the full pack?

Reads OUT/{full,small}-SETTING/{h2.log,benchmark.log} written by scripts/pack_validation.sh and
prints the D3 table. A moment validates when, over the six settings, (1) its own RFC 0350 band
verdict agrees in every setting, (2) the small pack ranks the settings as the full pack does
(Spearman 1.0), settings within a relative RANK_RTOL of each other ranking as tied (ADR 0837), and
(3) no sign differs. For each validated moment it prints the largest
small-minus-full gap, the widening ADR 0372 records (not tuned). A moment not printed, or not
finite, in any run does not validate and stays in the table. A benchmark moment of a run whose base
was not stationary is void (reports/flagship-plan-2026-11-17.md section 2): it does not validate,
and its values stay in the table. Counts are discrete, so they are held to (1) and (3) only (RFC
0353 asks the ranking of continuous moments).

    python3 scripts/pack_validation_compare.py OUT

The bands are read from crates/ceteris-calibrate/bands.toml, or the file CETERIS_BANDS names.
"""

import math
import os
import re
import sys
import tomllib
from collections.abc import Callable
from pathlib import Path

SETTINGS = ["off", "e1", "e3", "nu", "st", "eps0"]
DISCRETE = {"G3 ACR wrong sign", "x10 ticks"}
# a signed infinity before the plain number, so "-inf" is read whole
NUM = r"(-?inf|NaN|nan|[-+0-9.eE]+)"
# ADR 0837: one unit in the fourth significant figure the D3 table prints
RANK_RTOL = 1e-3

# RFC 0350 bands per moment, read from the one bands file that every gate scorer reads (#1456);
# the openness band covers every per-class row
BANDS_FILE = Path(
    os.environ.get("CETERIS_BANDS")
    or Path(__file__).resolve().parent.parent / "crates/ceteris-calibrate/bands.toml"
)
Band = Callable[[float], bool]
# each moment printed here, with the id of its band in the bands file
MOMENTS = {
    "F1 hard Brexit, GBR": "F1",
    "F2 soft Brexit, GBR": "F2",
    "F3 JPN": "F3",
    "F3 EU27": "F3",
    "G1 H2 distance": "G1",
    "G3 ACR wrong sign": "G3_wrong_sign",
    "G3 ACR median": "G3_median",
    "G3 ACR correlation": "G3_correlation",
    # survival through RFC 0350's horizon; a run that ends short of it is unmeasured, not a pass
    # or a miss
    "x10 ticks": "x10_ticks",
    # RFC 0350's x10 row as RFC 0500 measures it: the world price index's max over every tick
    # (D1) and the median province-weighted welfare / ACR ratio (D2), printed only by a run that
    # survives
    "x10 index": "x10_index",
    "x10 welfare / ACR": "x10_welfare_acr",
}


BAND_KEYS = {"name", "min", "max", "below"}


def load_bands(path: Path) -> dict[str, dict[str, float]]:
    """Every table of the bands file, refused unless it holds only a string `name` and finite
    float bounds, at least one of them: the rule `ceteris_calibrate::bands` applies (#1534)."""
    with path.open("rb") as f:
        table = tomllib.load(f)
    for band_id, t in table.items():
        if not isinstance(t, dict):
            raise ValueError(f"bands file: `{band_id}` is not a table")
        if extra := sorted(t.keys() - BAND_KEYS):
            raise ValueError(f"bands file: `{band_id}.{extra[0]}` is not a band key")
        if "name" in t and not isinstance(t["name"], str):
            raise ValueError(f"bands file: `{band_id}.name` is not a string")
        bounds = [k for k in ("min", "max", "below") if k in t]
        if not bounds:
            raise ValueError(f"bands file: `{band_id}` has no bound")
        for k in bounds:
            if not isinstance(t[k], float) or not math.isfinite(t[k]):
                raise ValueError(f"bands file: `{band_id}.{k}` is not a finite float")
    return table


def make_band(b: dict[str, float]) -> Band:
    lo, hi, below = b.get("min"), b.get("max"), b.get("below")
    return lambda v: (
        not math.isnan(v)
        and (lo is None or v >= lo)
        and (hi is None or v <= hi)
        and (below is None or v < below)
    )


TABLE = load_bands(BANDS_FILE)
BANDS: dict[str, Band] = {name: make_band(TABLE[i]) for name, i in MOMENTS.items()}
openness_band = make_band(TABLE["G2"])
X10_HORIZON = int(TABLE["x10_ticks"]["min"])


LINES = [
    (rf"^hard Brexit: GBR {NUM}", [("F1 hard Brexit, GBR", 1)]),
    (rf"^soft Brexit: GBR {NUM}", [("F2 soft Brexit, GBR", 1)]),
    (rf"^border x1\.1: JPN {NUM}, GBR {NUM}, EU27 {NUM}", [("F3 JPN", 1), ("F3 EU27", 3)]),
    (rf"^H2 distance \(diagnostic[^:]*: {NUM}", [("G1 H2 distance", 1)]),
    (
        rf"^ACR x1\.1 province: \d+ countries, {NUM} of the wrong sign, median {NUM} .*correlation {NUM}",
        [("G3 ACR wrong sign", 1), ("G3 ACR median", 2), ("G3 ACR correlation", 3)],
    ),
]
OPENNESS = re.compile(rf"^openness (.+): model {NUM}, ICIO {NUM}, ratio {NUM}")
X10 = re.compile(r"^border x10: (?:(\d+) ticks,)?")
X10_INDEX = re.compile(rf", index max {NUM}")
X10_WELFARE = re.compile(rf", welfare / ACR median {NUM}")
BASE = re.compile(r"^base scorable: (Ok|Err)")
# the x10 welfare moment's own base, at 1,500 ticks
X10_BASE = re.compile(r"^base scorable x10: (Ok|Err)")
X10_ON_BASE = {"x10 welfare / ACR"}
# the x10 moments are judged on their own base (X10_BASE), never the 1,200-tick one
X10_MOMENTS = {"x10 ticks", "x10 index", "x10 welfare / ACR"}
# libtest run on one thread prints a test's first output after "test NAME ... " on the same line
LIBTEST = re.compile(r"^test \S+ \.\.\. ")


def read(d: Path) -> tuple[dict[str, float], set[str]]:
    """The moments printed in one run directory, and those void because its base was not
    stationary (or its stationarity was not printed)."""
    moments: dict[str, float] = {}
    void: set[str] = set()
    for log in ("h2.log", "benchmark.log"):
        p = d / log
        if not p.exists():
            continue
        before = set(moments)
        base_ok = x10_base_ok = False
        for line in p.read_text(errors="replace").splitlines():
            line = LIBTEST.sub("", line)
            m = BASE.match(line)
            if m:
                base_ok = m.group(1) == "Ok"
            m = X10_BASE.match(line)
            if m:
                x10_base_ok = m.group(1) == "Ok"
            for pattern, names in LINES:
                m = re.match(pattern, line)
                if m:
                    for name, g in names:
                        moments[name] = float(m.group(g))
            m = OPENNESS.match(line)
            if m:
                moments[f"G2 openness {m.group(1)}"] = float(m.group(4))
            m = X10.match(line)
            if m:
                # a panic or an error stops the run: no ticks survived to count
                moments["x10 ticks"] = float(m.group(1)) if m.group(1) else 0.0
                for name, pattern in (("x10 index", X10_INDEX), ("x10 welfare / ACR", X10_WELFARE)):
                    found = pattern.search(line)
                    if found:
                        moments[name] = float(found.group(1))
        if log == "benchmark.log" and not base_ok:
            void |= set(moments) - before - X10_MOMENTS
        if log == "benchmark.log" and not x10_base_ok:
            void |= X10_ON_BASE & (set(moments) - before)
    return moments, void


def band(name: str) -> Band:
    return openness_band if name.startswith("G2 openness") else BANDS[name]


def tied(a: float, b: float, rtol: float) -> bool:
    return abs(b - a) <= rtol * max(abs(a), abs(b))


def ranks(xs: list[float], rtol: float = RANK_RTOL) -> list[float]:
    """Average ranks, ties shared. In ascending order each group starts at its smallest value and
    takes every later value tied to that one, so a chain of small steps does not merge."""
    order = sorted(range(len(xs)), key=lambda i: xs[i])
    r = [0.0] * len(xs)
    i = 0
    while i < len(order):
        j = i
        while j + 1 < len(order) and tied(xs[order[i]], xs[order[j + 1]], rtol):
            j += 1
        for k in range(i, j + 1):
            r[order[k]] = (i + j) / 2
        i = j + 1
    return r


def spearman(a: list[float], b: list[float]) -> float:
    ra, rb = ranks(a), ranks(b)
    ma, mb = sum(ra) / len(ra), sum(rb) / len(rb)
    cov = sum((x - ma) * (y - mb) for x, y in zip(ra, rb))
    va = sum((x - ma) ** 2 for x in ra)
    vb = sum((y - mb) ** 2 for y in rb)
    if va == 0 or vb == 0:
        return 1.0 if va == vb else math.nan
    return cov / math.sqrt(va * vb)


def sign(x: float) -> int:
    return (x > 0) - (x < 0)


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: pack_validation_compare.py OUT", file=sys.stderr)
        return 2
    out = Path(sys.argv[1])
    read_runs = {(k, s): read(out / f"{k}-{s}") for k in ("full", "small") for s in SETTINGS}
    runs = {key: moments for key, (moments, _) in read_runs.items()}
    void = {key: v for key, (_, v) in read_runs.items()}
    found = {n for m in runs.values() for n in m}
    names = list(BANDS) + sorted(n for n in found if n not in BANDS)

    print(f"# RFC 0353 D3: small pack against full pack ({out})")
    print()
    print("| Moment | Verdicts agree | Ranking (Spearman) | Signs agree | Validated | Largest small - full |")
    print("|---|---|---|---|---|---|")
    validated = []
    for n in names:
        full = [runs["full", s].get(n) for s in SETTINGS]
        small = [runs["small", s].get(n) for s in SETTINGS]
        missing = [s for s, f, m in zip(SETTINGS, full, small) if f is None or m is None]
        if missing:
            print(f"| {n} | - | not printed in {', '.join(missing)} | - | no | - |")
            continue
        nonfinite = [s for s, f, m in zip(SETTINGS, full, small) if not (math.isfinite(f) and math.isfinite(m))]
        if nonfinite:
            print(f"| {n} | - | not finite in {', '.join(nonfinite)} | - | no | - |")
            continue
        unsettled = [s for s in SETTINGS if n in void["full", s] or n in void["small", s]]
        if unsettled:
            print(f"| {n} | - | base not stationary in {', '.join(unsettled)} | - | no | - |")
            continue
        if n == "x10 ticks":
            short = [s for s, f, m in zip(SETTINGS, full, small) if any(0 < v < X10_HORIZON for v in (f, m))]
            if short:
                print(f"| {n} | - | short of {X10_HORIZON} ticks in {', '.join(short)} | - | no | - |")
                continue
        ok_band = band(n)
        v_bad = [s for s, f, m in zip(SETTINGS, full, small) if ok_band(f) != ok_band(m)]
        rho = spearman(full, small)
        same_rank = n in DISCRETE or ranks(full) == ranks(small)
        s_bad = [s for s, f, m in zip(SETTINGS, full, small) if sign(f) != sign(m)]
        ok = not v_bad and same_rank and not s_bad
        gaps = [m - f for f, m in zip(full, small)]
        gap = max(gaps, key=abs)
        at = SETTINGS[gaps.index(gap)]
        if ok:
            validated.append((n, gap, at))
        print(
            f"| {n} | {'yes' if not v_bad else 'no: ' + ', '.join(v_bad)} "
            f"| {'not asked (count)' if n in DISCRETE else 'equal' if same_rank else 'differs'} ({rho:.3f}) "
            f"| {'yes' if not s_bad else 'no: ' + ', '.join(s_bad)} "
            f"| {'yes' if ok else 'no'} | {gap:+.4g} ({at}) |"
        )
    print()
    print(f"Validated: {len(validated)} of {len(names)} moments.")
    for n, gap, at in validated:
        print(f"- {n}: largest small - full gap {gap:+.4g} ({at})")
    print()
    print("Values per setting:")
    print()
    print("| Moment | " + " | ".join(f"{s} full / small" for s in SETTINGS) + " |")
    print("|---|" + "---|" * len(SETTINGS))
    for n in names:
        cells = []
        for s in SETTINGS:
            f, m = runs["full", s].get(n), runs["small", s].get(n)
            cells.append(" / ".join("-" if v is None else f"{v:.4g}" for v in (f, m)))
        print(f"| {n} | " + " | ".join(cells) + " |")
    return 0


if __name__ == "__main__":
    sys.exit(main())
