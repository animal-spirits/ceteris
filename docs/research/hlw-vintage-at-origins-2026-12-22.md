# HLW's estimates at the scored origins: the look-ahead and which vintage each origin takes

Date: 2026-12-22. Issue #1659 (from #1658). Feeds RFC 0548.

## Question

ADR 0678 starts every bank from HLW's one-sided r* and g of the quarter before the origin, read
from one pinned current-estimates workbook, and ADRs 0877 and 0878 take the filter's eleven
parameters and start covariance from the run behind that same workbook. That run is estimated on
data to its final data point. The sealed window Z (2019 to 2024) is scored from origin packs for
2019 and 2022 that may read only what was released by 1 January of their year (ADRs 0462, 0845,
0846), and S from the 2005 and 2010 origins (ADR 0849). This study measures how much of the start
and the parameters comes from after each origin, what that does to the r* path a run uses, and
which estimates each origin should take.

## Criterion, fixed before the comparison

Written before the options were compared. An option must meet three requirements, in order, and
the survivors are ranked by the remaining look-ahead, then by build cost and new sources.

1. Admissibility. Every number a run from origin Y starts with is a function only of observations
   of periods before Y that were released by 1 January Y (ADR 0462). Values of those periods may
   be latest-vintage where ADR 0461 lets non-headline data stay latest-vintage, flagged. An
   option that uses any observation of a period on or after the origin fails, at every origin,
   and inside Z it also breaks the sealed gate (ADR 0107).
2. One model, one run. Parameters, r*0, g0 and the start covariance come from one estimation of
   the model the filter runs (HLW 2023's stage 3, ADR 0875), so the start is the filter's own
   state and an exact replication test can prove every value (ADRs 0877, 0878, 0880).
3. Coverage. It works for every origin pack (2000, 2005, 2010, 2019, 2022) and for the United
   States, Canada and the euro area, from sources the pack can fetch under their terms.

## Facts in the repository (main d35bc556)

- `ceteris-pack/src/read/hlw.rs` reads r* and g for the three economies from the sheet "HLW
  Estimates" of `Holston_Laubach_Williams_current_estimates.xlsx` at Excel serial
  `q4_before(year)`, the fourth quarter before the origin: 2018Q4 for the 2019 pack and 2021Q4
  for the 2022 pack. `econ/monetary.rs` gives every other bank the mean of the three.
- `fetch.toml` pins that one file (179,230 bytes, sha256 `10bbbcfd...`); `sources.toml`
  (`ny-fed-hlw`) records it as "final data point 2026Q3, retrieved 2026-12-13". No other HLW file
  (real-time workbook, replication code) is fetched or registered.
- No HLW parameter is stored yet. `ceteris-econ/src/hlw.rs` still has the annual form, the
  placeholder start covariance and illustrative test values; the update is off in every run
  (`sections.rs`, ADR 0681, #1314). So today a run's r* is r*0 for the whole run, and once the
  implementing PR of RFC 0543 lands, the filter starts from r*0, g0 and the full-sample run's
  covariance with the full-sample parameters (ADRs 0877, 0878).
- The 2019 and 2022 origin packs are not built yet (#1573); `policy_rules_2019.toml` and
  `policy_rules_2022.toml` exist, and the build reads HLW the same way for every origin.

So the look-ahead is the same at every origin, not only at 2019 and 2022: the start quarter's
own data (Q4 GDP is first released after 1 January in all three economies; release calendars
from memory) and a parameter vector estimated on data to 2026Q3, which contains all of Z.

## What HLW publish, and when

Read 2026-12-22 (the New York Fed pages through stored copies; the files themselves could not be
opened, see Limits):

- The r* page lists, for HLW, a real-time estimates workbook, the current model estimates
  workbook and the replication code for the 2023 model (current as of 2026-08-27), with the 2017
  code archived. It says nothing about parameters by vintage in the real-time workbook.
- Real-time HLW estimates exist from 2015Q4, with a reporting gap from 2020Q3 to 2022Q3 (Cho and
  Williams 2025). The New York Fed suspended regular updates on 30 November 2020 and resumed on
  19 May 2023 with the 2023 model, updated through 2022Q4 (press release of that day).
- The last release before 1 January 2019 ran the HLW (2017) model, c fixed at 1, on data to
  2018Q3 at the latest. The last release before 1 January 2022 is the 2020Q2 one, run with the
  May 2020 COVID indicator; HLW's note of 27 May 2020 says the 2020Q1 results "should be
  discounted". No real-time estimate of 2021Q4, the 2022 origin's start quarter, was ever
  published.
- Cho and Williams (2025) build "synthetic real-time" US estimates from 1995Q4 by applying
  "estimation methods that did not yet exist" to real-time US data (Philadelphia Fed, ALFRED);
  there are none for Canada or the euro area.
- HLW (2023) Appendix A3 estimates the 2023 model on a sample ending 2019Q4 (Table A1, "Sample
  Ending 2019:Q4") and finds its estimates close to the 2017 model's there (Figure A1); Section
  2.2 takes "all parameter values as given from the 2019:Q4 estimated model" to filter 2020 to
  2022. So the 2023 programs estimate a sample that ends before 2020.

## Measured look-ahead

### Parameters

Three published parameter tables bracket the origins: HLW (2017) Table 1 (2017 model, c fixed at
1, sample to 2016Q3), HLW (2023) Table A1 (the 2023 model on a sample ending 2019Q4, p. 49) and
HLW (2023) Table 1 (the same model to 2022Q4, p. 26). The pinned run (to 2026Q3) publishes no table
that could be read here. Table A1 against Table 1 is the same model with three more years of data,
the pandemic among them, so it is the closest published measure of what the full sample adds to a
sample cut near the 2019 origin:

| Parameter | United States | Canada | Euro area |
| --- | --- | --- | --- |
| λ_g | 0.053 to 0.073 | 0.052 to 0.061 | 0.036 to 0.039 |
| λ_z | 0.031 to 0.021 | 0.016 to 0.011 | 0.032 to 0.023 |
| Σ a_y | 0.941 to 0.936 | 0.951 to 0.946 | 0.950 to 0.945 |
| a_r | -0.067 to -0.079 | -0.065 to -0.077 | -0.037 to -0.037 |
| b_y | 0.076 to 0.073 | 0.047 to 0.049 | 0.062 to 0.088 |
| c | 1.198 to 1.128 | 1.130 to 1.109 | 0.816 to 0.953 |
| σ_ỹ | 0.344 to 0.452 | 0.395 to 0.579 | 0.289 to 0.318 |
| σ_π | 0.794 to 0.787 | 1.359 to 1.343 | 0.972 to 0.965 |
| σ_y* | 0.568 to 0.500 | 0.581 to 0.448 | 0.397 to 0.382 |
| σ_g | 0.121 to 0.145 | 0.121 to 0.109 | 0.058 to 0.060 |
| σ_z | 0.157 to 0.118 | 0.096 to 0.085 | 0.246 to 0.201 |

The signal-to-noise ratios move most: the US λ_g rises by 38 percent and every λ_z falls by 28
to 32 percent, so the full-sample filter reads more of a surprise as trend growth and less as z than a
filter estimated before the origin would.

In r* terms, on simulated data (spike; the 2022 table generates the data unless stated):

- M3, the start: filtered over the same 60 years of history from the same state, the 2019-sample
  and full-sample parameters end with one-sided r* apart by an RMS of 0.22 pp (US), 0.13 pp
  (Canada) and 0.30 pp (euro area), 90th percentiles 0.37, 0.21 and 0.49 pp, means under 0.02 pp.
  With the 2017 table in place of Table A1: 0.23, 0.30 and 0.70 pp.
- M2, the path after a common start: the two filters fed the same three years from the same true
  start end each year apart by an RMS of 0.09, 0.11 and 0.12 pp (US), 0.08, 0.09 and 0.09 pp
  (Canada) and 0.10, 0.15 and 0.18 pp (euro area) at horizons 1, 2 and 3 years, means at most
  0.01 pp, and the same when Table A1 generates the data.

So the parameters alone move a run's start by a few tenths of a point in either direction, a
spread rather than a bias, and add about a tenth along the path.

### The start, r*0 and g0

No real-time estimate could be read as a number, so the size of the start's look-ahead is
bracketed from published figures:

| Comparison (r*, percentage points) | United States | Canada | Euro area |
| --- | --- | --- | --- |
| Near the 2019 origin: the 2017 model on data through 2019 (released in 2020), "around ½ percent" (Williams 2023), against the 2019 average in the 2022Q4 vintage (HLW 2023 Table 3: 0.9, 1.7, 0.6) | about +0.4 | no real-time figure found | about +0.1 |
| Historical years, 2022Q4 vintage minus 2016Q3 vintage, annual averages (HLW 2023 Table 3 against HLW 2017 Table 3): 1990, 2007 | +0.1, +0.2 | +0.3, +0.2 | +0.1, +0.2 |
| Same for g (Tables 2) | 0.0, 0.0 | -0.1, 0.0 | 0.0, -0.1 |

The first row compares a rounded statement with an annual average, so it is indicative. The
second mixes data revisions, more data and the model change of 2023, and shows that even
estimates of years long settled move by 0.1 to 0.3 pp between vintages; M3 above puts the
parameters' share of such a move at 0.13 to 0.30 pp RMS. At the 2022 origin no comparison exists:
no estimate of 2021Q4 was published before 2023.

### What a start difference does to the path

The filter is affine in its start state, with a slope that depends only on the parameters and the
start covariance, so the difference between two runs fed the same data and started apart is
exact and needs no data (spike M1, HLW 2023 Table 1 parameters, start covariance the filtered
steady state; Table A1's parameters give the same shares within 0.01). Share of an r*0
difference (g0 held) left in r* after each year:

| | 1 year | 2 years | 3 years | 5 years |
| --- | --- | --- | --- | --- |
| United States | 0.912 | 0.843 | 0.797 | 0.738 |
| Canada | 0.946 | 0.903 | 0.872 | 0.834 |
| Euro area | 0.958 | 0.915 | 0.875 | 0.806 |

A g0 one point higher with r*0 held lowers r* by 0.17, 0.29 and 0.39 pp (US) over the three
years. So the start's look-ahead passes into the scored horizons almost whole: for the US, about
+0.4 pp at the start is about +0.36, +0.34 and +0.32 pp at horizons 1 to 3. With the update off,
as today, it is the intercept itself at every horizon. These are open-loop figures: in a run the
bank's rate moves with its r*, the economy answers and the filter reads that answer, which these
figures do not include.

### By origin

| | 2019 origin | 2022 origin |
| --- | --- | --- |
| Start quarter (ADR 0678), first released after the origin | 2018Q4 | 2021Q4 |
| Quarters after the origin in the parameters' sample (to 2026Q3) | 31, all of Z | 19, Z's 2022 to 2024 |
| Last real-time release by 1 January | 2017 model, data to 2018Q3 | 2017 model with the COVID indicator, data to 2020Q2 |
| r*0, full sample against what the origin could know | US about +0.4, euro area about +0.1, Canada not found | no comparison possible |
| r*0 from the parameters alone (M3, RMS, US, Canada, euro area) | 0.22, 0.13, 0.30 | not measured; the same order if the pinned run moves as Table 1 did |
| Share of an r*0 difference left at horizons 1, 2, 3 (M1, US) | 0.91, 0.84, 0.80 | the same |
| Path from the parameters after a common start (M2, RMS, US, h 1 to 3) | 0.09, 0.11, 0.12 | not measured |

## Options

- A. Keep the full-sample estimates at every origin and document the look-ahead, flagged as
  latest-vintage. Fails requirement 1 at every origin: the parameters use data to 2026Q3, the
  start quarter's own data is released after the origin, and at 2019 and 2022 the sample holds
  the Z outcomes the run is scored on. ADR 0461 lets values of pre-origin periods be
  latest-vintage; it does not admit observations of later periods.
- B. The last real-time release before each origin (real-time workbook): r*0 and g0 of its final
  data point, and the parameters of its run. Meets requirement 1. Fails requirement 2: the 2019
  release runs the 2017 model with c fixed at 1, the 2022 release the 2017 model with the May
  2020 COVID indicator, and neither its parameters nor its covariance were found published. Fails
  requirement 3: nothing exists before 2015Q4 except the US synthetic series (methods of 2025),
  so 2000, 2005 and 2010 have no Canadian or euro-area value, and at 2022 the latest release is
  2020Q2, six quarters before the start quarter and inside the collapse HLW said to discount.
- C. Re-estimate per origin: HLW's pinned 2023 programs on the pinned workbook's input series
  cut at the last quarter released by 1 January Y (Y-1 Q3), owner-side, one run per origin. Meets
  requirement 1, with the pre-origin input values at latest vintage under ADR 0461. Meets
  requirement 2: the parameters, the one-sided r* and g at Y-1 Q3 and the covariance come from
  one run of the model the filter runs, and the filter fed the cut series reproduces that run's
  path exactly. Meets requirement 3 where the programs estimate the cut sample: HLW themselves
  estimated it to 2019Q4 (Table A1); the 2022 cut (to 2021Q3, with the COVID terms of 2020 and 2021
  but not 2022) is not verified here.
- D. As C, on real-time vintages of the input series. Removes the revision part as well. Meets
  requirements 1 and 2; requirement 3 is not established: it needs every vintage of GDP, core
  prices and policy rates back to 1961 (1972 for the euro area) as published at each origin,
  and no open source of full real-time histories for Canada and the euro area was verified.
  ADR 0461 already governs data vintages and keeps such series latest-vintage, flagged.
- E. Real-time r*0 and g0 (B) with the full-sample parameters. Fails requirements 1 and 2.

## Ranking and recommendation

Only C meets all three requirements now. D would leave less look-ahead (the revisions of
pre-origin quarters) but its coverage is unproven and it brings new sources for three economies;
it is the follow-up if a source study finds them. The residual look-ahead under C is the revision
of pre-origin values. The historical-year rows (0.1 to 0.3 pp in r*, which also hold the model
change and more data) indicate its size for settled years; quarters near the origin revise more,
so they are not a bound. It is measurable once the files can be read: the implementing
PR reports each origin's r*0 beside the real-time workbook's estimate of the same quarter where
one exists (US synthetic at every origin; Canada and the euro area at 2019 only), report-only.

Recommendation: C at every origin, the 2000 calibration pack included, because ADR 0462 holds at
every origin and the full-sample parameters are a function of Z's data for every pack. Two
consequences follow:

- The start quarter. The last quarter released by 1 January Y is Y-1 Q3, so the run's state at
  Y-1 Q4 (ADR 0878) is the run's one-step prediction from Y-1 Q3: r* and g as filtered there
  (random walks predict no change), with the predicted covariance `F P F' + Q`. This is the
  Kalman answer to "what the bank knew on 1 January", and it replaces the one-sided Q4 value of
  ADR 0678.
- Tests. ADR 0880's replication test keeps the full-sample run as the check of the filter's form
  and units. Each origin's row gets its own exact replication: fed its cut series, the filter
  equals that run's one-sided r*, g and gap at every quarter to Y-1 Q3 within 0.01 pp. The band
  test runs as a 2000 run starts, with the 2000 origin's row; its bands do not move. A cut sample
  the programs cannot estimate stops the build for that origin, with no fallback to the full
  sample.

The 2023 model is itself a later method at the 2019 and 2022 origins (its COVID terms were
designed on 2020 to 2022 data). The one-model requirement keeps it; the method's look-ahead is
recorded, not removed.

## Limits

- This session's network refused www.newyorkfed.org for file downloads (HTTP 403 from the agent
  proxy), and the fetch tool returned the workbooks as binary. No number was read from the
  current, real-time or pinned workbooks, and the replication code was not run. Every HLW figure
  above is from the papers, the press release, the speech or the blog post listed below.
- Table A1 ends at 2019Q4, a year after the 2019 origin's cut, and Table 1 at 2022Q4, before
  the pinned run's 2026Q3, so the measured parameter look-ahead is a proxy for both ends. No
  table prints a_y1, a_y2 or b_π; the spike takes them from Buncic (2021) Table 3 (HLW's R files,
  2017 model) for every set, as the earlier study did, so b_π and the a_y split do not differ
  between the sets. M2 and M3 run on simulated data, not on HLW's series.
- Release dates of Q3 and Q4 GDP are from memory; the implementing PR checks them (ALFRED for the
  US).

## Spike

`spikes/hlw-vintage/lookahead.py`, run as `python3 -I lookahead.py 300` (numpy 2.5.3), output in
`spikes/hlw-vintage/out300.txt`. M1 iterates the Kalman covariance to its steady state and
carries a unit start difference through `(I - K H) F`. M3 filters 60 simulated years with each
parameter set from the same state (seeds 3000 to 3299). M2 simulates HLW's quarterly model with a
bank on a fixed-intercept rule (as `spikes/hlw-annual-mapping/agg.py`), 300 replications, seeds
2000 to 2299, 60 years of burn-in, and filters three years with each parameter set from the true
state. The output also prints each filter's error against the true r*; both filters start from
the truth with their steady-state covariance, so those columns compare gains, not vintages, and
are not used.

## Sources

Read 2026-12-22 (stored copies where noted):

- New York Fed, "Measuring the Natural Rate of Interest",
  https://www.newyorkfed.org/research/policy/rstar (stored copy of 2026-10-26): files and code.
- New York Fed press release of 19 May 2023,
  https://www.newyorkfed.org/newsevents/news/research/2023/20230519: suspension on 30 November
  2020, resumption through 2022Q4.
- Williams (2023), "Measuring the Natural Rate of Interest: Past, Present, and Future", speech of
  19 May 2023, https://www.newyorkfed.org/newsevents/speeches/2023/wil230519 (US and euro area
  "around ½ percent" with data through 2019).
- Cho and Williams (2025), "Comparing Apples to Apples: 'Synthetic Real-Time' Estimates of
  R-Star", Liberty Street Economics, 3 March 2025,
  https://libertystreeteconomics.newyorkfed.org/2025/03/comparing-apples-to-apples-synthetic-real-time-estimates-of-r-star/
- Holston, Laubach and Williams (2023), FRB New York Staff Report 1063,
  https://www.newyorkfed.org/medialibrary/media/research/staff_reports/sr1063.pdf, Tables 1 to 3
  (pp. 26 to 28), Appendix A3 and Table A1 (p. 49) (stored copy of 2026-12-21).
- Holston, Laubach and Williams (2017), FRBSF working paper 2016-11,
  https://www.frbsf.org/economic-research/files/wp2016-11.pdf, Tables 1 to 3 (pp. 23 to 25),
  footnote 6 (stored copy of 2026-12-21).
- Holston, Laubach and Williams, "Adapting the Laubach and Williams and Holston, Laubach, and
  Williams Models to the COVID-19 Pandemic", note of 27 May 2020,
  https://www.newyorkfed.org/medialibrary/media/research/policy/rstar/LW_HLW_COVID_note (stored
  copy of 2026-12-01).
- Buncic (2021), arXiv 2103.16452, Table 3, through the earlier study
  (`hlw-annual-mapping-2026-12-22.md`), not reread.

Licence: the current workbook is registered as `ny-fed-hlw` under the New York Fed Terms of Use
(ADRs 0005, 0050; checked 2026-12-16). The real-time workbook is the same provider's Content on
the same terms. The replication code archive's own terms were not read; the implementing PR
reads them before registering it, and terms other than the Terms of Use go to Antonio (law 9).
