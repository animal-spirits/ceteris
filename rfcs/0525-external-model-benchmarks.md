# RFC 0525. External model benchmarks: Wiese et al. and BeforeIT.jl

Status: accepted
Date: 2026-12-18
Design sections: 15.4
Release: 1.0 (P9 scorer, #1502; the run is #1548)
Research: none; the papers and repositories read for this RFC are cited below

## Summary

RFC 0052 lists two external models among the scorecard's benchmarks: "the published Wiese et
al. forecasts where they overlap, and BeforeIT.jl runs for Austria and Italy as a reference (it
is AGPL-3.0, so it is run separately and never embedded)". Neither is wired in (#1502). Wiese et
al. (2024) publish no forecasts, so the first cannot be scored as written, and the second needs a
file format, a run protocol and a scoring rule before a run is worth making. This RFC settles
the three.

## Decisions

### D1. How are the Wiese et al. forecasts used?

The paper (arXiv 2409.18760v1, 27 September 2024) forecasts five aggregates of the 38 OECD
countries quarterly, from 20 origins between 2013Q1 and 2017Q4, at horizons of 1 to 3 quarters
and 1 to 3 years (sections 5.1, 5.2). Its body and Appendix A carry no data or code statement
and no link to forecasts; Table 5 gives only the median RMSE of AR(1) over all countries,
origins and 1,000 trajectories and the other models' relative improvement on it. Appendices B to
D were not read (the text available to this session ends near A.5). Its targets are quarterly
and their transform is not stated.

Options:

- A. Transcribe Table 5: a pooled relative RMSE of quarterly targets of unstated transform,
  against an AR(1) the scorer does not fit, cannot sit beside an annual per-country CRPS.
- B. Ask the authors for their forecasts: a message in Antonio's name, which is his to send.
- C. Cite, do not score: spec 15.4 names the paper as the literature result the benchmarks
  follow, and the scorecard scores it only once its forecasts are published as data, at which
  point they register as a validation source and are read like the D2 file.

Recommendation: C, because a score needs the forecasts themselves, and A would put a number in
the scorecard that measures something else. B stays open to Antonio; it changes nothing here
until a file exists.

Decision: C, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0826

### D2. What BeforeIT.jl run is made, and in what file?

BeforeIT.jl (Banca d'Italia, AGPL-3.0) implements the model of Poledna et al. (2023) and ships
calibration data for Austria and Italy. Its toolchain (Julia and its package registry) is not
reachable from agent sessions, so the run is made on the Mac.

Options:

- A. Embed the model or translate it: refused by RFC 0052 (AGPL).
- B. Run it separately and keep its quarterly output as is: the reader would need BeforeIT's
  variable names and its own aggregation, which differ by version.
- C. Run it separately and keep only annual values on the scorecard's own definitions, in a
  long CSV with header `origin,country,variable,year,member,value`: `origin` a scorecard origin
  year (2000, 2005, 2010 or 2015) that BeforeIT's shipped data cover, the run initialised at
  the first quarter of that year; `country` the ISO3 code (`AUT`, `ITA`); `variable` one of
  `gdp_growth`, `inflation`, `unemployment`, each in percent on the definitions of spec 15.4
  (growth of the calendar-year sum of real output, inflation on calendar-year mean price
  levels, unemployment the calendar-year mean rate; the year before the origin from the data
  the run starts from); `year` the calendar year, from the origin through the last year the
  run covers whole; `member` 1 to K, the same K in every row of a file, one seed each; `value`
  finite. A variable the model does not produce is left out. Inflation uses the household
  consumption price index where the model reports one, and its GDP deflator otherwise, said in
  the file's register note. The run is unconditional, with BeforeIT's defaults, at a pinned
  release, whose version, commit, seeds and K the register note records.

Recommendation: C, because the scorer then reads one format for any external ensemble, the
aggregation the model's own series use is applied once, by the run's script, and no AGPL code or
derived code enters the workspace: the output is numbers the model computed, which the licence
does not cover (FSF, GNU GPL FAQ, "Is there some way that I can GPL the output people get from
use of my program?"). BeforeIT's data are latest-vintage, so its scores are flagged and reported
apart from the real-time benchmarks, as ADR 0461 does for latest-vintage pack data.

Decision: C, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0827

### D3. How is the BeforeIT ensemble scored?

Options:

- A. As a Gaussian through its mean and variance, like ADRs 0793 to 0795: discards the shape
  the ensemble has.
- B. As an ensemble, by the model's own estimators (ADRs 0647, 0648, 0792; `ceteris_score::
  metrics`), with the Monte Carlo error of ADR 0107, reported beside the benchmarks of ADRs
  0793 to 0795 and compared with the model by the tests of ADRs 0817 and 0818 where their
  variance is positive. It is a reference, never a pass criterion.

Recommendation: B, because the same estimator for both ensembles makes their scores comparable
term by term, and with two origins and three years per country the tests are mostly refused,
which the report then says.

Decision: B, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0828

## Spec changes

- 15.4: after the benchmarks, the BeforeIT runs and the Wiese et al. citation (D1 to D3).
- `specs/p9/PLAN.md` C1: the benchmark list points here.

## References

- Free Software Foundation. Frequently Asked Questions about the GNU Licenses.
  https://www.gnu.org/licenses/gpl-faq.html
- Poledna, S., Miess, M. G., Hommes, C. and Rabitsch, K. (2023). Economic forecasting with an
  agent-based model. European Economic Review 151, 104306.
- Wiese, S. et al. (2024). Forecasting macroeconomic dynamics using a calibrated data-driven
  agent-based model. INET Oxford Working Paper 2024-06. https://arxiv.org/pdf/2409.18760
