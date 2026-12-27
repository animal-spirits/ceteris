# RFC 0590. Firm entry and exit in the tick

Status: accepted
Date: 2026-12-24
Design sections: 7.2, 7.4, 14.2, 15.7, 17.1; econ SPEC
Release: 1.0, P5b (#535)
Research: none; amends ADR 0202, which gives the rule

## Summary

ADR 0202 has firms enter and leave each enterprise every quarter. The kernel was written and never ran. This RFC puts it into the
tick as `section.entry_exit`, says what the number of firms does to output, gives its rates sources and connects it to the banks of RFC 0589.

## Decisions

### D1. What state does a cell carry?

ADR 0202's cell has a mass `M` and a cutoff. Output depends on neither alone.

Options:

- A. The count `M` and the size `J`, the sum of `phi^(sigma - 1)` over its firms, both relative to the base, and the lower bound of the firms' distribution. `J` is what the firms
  can sell: variety and selection in one number. When the cutoff rises by `rho`, a share `1 - rho^-zeta` of the firms closes with `1 - rho^(1 - zeta)` of
  the size, `zeta = 1.05` (Zipf). A fifth of the firms then holds 1% of the sales.
- B. The mass and the cutoff alone. A cutoff that rises and falls back leaves the survivors' higher productivity in the entrants, so every
  shock would raise productivity for good.

Recommendation: A. Entrants have the base's productivity, and the bound returns to the base as they replace the survivors.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1024

### D2. What does the size of a cell do to its output?

Options:

- A. A manufacturing cell's productivity is multiplied by `J^gamma_g`, `gamma_g = P221 / theta_g`. P221 = 0.89 is the mean product of scale and trade elasticity over the 15 industries
  of Bartelme, Costinot, Donaldson and Rodriguez-Clare (2025, Table 1). Other goods have 0, as there.
- B. `J^(1 / (sigma_g - 1))`, love of variety with ADR 0202's sigma. With `sigma = theta / 1.05` the product with the trade elasticity is above 1 for every class, and
  Kucheryavyy, Lyn and Rodriguez-Clare (2024) show that the equilibrium is then not unique.
- C. Nothing: counts are reported and output does not move.

Recommendation: A. The estimate is below the limit of 1, which the Melitz model with Pareto firms sits on. It was measured across countries; its use between
provinces of one country is an assumption, and measured gains from local density inside countries are smaller.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1025

### D3. What draws entrants?

`v = v0 (r / J)`, the value of an entrant over its cost, where `r` is the cell's expected surplus over the wage relative to the base. The level of the entry
cost (P52) cancels.

Options:

- A. `E = P220 v0 J ln v` a quarter for `v` above 1, none below. P220 = 0.0486 is the growth of firms per unit of Tobin's Q, 0.389 over two years, of Gutierrez and Philippon
  (2019, Table 1, 1974 to 1998). `v0 = 1.432` makes entry replace the firms that die, and the slope at the base is P220.
- B. ADR 0202's `eta_e M max(0, v - 1)`. The same slope, but without bound: on the CI pack a small protected cell grew 200 times in a year. The estimates come from industries with Q
  between about 1 and 3.
- C. The start-up rate's fall in 2008 to 2010, ADR 0202's source for `eta_e`. It mixes the value of entry with credit.

Recommendation: A. The later sample (1999 to 2016) gives 0.056 with a standard error of 0.082; it is the sensitivity run.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1026

### D4. What closes firms?

Options:

- A. Three things. Every firm dies with probability P219 = 0.025 a quarter (Bilbiie, Ghironi and Melitz 2012; entry and exit together turn over a fifth to a
  quarter of all firms a year in Bartelsman, Haltiwanger and Scarpetta 2004). The smallest close when the cutoff rises (D1), where the cutoff is `J / r`: the profit that just
  covers a fixed cost paid in labour. And when an enterprise's debt is written off (RFC 0589, or ADR 0112 without banks), the same share of its firms closes.
- B. The first two, as ADR 0202 has it. The bank's choice to write off or roll over would then change nothing.

Recommendation: A. Banks that roll over keep firms open in two ways: the firms whose debt they roll over stay, and so does the share `z_b` of those below the cutoff. Both are
counted as zombies. This replaces ADR 0202's lowered cutoff `phi* (1 - z_b)`, which would keep nearly every firm open at a `z_b` near 1.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1027

## Results

CI pack, border costs times 2 from month 0, against the run without the section; commit of this PR, 2026-12-24:

| Year | Manufacturing firms | Primary goods firms | Local goods firms | World output |
|---|---|---|---|---|
| 1 | -0.5% | -0.3% | -0.1% | 0.0% |
| 5 | +0.7% | +2.2% | -1.4% | +0.1% |
| 15 | +5.2% | +11.5% | -2.3% | +0.4% |

Protected cells draw firms, and local goods lose them. One cell with almost no output in 2000 ends at several thousand times its base and levels off. Without a shock nothing
moves; with banks on as well, every cell stays within 1% of its base over five years and within 6% over twenty.

ADR 0353's count of kernels without a path from a run falls from five to four.

## Shortcuts, tracked by #535

1. Entrants' costs are not paid in goods or labour (P52).
2. The interest rate does not discount an entrant's value.
3. A closed firm leaves the bank its term loan.
4. The entry and exit rates of 15.7 stay reported only until the BDS and Eurostat tables are in the pack (ADR 0495).

## Tests

1. The base is steady, and a cell's firms scale with its labour (ADR 0202's tests).
2. A higher cutoff removes exactly the share; `z_b` keeps its part; a cell without surplus shrinks and comes back.
3. The first quarter equals the run without the section, and the fixture stays near its base.
4. A write-off closes firms.
5. On the CI pack, doubled border costs move the number of firms and prices.

## Earlier decisions this touches

- ADR 0202: accepted as amended by D1 to D4.
- #1094 D3 parked the kernel until banks existed; RFC 0589 lifts that.

## Spec changes

- 7.4, 14.2, 15.7, 17.1 (P52, P219 to P221); econ SPEC, Firm entry and exit; `docs/odd.md` (system 244).

## References

- Bartelme, D., Costinot, A., Donaldson, D. and Rodriguez-Clare, A. (2025). The textbook case for industrial policy: theory meets data. Journal of Political Economy.
- Bartelsman, E., Haltiwanger, J. and Scarpetta, S. (2004). Microeconomic evidence of creative destruction in industrial and developing countries. Tinbergen Institute DP 04-114.
- Bilbiie, F., Ghironi, F. and Melitz, M. (2012). Endogenous entry, product variety, and business cycles. Journal of Political Economy 120(2).
- Gutierrez, G. and Philippon, T. (2019). The failure of free entry. NBER WP 26001.
- Kucheryavyy, K., Lyn, G. and Rodriguez-Clare, A. (2024). Grounded by gravity: a well-behaved trade model with industry-level economies of scale. American Economic Journal: Macroeconomics.
