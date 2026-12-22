# HLW's quarterly parameters and the annual r* update: time aggregation

Date: 2026-12-22. Issue #1649 (split from #1314). Feeds RFC 0543.

## Question

`crates/ceteris-econ/src/hlw.rs` runs an annual form of the Holston, Laubach and Williams model:
one filter step a year on December's log real value added, December-on-December inflation and
December's policy rate less that inflation, with the quarterly inflation lags 2 to 4 replaced by
a second annual lag. ADR 0176 fixes the filter's variances at published values and ADR 0681 has
each covered bank (United States, Canada, euro area) use its own published parameters and every
other bank the United States', mapped to the annual form by a separate study. HLW estimate a
quarterly model. This study asks which mapping is exact, what the annual form loses, and what
test proves the result.

## What HLW publish

Read 2026-12-22 from HLW (2023), FRB New York Staff Report 1063, "Measuring the Natural Rate of
Interest after COVID-19", newyorkfed.org (`sr1063.pdf`), through a fetch of the PDF:

Model (quarterly, Section 2 and Appendix A): output gap `ỹ_t = 100 (y_t - y*_t)`;
`ỹ_t = a_y1 ỹ_{t-1} + a_y2 ỹ_{t-2} + (a_r/2) Σ_{j=1,2} (r_{t-j} - r*_{t-j}) + e_ỹ`;
`π_t = b_π π_{t-1} + (1 - b_π) π̄_{t-2,4} + b_y ỹ_{t-1} + e_π` (π̄ the mean of lags 2 to 4);
`y*_t = y*_{t-1} + g_{t-1} + e_y*`; `g_t = g_{t-1} + e_g`; `z_t = z_{t-1} + e_z`;
`r*_t = c g_t + z_t`. Inflation is the annualized quarterly growth of core PCE (US), core CPI
(Canada) and core HICP (euro area); rates are annualized on a 365-day basis; the ex ante real
rate subtracts "a four-quarter moving average of past inflation". Stage 3's observation matrix
carries a term `4c`, so `g` is quarterly growth and r* loads `c` on its annualized value. The
COVID terms (`φ d_t` on the gap and the variance scales κ for 2020 to 2022) are zero and one
outside 2020 to 2022. The signal-to-noise ratios are `λ_g = σ_g / σ_y*` and
`λ_z = a_r σ_z / σ_ỹ`, fixed by median-unbiased estimation in stages 1 and 2.

Table 1 (sample to 2022Q4; t statistics omitted; the table note says σ_g "is expressed at an
annual rate"):

| | United States | Canada | Euro area |
| --- | --- | --- | --- |
| Sample | 1961-2022 | 1961-2022 | 1972-2022 |
| λ_g | 0.073 | 0.061 | 0.039 |
| λ_z | 0.021 | 0.011 | 0.023 |
| Σ a_y (extracted as "Pay") | 0.936 | 0.946 | 0.945 |
| a_r | -0.079 | -0.077 | -0.037 |
| b_y | 0.073 | 0.049 | 0.088 |
| c | 1.128 | 1.109 | 0.953 |
| σ_ỹ | 0.452 | 0.579 | 0.318 |
| σ_π | 0.787 | 1.343 | 0.965 |
| σ_y* | 0.500 | 0.448 | 0.382 |
| σ_g | 0.145 | 0.109 | 0.060 |
| σ_z | 0.118 | 0.085 | 0.201 |
| S.E. of r*, sample average | 1.140 | 1.603 | 2.739 |
| S.E. of r*, final observation | 1.565 | 1.858 | 3.805 |

The row extracted as "Pay" is read as Σ a_y: HLW (2017, FRBSF WP 2016-11, Table 1, read the same
day) prints the same row as the sum of a_y1 and a_y2 (US 0.942). Units check from the table's own
numbers: `λ_g σ_y* = 0.073 × 0.500 = 0.0365`, four times which is 0.146, the printed σ_g of 0.145,
so σ_g is four times the quarterly shock to quarterly growth, that is the shock to annualized
growth; `λ_z σ_ỹ / |a_r| = 0.021 × 0.452 / 0.079 = 0.120`, the printed σ_z of 0.118, so σ_z is in
annualized percentage points of r*.

**Table 1 does not print a_y1, a_y2 or b_π.** Neither does HLW (2017) Table 1 nor the 2023
appendix table A1. The filter needs all three. HLW's own replication programs estimate them:
Buncic (2021, arXiv 2103.16452, Table 3, read 2026-12-22) reports the values in HLW's R files for
the 2017 model, US: a_y1 1.5399, a_y2 -0.5986, b_π 0.6708 (euro area 1.6718, -0.7225, 0.6884;
Canada 1.5161, -0.5669, 0.4991). The New York Fed's r* page (read 2026-10-26, stored copy) says the
replication code runs "using input data series provided in the 'current model estimates'
spreadsheet", and of the Laubach-Williams workbook that its "data include parameter estimates".
Whether the pinned HLW workbook (`fetch.toml`, 179,230 bytes, the one ADR 0678 reads) also carries
a parameter sheet was not checked: this session's network does not reach newyorkfed.org for
files, and no local copy exists.

## Time aggregation: the exact results

The bank sees a monthly economy and HLW's model is quarterly, so the annual form is a temporal
aggregate of the quarterly model. The standard results (Working 1960; Amemiya and Wu 1972; Harvey
1989, section 6.3; Marcellino 1999, all cited from memory), each checked numerically in
`spikes/hlw-annual-mapping/agg.py` with US Table 1 values (`simulated_facts`: one million
simulated years, seed 7):

1. A random walk sampled once every m = 4 quarters (point-in-time, as `hlw.rs` samples December)
   stays a random walk with variance `4 σ²`, exactly (simulated 3.9965 for σ = 1). Averaged over
   the year it becomes ARIMA(0,1,1): the variance of the annual change is `(2m² + 1)/(3m) σ² =
   2.75 σ²` and its first autocorrelation `(m² - 1)/(2(2m² + 1)) = 0.227` (simulated 2.7525 and
   0.2271). So z maps exactly under point sampling (`σ_z,A = 2 σ_z`) and only approximately under
   averaging, where an annual random walk drops the MA term.
2. The trend block (y*, g) point-sampled stays a local linear trend, with annual growth `G = g`
   (annualized), annual shocks `var E_y* = 4 σ_y*² + (14/16) σ_g²`, `var E_G = 4 σ_g²` and
   covariance `(6/4) σ_g²`, because growth shocks inside the year move the level by 3/4, 2/4 and
   1/4 of themselves. For the US the correlation is 0.108 (simulated 0.109). `hlw.rs` has no
   covariance term, so its trend block is exact only with one added.
3. The gap's AR(2) sampled every fourth quarter is ARMA(2,1): the AR part has roots `λ_i⁴`, so
   `A1 = λ1⁴ + λ2⁴`, `A2 = -(λ1 λ2)⁴` (US with the stand-in split: quarterly roots 0.767 ± 0.099i,
   A1 0.624, A2 -0.128), and the MA(1) part has no place in `hlw.rs`. Averaging gives a longer MA.
4. The rate-gap term and the Phillips curve have no exact annual counterpart of `hlw.rs`'s shape.
   The quarterly gap responds to the real-rate gaps of the two quarters before, which annual data
   reduce to one sample or one mean. The Phillips curve's weights (b_π on lag 1, the rest spread
   on lags 2 to 4) give a quarterly mean lag of `3 - 2 b_π` = 1.66 quarters for the US stand-in,
   under half a year; an annual equation `Π_k = β Π_{k-1} + (1 - β) Π_{k-2} + B_y Ỹ_{k-1}` matches
   that mean lag only at β = 1.59, a negative weight on the second lag, and every other choice of
   β and B_y is a fit, not a mapping.

So an exact annual form exists for z and, with a covariance term, for the trend; none exists for
the gap and inflation equations that carry r*'s identification (`λ_z` works through a_r and
σ_ỹ). Any annual parameter vector is an approximation whose error has to be measured.

## What the annual form loses, measured

`agg.py` simulates HLW's quarterly model with US Table 1 values (a_y split and b_π from Buncic's
HLW-R-file column, a_y1 moved by -0.005 so the sum is Table 1's 0.936; labelled stand-ins), a bank
with a fixed intercept of 2% on a rule `i = r_bank + π^e + 0.5(π^e - 2) + 0.5 ỹ + e_i`
(σ_i 0.5), 300 replications of 80 years, the first 20 dropped, seeds 1000 to 1299. Four filters,
each started at the true state of the period before its first observation with its true lags (the
annual-means filter at the annual means of y*, g and z), read r* at each fourth quarter:

| Filter | RMSE against true r* (pp) | RMSE against the quarterly filter (pp) |
| --- | --- | --- |
| Quarterly, HLW's model and parameters, quarterly data | 1.231 | 0 |
| Annual form, December sampling, analytic mapping (items 1 to 4, β by mean lag) | 1.257 | 0.295 |
| Annual form, December sampling, oracle benchmark (least squares on 20,000 simulated years with the true gaps and r* known) | 1.236 | 0.180 |
| Annual form, annual means, oracle benchmark | 1.265 | 0.361 |

Biases are under 0.04 pp in every row. The oracle fit is infeasible in a run (it reads the
truth) and is a benchmark, not a bound: it minimises the annual equations' residuals, not the
filter's r* error, so another annual parameter vector could sit closer to HLW's filter. Its fitted
annual Phillips curve has β 1.09 and B_y 0.154, twice b_y, which shows how far the annual
coefficients drift from the published ones.

Two readings. Tracking: the quarterly filter is best, and the annual form costs 0.4 to 3 percent
of RMSE, small against r*'s own uncertainty (HLW's sample-average S.E. is 1.14 pp for the US).
Fidelity: on identical data the measured annual forms depart from HLW's own estimate by 0.18 to
0.36 pp RMSE, so none of them could pass a replication of HLW's published path at a tolerance
tighter than that, and their gap and inflation coefficients are no longer the published ones ADR 0176 asks for.

## The exact alternative

The bank's inputs are monthly series (`monetary::Policy::step` reads the price level, real value
added and the policy rate each tick). Quarterly aggregates of them are exact, built the way HLW's
data are: real GDP for a quarter, the quarterly price level and the quarter's policy rate. With
quarterly observations HLW's stage-3 model runs verbatim, and the "mapping" is a change of units:
percent to fractions (a_r and b_y are ratios of quantities in the same units and do not change),
σ_g used as printed at its annual rate with the trend stepping `g/4` each quarter, `r* = c g + z`
with g annualized. The state is the one `hlw.rs` already carries (y*, g, z and two lags each);
the observation side needs three more inflation lags and the quarter's aggregates. ADR 0176's
"once a year" holds if the annual statistics step runs the year's four quarterly steps and sets the
intercept from the fourth. The cost is four 9-state filter steps a year per bank.

This also turns ADR 0176's test from a band check into an exact one. The replication code reads
its inputs from the current-estimates workbook, the same pinned file ADR 0678 reads, so the
filter fed those inputs with HLW's parameters and HLW's initial state must reproduce the
workbook's one-sided r*, g and output gap quarter by quarter. The COVID terms vanish before 2020,
so the test runs to 2019Q4 without them; a run's world has no stringency index and uses d = 0 and
κ = 1 throughout, which is HLW's model with those terms off.

## Where the parameter values come from

Table 1 is the 2022Q4 vintage and lacks a_y1, a_y2 and b_π; ADR 0678 reads r*0 and g0 from one
pinned vintage of the workbook, whose estimates come from parameters fitted on that vintage's
sample. One vintage throughout means taking all eleven parameters from the run behind the pinned
workbook: its parameter sheet if it has one, else HLW's 2023 replication programs (pinned like
the workbook) run on the workbook's inputs, an owner-side step like the pack build. The values go
into a curated config table with a source per value, and the exact replication test checks them:
a wrong value cannot reproduce the workbook's path. Table 1 is kept as the published cross-check
of the same quantities in an earlier vintage. Buncic's values are for the 2017 model and are used
here only as stand-ins for the experiment.

The filter's starting covariance (`hlw.rs` today: 1 pp on y*, 0.5 pp on g and z, annual units)
is a placeholder. The same replication run gives HLW's filtered covariance at the quarter before
each origin (1999Q4 for 2000), which is the bank's uncertainty at the start in HLW's own terms.

## Open points outside this study

- Look-ahead: full-sample parameters (and ADR 0678's one-sided r*0, filtered with them) use data
  after the 2019 and 2022 rolling origins. HLW's real-time workbook gives vintage estimates. This
  affects the sealed-window scoring of ADRs 0845 to 0849 and is worth its own issue.
- ADR 0176's test names the United Kingdom. HLW dropped it (ADR 0678's reasons), so the test runs
  on the three economies HLW publish.
- The bank reads true series, not reported statistics (ADR 0065); a reporting lag or revision
  would enter the quarterly aggregates unchanged.

## Sources

Read for this study (2026-12-22 unless stated):

- Holston, Laubach and Williams (2023), "Measuring the Natural Rate of Interest after COVID-19",
  FRB New York Staff Report 1063, Table 1, Section 2, Appendices A1, A2, A4.
- Holston, Laubach and Williams (2017), "Measuring the Natural Rate of Interest: International
  Trends and Determinants", working paper FRBSF 2016-11, Table 1 and equations 4 and 5 (the
  journal version, J. Int. Econ. 108, S59-S75, cited from memory).
- Buncic (2021), "On a Standard Method for Measuring the Natural Rate of Interest",
  arXiv 2103.16452, Tables 3, 6 and 12 (HLW R-file column).
- New York Fed, "Measuring the Natural Rate of Interest" page (stored copy of 2026-10-26):
  workbook and replication-code descriptions.

From memory, not reread: Laubach and Williams (2003), REStat 85(4); Working (1960), Econometrica
28(4); Amemiya and Wu (1972), JASA 67; Harvey (1989), Forecasting, Structural Time Series Models
and the Kalman Filter, section 6.3; Marcellino (1999), JBES 17(1). The formulas taken from them
are checked numerically above.

## Corrections

2026-12-22 (#1660, from review of #1658): `agg.py` printed only the analytic aggregation factors,
so it now simulates them (`simulated_facts`) and the simulated figures in items 1 and 2 are its
output. Its quarterly and annual filters started one trend step ahead of the period before their
first observation; they now start at that period's true state and lags, and `out300.txt` was
rerun with the same seeds. Before the fix: quarterly 1.229, analytic 1.257 (0.294 off the
quarterly filter), oracle 1.236 (0.178), annual means 1.268 (0.369). The oracle fit is now called
a benchmark, not a bound. The peg-break restart and the values before the origin, which the
quarterly filter needs, are decided in RFC 0544.
