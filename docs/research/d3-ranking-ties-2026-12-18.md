# Ties in the D3 ranking and the country count of the welfare median

Date: 2026-12-18. Issue #1457. Fed RFC 0529 (ADRs 0837, 0838).

## Question

RFC 0353 D3 (ADR 0372) validates a continuous moment only if the small pack ranks the six
settings exactly as the full pack does, ties by exact float equality
(`scripts/pack_validation_compare.py`, `ranks`). The welfare / ACR median and the G3 statistics
are computed over however many ICIO countries are graded, down to one
(`crates/ceteris-calibrate/tests/benchmark.rs`, `acr_stats`). Are these two rules sound for the
next D3 run?

## Data

The last D3 table posted with values per setting is the #588 comment of 2026-12-14 01:53Z
(validation-588b after RFC 0490: full pack from 5137dc19 and 03e30521, small pack after #1396).
The final validation-588c table (main 9ea8e2f6, x10 at ca82e95e) is on the owner's Mac; its
summary on #588 (2026-12-16) agrees with the 588b table on every moment but x10. Values are as the
table prints them, at four significant figures.

Relative gaps between adjacent settings in ascending order, smallest first (zero gaps, which are
ties at the printed precision, omitted):

| Moment | Pack | Values | Relative gap |
| --- | --- | --- | --- |
| G1 H2 distance | full | -0.7274 (off, e1, e3), -0.7273 (st) | 1.4e-4 |
| G1 H2 distance | small | -0.7229 (st), -0.7228 (off, e1, e3) | 1.4e-4 |
| F3 JPN | small | -0.004613 (e1), -0.004612 (e3) | 2.2e-4 |
| F3 JPN | full | -0.004863 (e1), -0.004861 (e3) | 4.1e-4 |
| F1 hard Brexit | full | -0.01539 (off), -0.01538 (e1, e3) | 6.5e-4 |
| G3 ACR median | full | 1.204 (e1), 1.205 (e3) | 8.3e-4 |
| G3 ACR median | small | 1.133 (e1), 1.134 (e3) | 8.8e-4 |
| G2 openness class 2 | full | 1.068, 1.069 (st) | 9.4e-4 |
| G2 openness, all goods | full | 1.042, 1.043 (st) | 9.6e-4 |
| G2 openness class 4 | full | 0.984 (eps0), 0.985 | 1.0e-3 |
| G3 ACR correlation | full | 0.938 to 0.940 | 1.1e-3 |
| F1 hard Brexit | small | -0.02286, -0.02283 | 1.3e-3 |
| F3 EU27 | full | -0.0213 (e3), -0.02126 (e1) | 1.9e-3 |
| F3 EU27 | small | -0.02779 (e3), -0.0277 (e1) | 3.2e-3 |
| G3 ACR median | full | 1.205 (e3), 1.21 (eps0), 1.216 (off) | 4.1e-3, 4.9e-3 |
| F2 soft Brexit | full | -0.007972 (off), -0.007932 (e1, e3) | 5.0e-3 |

Two kinds of near-tie appear. The price-anchor settings off, e1 and e3 leave several moments
unchanged at four figures (G1, F1, F2, openness), so their order at full precision is set by the
last bits of the float. And a setting may move a moment by a relative 1e-4 to 1e-3 (G1 under
st, F3 JPN between e1 and e3), well inside every band: the narrowest two-sided D3 band is G1's or
G3 median's, 0.4 or 0.45 wide about a centre of magnitude 0.9 or 1.03, so a relative 1e-3 is about
0.2 percent of its width. Above 1e-3 the gaps run on with no break, so the data give no natural
cut.

Validated moments on that table by tolerance (verdicts and signs as the table reports them; the
G3 wrong-sign count validates throughout):

| Relative tolerance | Validated of 22 | Added or lost against exact |
| --- | --- | --- |
| 0 (exact, ADR 0372) | 3 | |
| 1e-4 | 3 | |
| 5e-4 | 4 | + G1 |
| 1e-3 | 7 | + G1, G2 all goods, G2 class 2, G2 group [0, 4] |
| 2e-3 | 6 | + as 1e-3, - F3 EU27 |
| 5e-3 | 6 | |
| 1e-2 | 5 | |

The count is not monotone in the tolerance: a wider tie group can change the order of the groups
that remain. These counts are computed from rounded values, so a tie found here at 1e-3 may be a
rounding artefact; they illustrate, they do not decide.

The x10 welfare / ACR median in the final campaign was scored over one country in each setting
that printed it (#588, 2026-12-16; #1386): a "median" of 174.1 or 383.1 over one country. RFC
0526 (ADR 0829) refuses its cross-section test below 10 countries, the smallest cross-section in
the Monte Carlo of Qu, Timmermann and Zhu (2023).

## Reading

- A ranking criterion is a statement about differences the gate can act on. Ranking-and-selection
  theory states this as an indifference zone (Bechhofer 1954): two alternatives closer than a
  stated delta are not ranked. With delta zero the D3 verdict for a moment that a setting does
  not move turns on float rounding, which is what #1457 found.
- The tolerance has to be fixed before the next run. It should be set from something other than
  these counts. The D3 table prints four significant figures; the coarsest relative step of that
  precision is 1e-3 (one unit in the fourth figure of a mantissa near 1). A tolerance of 1e-3 ties
  every pair the report cannot tell apart; near a mantissa of 1 it also ties some pairs one unit
  apart in the fourth figure (1.0 and 1.001, relative difference 0.000999), which the report
  prints apart. It is a tolerance at the coarsest reporting step, far below the width of every
  two-sided band.
- Grouping from the smallest value of each group (an anchor) keeps the relation from chaining:
  1.0, 1.0008 and 1.0016 make two groups, not one.
- A median or correlation over fewer than 10 countries is not a statistic the band was written
  for. Below that count the value should be not finite, which D3 already treats as not
  validated and every band treats as a miss.

## Limits

- The 1e-3 value was chosen after the 588 tables were seen; it applies to the next D3 run only,
  and #588's record (4 of 22) stands.
- The validated counts above use rounded values; the next run's script reads the logs at full
  precision.

## References

- Bechhofer, R. E. (1954). A single-sample multiple decision procedure for ranking means of normal
  populations with known variances. Annals of Mathematical Statistics 25(1), 16-39.
- Qu, R., Timmermann, A. and Zhu, Y. (2023). Comparing forecasting performance in cross-sections.
  Journal of Econometrics 237(2).
