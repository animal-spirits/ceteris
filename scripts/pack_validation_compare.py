"""RFC 0353 D3 (#588): does the small pack predict the full pack?

Reads OUT/{full,small}-SETTING/{h2.log,benchmark.log} written by scripts/pack_validation.sh and
prints the D3 table. A moment validates when, over the six settings, (1) its own RFC 0350 band
verdict agrees in every setting, (2) the small pack ranks the settings exactly as the full pack
does (Spearman 1.0), and (3) no sign differs. For each validated moment it prints the largest
small-minus-full gap, the widening ADR 0372 records (not tuned). A moment not printed, or not
finite, in any run does not validate and stays in the table. A benchmark moment of a run whose base
was not stationary is void (reports/flagship-plan-2026-11-17.md section 2): it does not validate,
and its values stay in the table. Counts are discrete, so they are held to (1) and (3) only (RFC
0353 asks the ranking of continuous moments).

    python3 scripts/pack_validation_compare.py OUT
"""

import math
import re
import sys
from collections.abc import Callable
from pathlib import Path

SETTINGS = ["off", "e1", "e3", "nu", "st", "eps0"]
X10_HORIZON = 1500
DISCRETE = {"G3 ACR wrong sign", "x10 ticks"}
# a signed infinity before the plain number, so "-inf" is read whole
NUM = r"(-?inf|NaN|nan|[-+0-9.eE]+)"

# RFC 0350 bands per moment, as scripts/flagship_score.sh scores them (reports/flagship-plan-
# 2026-11-17.md section 2); openness per class row and x10 are added below
Band = Callable[[float], bool]
BANDS: dict[str, Band] = {
    "F1 hard Brexit, GBR": lambda v: -0.04 <= v <= -0.0133,
    "F2 soft Brexit, GBR": lambda v: -0.02 <= v <= -0.0067,
    "F3 JPN": lambda v: v < 0,
    "F3 EU27": lambda v: v < 0,
    "G1 H2 distance": lambda v: -1.1 <= v <= -0.7,
    "G3 ACR wrong sign": lambda v: v == 0,
    "G3 ACR median": lambda v: 0.8 <= v <= 1.25,
    "G3 ACR correlation": lambda v: v >= 0.9,
    # survival through RFC 0350's horizon; a run that ends short of it is unmeasured, not a pass
    # or a miss
    "x10 ticks": lambda v: v >= X10_HORIZON,
    # RFC 0350's x10 row as RFC 0500 measures it: the world price index's max over every tick
    # (D1) and the median province-weighted welfare / ACR ratio (D2), printed only by a run that
    # survives
    "x10 index": lambda v: v <= 1.07,
    "x10 welfare / ACR": lambda v: 0.5 <= v <= 2.0,
}


def openness_band(v: float) -> bool:
    return 1 / 1.5 <= v <= 1.5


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


def ranks(xs: list[float]) -> list[float]:
    """Average ranks, ties shared."""
    order = sorted(range(len(xs)), key=lambda i: xs[i])
    r = [0.0] * len(xs)
    i = 0
    while i < len(order):
        j = i
        while j + 1 < len(order) and xs[order[j + 1]] == xs[order[i]]:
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
