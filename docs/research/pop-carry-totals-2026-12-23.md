# Small cells: per-cell carries from zero bias every total down

Date: 2026-12-23
Issue: #1734 (found under #1708 and #1698)
Evidence: diagnostic `crates/ceteris-calibrate/tests/diag_1708_cdr.rs` on branch
`claude/1708-cdr-diag`, commit fea2e726 (not for merge), run on the CI pack recut for the
life-table kernel (branch `claude/1695-life-table-kernel`, 43417f0f); the departure emulation
below. Full-pack figures are the owner-side reports on #1708 and #1698 (2026-12-23).

## Question

The integer kernel rounds each cell's monthly deaths, exits and departures, and each
(province, sex)'s births, with a carry of its own that starts at zero (ADRs 0914, 0915, 0918,
0928). On the CI pack Malta's 2000 crude death rate is 6.80 per 1000 against WPP's 7.87, and on
the full pack 24 small places are below WPP. Is the carry's start the cause, and which rounding
removes it?

## Findings

1. **A zero start delays every small cell's first event.** `carried` rounds half away from zero,
   so a cell records its first event only once its cumulative expectation reaches one half. A
   cell expecting under one half in a year records none that year, and every such cell errs the
   same way. The error is a delay, not a loss: Malta's year 2 is 8.625 against 8.136 in `f64`.
2. **It moves the CI pack's small countries.** Year 2000, the kernel as `mortality_wpp` runs it
   against the same year in `f64` (`cdr_integer_against_float`):
   - Malta, 68 provinces, 399,895 persons, 7,807 nonempty cells: 6.801 (2,727 deaths) against
     8.002 (3,205.2); WPP 7.87 +/- 0.5. Cells expecting under half a death in the year hold
     703.9 expected deaths, 1.760 per 1000.
   - Slovenia (193 provinces) 9.084 against 9.617; Latvia (119 provinces) 13.588 against
     13.820.
   - The other 29 countries within 0.04 of `f64`.
3. **Smaller places lose all their deaths.** Every cell of a country divided by k
   (`carry_starts`, zero start): Malta/36 (10,780 persons) 0.000 in year 1 and 0.091 in year 2
   against 6.154 in `f64`; Malta/16 0.040 against 7.296; Slovenia/100 0.371 against 7.813;
   Latvia/100 4.360 against 12.731. The full pack shows the same pattern: Anguilla 1.60 against
   WPP 6.16, Nauru 1.16 against 7.90.
4. **An equidistributed start removes the mean bias and leaves noise.** Per-cell carries
   started at `frac((i + 1) phi) - 0.5` (a Weyl sequence; deaths alone, or deaths, exits and
   births): Malta 8.069 and 8.117 against 8.002, but Malta/36 5.182 and 5.270 against 6.154,
   Luxembourg/36 (12,114 persons) 8.156 and 7.991 against 9.022, Luxembourg/100 10.291 against
   8.818. About +/-1 per 1000 at 10,000 persons.
5. **Carrying the total one level up removes it.** `country_level_rounding`: each country's
   monthly deaths carried as one total, `round(E + K)`, and apportioned over its cells by
   largest remainder of the cells' targets (expectation plus carry, carries held to [-1, 1]);
   births the same per (country, sex) over provinces; exits per (country, age group, sex) over
   (province, education) cells. Year 1, all three (DBX):
   - Malta 7.977 against 8.002; every unscaled CI country within 0.025 of `f64` (Malta the
     worst); deaths alone (D) 7.954.
   - Years 2 and 3: Malta -0.106 and -0.076, Slovenia -0.036 and -0.022, Latvia -0.020 and
     -0.011, the rest within 0.003. Not traced.
   - Copies /36 and /100 (3,569 to 65,469 persons) within 0.141 in year 1 (Malta/36 6.013
     against 6.154); /300 (845 to 7,155 persons) within 0.374 (Malta/300 2.355 against 1.981).
   - Exits matter in small places: Malta/36 5.740 with deaths alone, 6.013 with exits too.
   - The `f64` copy does not sum its births, so births were not compared with `f64`. After three
     years Malta has 403,682 persons in `f64`, 403,769 with DBX, 404,086 with the kernel.
6. **Departures follow the same mechanism (ADR 0928).** Emulation below: 4 provinces of 176
   cells, persons per cell exponential with mean 60 (seed 1), `mu_move` 0.05 a month, 120
   months. The carried-total runs draw their cells again after the per-cell runs, so their exact
   totals differ.

   | leave share | zero start | Weyl start | province total carried over its cells |
   | --- | --- | --- | --- |
   | 0.05 | +0.158% | -0.097% | +0.001% |
   | 0.01 | -0.290% | +0.197% | -0.005% |
   | 0.002 | -3.433% (490 of 507.4; 327 of 690 cells expect under one half in 120 months) | +0.508% | +0.035% (493 of 492.8) |

   On the full pack at main cfc0933e (owner-side, #1698) the worst country of at least 100,000
   persons is Micronesia (FSM) at -1.9558% and the worst pair Greenland to Greenland at
   -2.0389%, against RFC 0562's 0.05% and 0.1%.
7. **The bound of a carried total.** Let a total's carry be the sum `R` of its members'
   carries, each member's the exact cumulative flow less the integer one (ADR 0929). If the
   total takes `U = min(cap, max(0, round(E + R)))`, the new sum `E + R - U` is within
   [-0.5, 0.5] whenever the cap does not bind, and the cap cannot push it above its old value
   when `E` is at most the cap, as for deaths (`q <= 1`) and departures: so the total's
   cumulative flow stays within one half person of its exact flow from the start of a run, for
   any number and size of members, while `E` has never exceeded the cap. Exits can break that:
   their cap is the persons less the month's deaths, and 100 persons expecting 5 exits with 99
   deaths take 1 exit and keep a carry of 4, which a later uncapped month need not bring back
   (an age-0 group of 120 expecting 10 exits with 120 deaths keeps 10, then with one newborn
   takes 1 and keeps 9 + 1/12). A member's carry stays within one person of `R w_i` only while
   no member's cap binds in the split: two cells of 100 expecting 10 exits each, with deaths of
   100 and 0, take 0 and 20 and keep carries of 10 and -10. Inferred from the definitions (cases
   from review of PR #1739), not measured. A
   country of P provinces with per-province totals is held to P / 2 instead.
8. **The Holy See's band holds no integer count.** Its 14.37 per 1000 is 10 deaths on about 696
   mean persons (inferred from the report's figures). WPP's 12.23 +/- 0.5 is 8.16 to 8.86
   deaths, so no integer count meets it in one year; the `f64` year is outside too (12.74,
   #1703).
9. **Cost.** `rounding::carried_split` scans every entry for each unit left after the floors.
   A country's cells reach 41,184 on the CI pack (GBR, 234 provinces of 176 cells), and the
   units left after the floors are up to one per cell, so the split is quadratic in the cells
   (inferred from the code, not measured).

## Departure emulation

`python3 -I carry_mech.py` reproduces finding 6.

```python
import math, random

def run(mus, T, start):
    tot_k = 0; tot_x = 0.0
    for i, mu in enumerate(mus):
        c = start(i); k = 0
        for t in range(T):
            target = mu + c
            r = max(math.floor(target + 0.5) if target >= 0 else 0, 0)
            c = max(-0.5, min(0.5, target - r))
            k += r
        tot_k += k; tot_x += mu * T
    return tot_k, tot_x

PHI = (5 ** 0.5 - 1) / 2
zero = lambda i: 0.0
weyl = lambda i: ((i + 1) * PHI) % 1.0 - 0.5
random.seed(1)
for l in [0.5, 0.05, 0.01, 0.002]:
    Ns = [max(0, int(random.expovariate(1 / 60))) for _ in range(4 * 176)]
    mus = [0.05 * n * l for n in Ns if n > 0]
    for name, s in [("zero", zero), ("weyl", weyl)]:
        k, x = run(mus, 120, s)
        small = sum(1 for m in mus if 120 * m < 0.5)
        print(f"leave {l} start {name}: integer {k} exact {x:.1f} bias {100*(k-x)/x:+.3f}%, "
              f"{small} of {len(mus)} cells expect under one half")

# The province's monthly total carried (round half away), apportioned over its cells by
# largest remainder of the cells' targets; each cell keeps target - allocation.
def nested(mus_by_prov, T):
    tot_k = 0; tot_x = 0.0
    for mus in mus_by_prov:
        K = 0.0; c = [0.0] * len(mus)
        for t in range(T):
            e = sum(mus)
            U = max(0, math.floor(e + K + 0.5))
            K = e + K - U
            tgt = [m + ci for m, ci in zip(mus, c)]
            out = [max(0, math.floor(x)) for x in tgt]
            s = sum(out)
            order = sorted(range(len(tgt)), key=lambda i: (-(tgt[i] - out[i]), i))
            j = 0
            while s < U:
                out[order[j % len(order)]] += 1; s += 1; j += 1
            order = sorted(range(len(tgt)), key=lambda i: ((tgt[i] - out[i]), i))
            j = 0
            while s > U:
                i = order[j % len(order)]
                if out[i] > 0:
                    out[i] -= 1; s -= 1
                j += 1
            c = [x - o for x, o in zip(tgt, out)]
            tot_k += U
        tot_x += sum(mus) * T
    return tot_k, tot_x

random.seed(1)
for l in [0.05, 0.01, 0.002]:
    provs = []
    for p in range(4):
        Ns = [max(0, int(random.expovariate(1 / 60))) for _ in range(176)]
        provs.append([0.05 * n * l for n in Ns if n > 0])
    k, x = nested(provs, 120)
    print(f"leave {l} nested province carry: integer {k} exact {x:.1f} bias {100*(k-x)/x:+.3f}%")
```

## Literature

Cumulative rounding keeps an uncapped running total within one half of its exact value, and rounding each
part on its own does not keep the sum (Balinski and Young 1982, Fair Representation, on the
largest remainder method; Lovelace and Ballas 2013, Computers, Environment and Urban Systems 41,
1-11, on integerising weights). Citations from memory.
