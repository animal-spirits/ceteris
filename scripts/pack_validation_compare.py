"""RFC 0353 D3 (#588): does the small pack predict the full pack?

Reads OUT/{full,small}-SETTING/{result.md,h2.log,benchmark.log} written by
scripts/pack_validation.sh and prints the D3 table. A moment validates when, over the six
settings, (1) its RFC 0350 verdict agrees in every setting, (2) the small pack ranks the settings
exactly as the full pack does (Spearman 1.0), and (3) no sign differs. For each validated moment
it prints the largest small-minus-full gap, the widening ADR 0372 records (not tuned).

    python3 scripts/pack_validation_compare.py OUT
"""

import math
import re
import sys
from pathlib import Path

SETTINGS = ["off", "e1", "e3", "nu", "st", "eps0"]
NUM = r"([-+0-9.eE]+|NaN|nan|inf|-inf)"

# (pattern, [(moment, group index)], RFC 0350 row)
LINES = [
    (rf"^hard Brexit: GBR {NUM}", [("F1 hard Brexit, GBR", 1)], "F1"),
    (rf"^soft Brexit: GBR {NUM}", [("F2 soft Brexit, GBR", 1)], "F2"),
    (rf"^border x1\.1: JPN {NUM}, GBR {NUM}, EU27 {NUM}", [("F3 JPN", 1), ("F3 EU27", 3)], "F3"),
    (rf"^H2 distance \(diagnostic[^:]*: {NUM}", [("G1 H2 distance", 1)], "G1"),
    (
        rf"^ACR x1\.1 province: \d+ countries, {NUM} of the wrong sign, median {NUM} .*correlation {NUM}",
        [("G3 ACR wrong sign", 1), ("G3 ACR median", 2), ("G3 ACR correlation", 3)],
        "G3",
    ),
]
OPENNESS = re.compile(rf"^openness (.+): model {NUM}, ICIO {NUM}, ratio {NUM}")
X10 = re.compile(r"^border x10: (.*)")
X10_TICKS = re.compile(r"^(\d+) ticks,")
VERDICT = re.compile(r"^\| (F[1-3]|G[1-3]) \|.*\| (pass|miss|void) \|$")


def number(s: str) -> float:
    return float(s.replace("NaN", "nan"))


def read(d: Path) -> tuple[dict[str, float], dict[str, str], dict[str, str]]:
    """Moments, their RFC 0350 rows, and the verdict of each row, for one run directory."""
    moments: dict[str, float] = {}
    rows: dict[str, str] = {}
    text = ""
    verdicts: dict[str, str] = {}
    for log in ("h2.log", "benchmark.log"):
        p = d / log
        if p.exists():
            text += p.read_text(errors="replace")
    for line in text.splitlines():
        for pattern, names, row in LINES:
            m = re.match(pattern, line)
            if m:
                for name, g in names:
                    moments[name] = number(m.group(g))
                    rows[name] = row
        m = OPENNESS.match(line)
        if m:
            name = f"G2 openness {m.group(1)}"
            moments[name] = number(m.group(4))
            rows[name] = "G2"
        m = X10.match(line)
        if m:
            t = X10_TICKS.match(m.group(1))
            # a panic or an error stops the run: no ticks survived to count
            moments["x10 ticks"] = float(t.group(1)) if t else 0.0
            rows["x10 ticks"] = "x10"
            # x10 has no band: survival is its verdict
            verdicts["x10"] = "pass" if t else "miss"
    p = d / "result.md"
    if p.exists():
        for line in p.read_text().splitlines():
            m = VERDICT.match(line)
            if m:
                verdicts[m.group(1)] = m.group(2)
    return moments, rows, verdicts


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
    out = Path(sys.argv[1]) if len(sys.argv) == 2 else None
    if out is None:
        print("usage: pack_validation_compare.py OUT", file=sys.stderr)
        return 2
    runs = {(k, s): read(out / f"{k}-{s}") for k in ("full", "small") for s in SETTINGS}
    names = sorted({n for (m, _, _) in runs.values() for n in m})
    row_of = {n: r for (_, rows, _) in runs.values() for n, r in rows.items()}

    print(f"# RFC 0353 D3: small pack against full pack ({out})")
    print()
    print("| Moment | Verdicts agree | Ranking (Spearman) | Signs agree | Validated | Largest small - full |")
    print("|---|---|---|---|---|---|")
    validated = []
    for n in names:
        row = row_of[n]
        full = [runs["full", s][0].get(n) for s in SETTINGS]
        small = [runs["small", s][0].get(n) for s in SETTINGS]
        missing = [s for s, f, m in zip(SETTINGS, full, small) if f is None or m is None]
        nonfinite = [s for s, f, m in zip(SETTINGS, full, small)
                     if f is not None and m is not None and not (math.isfinite(f) and math.isfinite(m))]
        vf = [runs["full", s][2].get(row) for s in SETTINGS]
        vs = [runs["small", s][2].get(row) for s in SETTINGS]
        v_bad = [s for s, a, b in zip(SETTINGS, vf, vs) if a is None or a == "void" or a != b]
        if missing or nonfinite:
            why = "not printed in " + ", ".join(missing) if missing else "not finite in " + ", ".join(nonfinite)
            print(f"| {n} | {'yes' if not v_bad else 'no: ' + ', '.join(v_bad)} | {why} | - | no | - |")
            continue
        rho = spearman(full, small)
        same_rank = ranks(full) == ranks(small)
        s_bad = [s for s, f, m in zip(SETTINGS, full, small) if sign(f) != sign(m)]
        ok = not v_bad and same_rank and not s_bad
        gaps = [m - f for f, m in zip(full, small)]
        gap = max(gaps, key=abs)
        at = SETTINGS[gaps.index(gap)]
        if ok:
            validated.append((n, gap, at))
        print(
            f"| {n} | {'yes' if not v_bad else 'no: ' + ', '.join(v_bad)} "
            f"| {'equal' if same_rank else 'differs'} ({rho:.3f}) "
            f"| {'yes' if not s_bad else 'no: ' + ', '.join(s_bad)} "
            f"| {'yes' if ok else 'no'} | {gap:+.4g} ({at}) |"
        )
    print()
    print(f"Validated: {len(validated)} of {len(names)} moments.")
    for n, gap, at in validated:
        print(f"- {n}: largest small - full gap {gap:+.4g} ({at})")
    print()
    print("Settings: " + ", ".join(SETTINGS) + ". Values per setting:")
    print()
    print("| Moment | " + " | ".join(f"{s} full / small" for s in SETTINGS) + " |")
    print("|---|" + "---|" * len(SETTINGS))
    for n in names:
        cells = []
        for s in SETTINGS:
            f, m = runs["full", s][0].get(n), runs["small", s][0].get(n)
            cells.append(" / ".join("-" if v is None else f"{v:.4g}" for v in (f, m)))
        print(f"| {n} | " + " | ".join(cells) + " |")
    return 0


if __name__ == "__main__":
    sys.exit(main())
