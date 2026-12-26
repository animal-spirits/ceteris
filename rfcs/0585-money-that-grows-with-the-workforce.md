# RFC 0585. Money that grows with the workforce, and the moving reference without trend tables

Status: accepted
Date: 2026-12-24
Design sections: 4.4, 8.2, 8.6, 15.3; econ SPEC (Moving reference); pop SPEC (Labour force and heads)
Release: 1.0, P4 Branch F (#211)
Research: [balanced-growth spike](../docs/research/balanced-growth-spike-2026-11-30.md)

## Summary

The labour force has followed births, ageing and migration since RFC 0583, so a run can now be held
against the moving reference of ADR 0243. The first comparison failed, and the cause was money: the
world's money stock never changes, so a growing economy goes through years of falling prices in which
people buy less than they make. This RFC lets each country's money grow with what its workforce adds to
output. With that, 25 years of births and ageing stay within ADR 0243's 1%, without the trend columns
and the change to the calibration that ADR 0243 planned.

## What the comparison showed

P2 fixture, calibrated, initial drift off. The reference is the static equilibrium of the run's own
labour force and heads at each month. Largest gaps over all provinces and goods, relative and over the
price index. Measured on this branch, 2026-12-24.

First with labour growing at a constant rate a month, 25 years:

| Case, frictionless | Wages | Prices |
|---|---|---|
| no growth | 8e-12 | 1.1e-11 |
| 0.1% a month everywhere, money fixed, largest | 0.7% | 1.3% |
| the same with the fixed factor growing alike, money fixed, largest | 0.6% | 1.6% |
| the same with the fixed factor and money growing alike, constant from year 15 | 0.17% | 0.33% |

With money fixed, spending per person falls behind output per person for about 15 years, by 2.2% at the
most, until expected inflation has learnt the fall in prices. Food gains 2% in jobs and services lose
1.4%, as if everyone were poorer. When money grows alike the gap settles, at two to four months of
growth: goods in transit and stocks have to grow too, which no static equilibrium has.

Then with cohorts, the four countries' age groups growing 1.8%, 1.2%, 0.6% and 0% a year and schooling on:

| Largest gap in 25 years of year ends | Wages | Prices |
|---|---|---|
| frictionless, money fixed | 1.2% | 2.4% |
| frictionless, D1 option A | 0.72% | 0.86% |
| frictions on, money fixed | 2.6% | 2.2% |
| frictions on, D1 option A | 1.5% | 1.1% |

## Decisions

### D1. Who supplies the money of a growing economy?

ADR 0243 puts the price trend at 0 until P5a sets an inflation target, which assumes that money grows
with output. Nothing in the model does that. Over a century and 38 countries the ratio of money to GDP
moves with the interest rate and little else (Benati, Lucas, Nicolini and Weber 2021), so money has to
keep pace with output if prices are to hold.

Options:

- A. With population on, each country's mint pays its pops every month in proportion to the money they
  hold, by the output its workforce adds: each enterprise's value added times its labour share times its
  province's labour growth (Solow 1957). It takes money back where the workforce shrinks.
- B. The same by labour alone, money per worker constant. Labour has diminishing returns while capital is
  fixed, so prices would rise 0.7% a year on the test above. Under the money anchor (`trade.anchor`),
  which holds the price level, the extra money piles up instead: prices are 4.9% off after 25 years, against
  2.1% with A.
- C. By potential output, productivity and capital included. A fall in productivity would then take money
  out of people's accounts in the same month.
- D. Money stays fixed, and prices fall as the economy grows.
- E. A constant rate for each country from 1995 to 2005 data. It would drift from the population the run has.

Recommendation: A. It is neutral among people of a country, it follows the population the run has, and it
is the only one of the simple rules that keeps prices near constant under both price rules (0.2% a year on
the test above). When P8 brings trend productivity (#220), its growth joins the factor.

The payment is a posting of the `money_scale` flow from the mint, so the accounts close as for that edit
(ADR 0909). The balance the consumption rule carried over grows alike. The money anchor's `M0` grows with
its currency's money, so the anchor's target does not move.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1011

### D2. What does the moving reference need from the pack and the calibration?

ADR 0243 planned a labour-force trend per country from ILOSTAT, shipments in the first month's pipelines
deflated at that trend, and tests on both.

Options:

- A. Nothing. The reference at a month takes the run's labour force and heads of that month, as the tariff
  comparison's takes the drift of its month (ADR 0594). No trend columns, and the calibration stays at the
  steady state of 2000.
- B. As planned.

Recommendation: A. The first year needs no better start: with frictions on, its largest gaps (2.1% on
wages, 0.6% on prices) are smaller than the tenth year's (2.8%, 1.1%), which is the test ADR 0243 set for
the deflated pipelines. B would add a source, two steps of calibration and a recalibrated pack for
nothing that a test can see.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1012 (amends ADRs 0243 and 0421)

The tests that remain, and two readings changed after the results were seen:

- `growing_countries_stay_within_one_percent_of_the_moving_reference` and
  `no_burn_in_against_the_moving_reference` stand as ADR 0243 set them, on the cohorts above.
- Trade shares are compared in points: at most 0.24 in 25 years. Relative to the share itself the largest gap
  is 2.0%, because buyers answer a price gap four to five times over. A 1% band on that would ask for 0.2%
  on prices.
- `common_trend_moves_no_detrended_quantity`, at 1e-9, is withdrawn. Growth has to fill pipelines and
  stocks, so no growing run can sit on a static equilibrium. The table above has what it measured.

## Limits, recorded

- The gap is about two to seven months of growth. Countries whose labour force grows faster than about 2% a
  year, as in the Gulf after 2000, will be further off than 1%: with one country at 3.7% a year and money per worker constant, the fixture
  reaches 2.1% on wages and 2.7% on prices.
- The cohorts age once a year, so the workforce jumps in January and with frictions on the gap on wages
  doubles for some months.
- With population off nothing changes, and the initial drift still grows productivity on fixed money.

## Left to other issues

- The wage rule's growth term `g_i` (ADR 0421) waits for P8's trend productivity, #220.
- Full-width money for pops and enterprises (ADR 0243, option (a)) is its own issue, #1787. It moves every
  golden once. Real growth does not need it: ADR 0106 found room for 13,000 times the money of 2000.

## Tests, fixed before the code

1. The two moving-reference tests above.
2. Each country's money grows by its own factor from its currency's mint, with the carried balances and the
   anchor's `M0` (`money_grows_with_each_countrys_output`).
3. Runs with population off are bit-identical: every golden holds.

## Spec changes

- Section 4.4; econ SPEC (Moving reference); pop SPEC (Labour force and heads); P4 plan, Branch F.
- `specs/COUPLINGS.md`: row 24. `specs/SWITCHES.md`: population.
