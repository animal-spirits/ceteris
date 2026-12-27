# RFC 0529. Ties in the D3 ranking and the country count of the welfare median

Status: accepted
Date: 2026-12-18
Design sections: 21.1
Release: 1.0 (P9, the next small-pack validation run; #1457)
Research: [d3-ranking-ties-2026-12-18.md](../docs/research/d3-ranking-ties-2026-12-18.md)

## Summary

ADR 0372 validates a small-pack moment only if the small pack ranks the six validation settings
as the full pack does, Spearman 1.0 (RFC 0353 D3). The compare script breaks ties by exact float
equality, so a moment that a setting does not move is ranked by the last bits of the float: G1's
H2 distance is -0.7274 in off, e1 and e3 and -0.7273 in st on the full pack, -0.7228 and -0.7229
on the small pack, and the rankings differ. The welfare / ACR statistics have no minimum country
count, and the x10 row of the final #588 campaign was a "median" over one country (#1386). This
RFC sets a relative tie tolerance for the ranking and a minimum of 10 graded countries for the
welfare / ACR quantiles and correlation. Both are pre-registered for the next D3 run; #588's
record (4 of 22 moments, 2026-12-16) stands as it was scored.

## Decisions

### D1. When do two settings tie in the D3 ranking?

Options:

- A. Exact float equality (ADR 0372 as implemented): a moment a setting does not move is ranked
  by float rounding.
- B. A relative tolerance of 1e-3: in ascending order each tie group starts at its smallest value
  and takes every later value within a relative 1e-3 of it (relative to the larger magnitude of
  the two); groups share their average rank. 1e-3 is one unit in the fourth significant figure
  the D3 table prints, the coarsest relative step of that precision, and about 0.2 percent of the
  width of the narrowest two-sided D3 band (G1 and the G3 median).
- C. A tolerance in units of each moment's band width: undefined for the one-sided bands (F3,
  the G3 correlation, x10 ticks and index).
- D. Spearman at least some value below 1.0 in place of equal rankings: admits real reversals
  of large effects, and with six settings its steps are coarse (one adjacent swap is 0.943).

Recommendation: B, because it is the indifference-zone formulation of ranking (Bechhofer 1954):
alternatives closer than a stated delta are not ranked, with delta fixed in advance from the
report's own precision, not from the validated counts. Anchored groups keep a chain of small steps
from merging. On the 2026-12-14 table, read at four figures, 1e-3 would validate 7 of 22
moments against 3 by exact ranks; the study records the count at other tolerances, which is not
monotone and played no part in the choice.

Decision: B, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18. The value was chosen
with the 588 tables seen; it applies from the next D3 run and does not rescore #588.
Row: ADR 0837

### D2. Over how few countries may a welfare / ACR statistic be computed?

Options:

- A. Any number from one (current code): a one-country "median" is scored against its band.
- B. At least 10 graded countries for the welfare / ACR quantiles (p10, median, p90) and the
  correlation; below that they are NaN, which D3 treats as not validated and every band as a
  miss. The wrong-sign count stays a count at any number.
- C. At least half of the pack's ICIO countries: depends on the pack, so the small and full
  packs would apply different floors to the same moment.

Recommendation: B, because it is the floor the project already uses for a cross-section
statistic (RFC 0526, ADR 0829: the smallest cross-section in the Monte Carlo of Qu, Timmermann
and Zhu 2023), it is the same number on both packs, and a NaN fails loud where a one-country value
passed or failed a band it was not written for. The CI pack holds 31 ICIO countries, so the floor
binds only where a run grades almost none of them, as x10 did.

Decision: B, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0838

## Spec changes

- 21.1, the small-pack paragraph: the ranking ties settings within a relative 1e-3 (ADR 0837)
  and the welfare / ACR statistics need 10 graded countries (ADR 0838). Both amend ADR 0372.

## Implementation

- `scripts/pack_validation_compare.py`: `RANK_RTOL` and anchored tie groups in `ranks`; tests in
  `scripts/test_pack_validation_compare.py`.
- `crates/ceteris-calibrate/tests/benchmark.rs`: `MIN_GRADED` in `acr_stats`, with a test at 9
  and 10 countries.

## References

- Bechhofer, R. E. (1954). A single-sample multiple decision procedure for ranking means of normal
  populations with known variances. Annals of Mathematical Statistics 25(1), 16-39.
- Qu, R., Timmermann, A. and Zhu, Y. (2023). Comparing forecasting performance in cross-sections.
  Journal of Econometrics 237(2).
