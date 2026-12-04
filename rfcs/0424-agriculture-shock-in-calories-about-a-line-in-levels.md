# RFC 0424. Agriculture's shock in calories, about a line in levels, from 1961

Status: accepted
Date: 2026-12-04
Design sections: 17 (P189); econ SPEC Pack additions; ADRs 0536, 0547
Release: 1.0, P9 (Branch A, A2; #227, #960)
Research: [re-storage-switch-2026-12-03.md](../docs/research/re-storage-switch-2026-12-03.md),
section 3 and its addendum

## Summary

The first pack build of the supply-shock table (#960, PR #970) put agriculture's annual sd at
0.0325, 1.55 times the literature check of 0.021 (Gouel and Legrand 2017, Table 2). The build's
method differs from theirs in three ways: the series (all primary cereals in tonnes, against
maize, rice, soybeans and wheat in calories), the trend (a line in logs, against a line in levels)
and the window (1980 to 1999, against 1961 to 2006). The addendum measured that the window alone
moves the value the wrong way: the same cereals series about a line in logs gives 0.0578 over 1961
to 1999 and 0.0687 over 1961 to 2006. That is the signature of a misfit trend, not of shocks: world
crop output grew close to linearly in tonnes over the period (Gouel and Legrand's own trend), so
its logarithm is concave and a straight line in logs leaves the curvature in the residuals, more of
it the longer the window. This RFC measures agriculture as the literature does, uses one trend for
all four goods, takes the longest window each source holds before 2000, and has the build reproduce
the literature value on their sample so the check compares like with like.

## Decisions

### D1. Good 0's series

Options:

- A. Gouel and Legrand's aggregate: FAOSTAT world production of wheat (item 15), rice, paddy (27),
  maize (56) and soybeans (236), each in tonnes times its energy per 100 g as produced (FAO, Food
  Balance Sheets: a handbook, 2001, Annex I: 334, 280, 356 and 335 kcal), summed. Read from the
  QCL file the pack already pins, in one pass.
- B. FAOSTAT "Cereals, primary" (item 1717) in tonnes, as built (ADR 0547): barley, sorghum,
  millet and oats weigh as much as rice per tonne, soybeans are out, and a tonne of each counts
  the same whatever it feeds.
- C. FAOSTAT's gross production value index: a separate download, and it mixes livestock.

Recommendation: A. It is the series of the literature value the switch is checked against and of
the storage models it follows (Gouel and Legrand; Roberts and Schlenker 2013 use the same four
crops in calories), the four are the internationally stored staples, and calories weigh them by
what they feed rather than by mass. Gouel and Legrand weight by Williamson and Williamson (1942);
those factors could not be read here, so FAO's handbook values stand in and the reproduction check
of D2 measures what the substitution moves.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-04.
Row: ADR 0556

### D2. The trend, the robustness figure and the literature check

Options:

- A. A least-squares line in levels on the year; the shock is the sd of ln(x / line), n - 2
  degrees of freedom (Gouel and Legrand's trend, curved in logs, two coefficients as before). The
  build report adds, per good, the sd of the log first differences over sqrt(2), the size of
  i.i.d. deviations about any constant-growth trend, as robustness; and for good 0 Gouel and
  Legrand's own measure on their sample (residuals about the line in levels, 1961 to 2006,
  centred on the last trend value and normalised to unit mean, their sd), printed against their
  0.021. The check reads FAOSTAT years after 1999 for the report only; sigma reads none.
- B. A line in logs (ADR 0536, as built): measured above to leave curvature in the residuals,
  growing with the window.
- C. A quadratic in logs (Roberts and Schlenker's default): curved too, a third coefficient, and
  not the method of the literature value, so the check would still compare unlike measures.
- D. A restricted cubic spline or Hodrick-Prescott filter: flexible enough to absorb the
  multi-year runs of good and bad harvests a storage model is about, with a smoothing choice to
  defend.
- E. First differences as the measure: no trend at all, but it doubles the weight of any
  persistence in the deviations and is not the literature's measure; kept as the robustness
  figure.

Recommendation: A. It is the literature value's own trend, so the check of D1 becomes a
reproduction; in logs it is concave, which is the shape world crop output shows over the period;
it keeps two coefficients and adds no parameter; and the first-difference figure beside it shows,
for every good, whether the trend's choice drives the value.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-04.
Row: ADR 0557

### D3. The window

Options:

- A. Each source's first year, 1961 at the earliest, to 1999: FAOSTAT (good 0) and USGS DS140
  (good 5) from 1961, EIA (goods 1 and 2) from 1980, its first year. Each row of the table
  records its own first and last year.
- B. 1980 to 1999 for every good (ADR 0536): twenty points, and agriculture's sample half of the
  literature's.
- C. Each source's full history before 2000 (DS140 from about 1900): the world wars and the
  Depression are breaks a two-coefficient trend cannot follow.

Recommendation: A. The sampling variance of an estimated variance falls as 1 / (n - 2), so 39
points against 20 about halve it; 1961 is the start of FAOSTAT and of the literature's sample;
with a trend that fits (D2) a longer window no longer inflates the value; and 1999 stays the end,
so nothing in sigma looks past the 2000 start.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-04.
Row: ADR 0558

## As built

`econ::shocks`: `CROPS` and `calories` (good 0), `line`, `detrended_sd` (D2), `differenced_sd`
and `gouel_legrand_cv` (the report's figures), per-row `first_year` and `last_year` (D3).
`read::faostat::series` reads several items in one pass; the unused cereals item code is removed.
The table's columns are unchanged. Values are not measured here: the FAOSTAT bulk file could not
be fetched in this environment. The owner-side rebuild writes them, the P2 pack golden moves with
the table's hash (a reviewed move with no other change), and the study's addendum records the
new values, the first-difference figures and the reproduction against 0.021.

## Spec changes

- spec 17, P189: the trend, the windows, good 0's series and the check (ADRs 0556 to 0558).
- econ SPEC, Pack additions: the `econ_supply_shocks.arrow` row's sd definition, good 0's series
  and the per-row window.
- ADR 0536's trend and window and ADR 0547's good 0 series are amended by ADRs 0556 to 0558.

## Tests

- `ceteris-pack` `econ::shocks` unit tests: a line in levels alone has no spread; alternating
  deviations give their size; first differences remove constant growth; the literature measure
  is the residual sd over the last trend value; a trend line below zero is an error; a missing
  year is an error.
- `ceteris-pack` `tests/read_shocks.rs`: the FAOSTAT reader returns several items in one pass;
  each good's shock on a synthetic cache with a line in levels and known deviations, with its
  window; the check equals the measure on the crops' common shape; a missing year of a crop in
  the literature sample is named.
