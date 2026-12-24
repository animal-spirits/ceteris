# A country's deaths on the right ages: how the carried split starts and what it splits over

Date: 2026-12-24
Issue: #1756 (found under #1743)
Evidence: the kernel of #1743 (RFC 0563 on the life-table kernel of PR #1708, branch
`claude/1695-life-table-kernel`) on the committed CI pack of that branch, each variant behind a
switch in a scratch copy of `Cohorts::die_and_age`; the figures of the variant decided are to be
reproduced by the tests of RFC 0566.

## Question

RFC 0563 carries a month's deaths as one total per country and shares it over the country's cells
by the carried split of ADR 0929, every cell's carry zero at the start of a run. The total is
exact within one half person. Are the deaths on the right ages and in the right provinces?

## Findings

1. **No, for a run's first years in small countries.** Deaths recorded less deaths expected on the
   same month-start stocks (expected in brackets), summed over 2000:

   | Place | 0-14 | 15-49 | 50-69 | 70-89 | 90+ |
   | --- | --- | --- | --- | --- | --- |
   | Malta | -28 (41) | -112 (139) | -27 (691) | +127 (2014) | +40 (310) |
   | Slovenia | -69 (130) | -240 (1693) | -13 (5322) | +226 (10256) | +96 (1683) |
   | Latvia | -64 (375) | -139 (3946) | +36 (10468) | +102 (15477) | +65 (2377) |
   | United Kingdom | -11 (5394) | -111 (31141) | -74 (117199) | +70 (380673) | +126 (87666) |

   Malta records 27 of 139 deaths at 15 to 49. In Malta with every cell divided by 36 no one under
   50 dies in five years, against 28 expected.
2. **The cause is the zero start.** The units left after the floors go to the largest residuals. A
   cell expecting 0.01 deaths a month has a residual that climbs by 0.01 a month from zero, and
   gets its first unit only when it passes the residuals of the large cells, near one half. Until
   then the large cells, which are the old, take its deaths. In the steady state the carries
   of a total are spread evenly over an interval of length one; zero carries are far from it, and
   the distance is about one half person for every small cell (Malta has 7,807 nonempty cells).
3. **It is the cause RFC 0563 left untraced.** The old die early, the stock left is younger, and
   the crude death rate falls below the same year in `f64`: Malta -0.108 and -0.074 per 1000 in
   years 2 and 3, Malta/36 -0.540 and -0.611, still -0.830 in year 5. No criterion of ADR 0898
   sees the ages: its e0 and band rates come from the rates, and its CDR is a total.
4. **Provinces are off the same way.** Over five years the smaller half of Slovenia's 193
   provinces record 205 deaths too few of 13,908, Malta's 118 of 2,932.
5. **Variants.** B: every cell's carry starts spread over [-0.5, 0.5], summing to zero over the
   country. C: the country's total is first split over its 44 (age group, sex) groups, then each
   group's deaths over its cells, zero start. D: C with the carries of each group's cells started
   spread, summing to zero over the group. The worst gap of the five age ranges above and of the
   smaller half of the provinces after 1, 3 and 5 years, and the largest gap of the CDR to `f64`
   in years 1 to 5:

   | Place | | as now | B | C | D |
   | --- | --- | --- | --- | --- | --- |
   | Malta | ages | 139 | 70 | 2 | 3 |
   | | small provinces | 118 | 29 | 148 | 15 |
   | | CDR | 0.108 | 0.028 | 0.003 | 0.002 |
   | Slovenia | ages | 266 | 152 | 1 | 1 |
   | | small provinces | 205 | 49 | 270 | 45 |
   | | CDR | 0.036 | 0.016 | 0.001 | 0.000 |
   | Latvia | ages | 208 | 111 | 1 | 1 |
   | | small provinces | 185 | 13 | 246 | 19 |
   | | CDR | 0.020 | 0.009 | 0.001 | 0.000 |
   | Malta / 36 | ages | 96 | 9 | 2 | 2 |
   | | small provinces | 30 | 7 | 35 | 5 |
   | | CDR | 0.830 | 0.096 | 0.055 | 0.078 |
   | Slovenia / 36 | ages | 262 | 32 | 2 | 2 |
   | | small provinces | 208 | 50 | 263 | 39 |
   | | CDR | 0.518 | 0.080 | 0.009 | 0.021 |
   | Latvia / 100 | ages | 129 | 12 | 2 | 2 |
   | | small provinces | 104 | 10 | 119 | 11 |
   | | CDR | 0.595 | 0.065 | 0.019 | 0.019 |

   C puts the deaths on the right ages and leaves the provinces wrong; B leaves noise in both; D
   has both. In B the oldest group drifts as its large cells keep winning ties of phase.
6. **How the start is spread matters.** Phases from one golden-ratio sequence, restarted in every
   group, repeat the same pattern over the provinces in all 44 groups, and one Irish province was
   26 deaths off. Phases from a two-dimensional sequence, the member and the group its two
   indices, bring that to 10.
7. **Departures have the same fault, inside a province.** Each origin province's cells at a
   constant leaving rate a month, refilled monthly, five years, summed over the country's
   provinces, first year:

   | Rate, country | variant | 0-14 | 15-49 | 50-69 | 70-89 | 90+ |
   | --- | --- | --- | --- | --- | --- | --- |
   | 0.002, Slovenia | as now | +86 (7605) | +118 (25325) | -54 (10442) | -80 (4156) | -71 (155) |
   | | spread | -23 | -34 | +33 | -19 | +42 |
   | | two steps, spread cells | -10 | +67 | +8 | -11 | -55 |
   | 0.0002, Slovenia | as now | +6 (761) | +387 (2532) | -246 (1044) | -137 (416) | -15 (16) |
   | | spread | -49 | +12 | -10 | -7 | +49 |
   | | two steps, spread cells | -149 | +445 | -149 | -137 | -15 |

   A province's 44 groups are themselves small, so two steps only move the fault up: there the
   spread start over the province's cells in one step is what removes it.

8. **Exits and births do not need it.** With the code of variant D in the kernel and every carry
   started spread, the smaller half of the provinces after five years, recorded less expected, each
   country against the same run with every carry started at zero:

   | Place | deaths, spread | from zero | exits, spread | from zero | births, spread | from zero |
   | --- | --- | --- | --- | --- | --- | --- |
   | Malta | +22 of 2,956 | -132 | +12 of 74,701 | -8 | +2 of 4,077 | -2 |
   | Slovenia | -11 of 13,978 | -270 | -32 of 283,784 | +17 | +6 of 12,615 | -1 |
   | Latvia | +29 of 19,076 | -48 | -41 of 271,063 | -16 | +1 of 12,069 | 0 |
   | Cyprus | +7 of 2,812 | +6 | -6 of 85,531 | -3 | +1 of 5,104 | 0 |
   | Luxembourg | +4 of 4,377 | -3 | +1 of 98,055 | 0 | 0 of 5,703 | +1 |
   | Ireland | +3 of 34,464 | +25 | -24 of 864,257 | -20 | 0 of 58,963 | +1 |

   A twelfth of a fifth of a cell leaves each month, so exits forget their start within months; so
   do births, whose members are provinces. Spreading them is a negative result: no gain, and exits
   a little worse in all six. (The deaths' "from zero" column has the two-step split, so it is
   variant C.)

## Not measured

The destination, admission and settlement carries (ADRs 0929, 0931, 0932) also start at zero.
RFC 0562's limits on country pairs hold with them (worst pair -0.047% on this kernel over ten
years), but small destinations inside a country may be short in the first years.

## Literature

- Kuipers and Niederreiter 1974, Uniform Distribution of Sequences, ch. 2: `n a mod 1` for
  irrational `a` of bounded type fills [0, 1) with a discrepancy of order `log n / n`, against
  `n^(-1/2)` for independent draws. From memory.
- Roberts 2018, [The unreasonable effectiveness of quasirandom
  sequences](https://extremelearning.com.au/unreasonable-effectiveness-of-quasirandom-sequences/):
  in two dimensions the additive sequence with steps `1 / rho` and `1 / rho^2`, `rho` the real root
  of `x^3 = x + 1`.
- Tijdeman 1980, The chairman assignment problem, Discrete Mathematics 32: units handed out one at
  a time can keep every member within `1 - 1 / (2 m - 2)` of its cumulative share from a zero
  start, whatever the shares. So the group step can hold every (age group, sex) within about one
  person. The carried split is a greedy rule, not Tijdeman's, and its own bound is #1729. The bound
  from memory; the problem's current form is in [arXiv 2511.18546](https://arxiv.org/abs/2511.18546).
