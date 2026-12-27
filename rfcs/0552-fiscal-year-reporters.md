# RFC 0552. Fiscal tables put fiscal-year reporters on calendar years

Status: accepted
Date: 2026-12-22
Design sections: 9.6; `specs/money/SPEC.md` (Pack tables); amends ADR 0892
Release: 1.0, P5a (#1685; found under #1668)
Research: [Fiscal-year reporters in the fiscal tables](../docs/research/fiscal-year-reporters-2026-12-22.md)

## Summary

ADR 0892 reads each fiscal series for the origin year by its label. The sources label fiscal
years differently: Revenue Statistics gives Australia, New Zealand and Japan the year their fiscal
year begins, so Australia's "2000" is July 2000 to June 2001, after the 1 July 2000 GST; WDI, the
IMF's WEO and Fiscal Monitor (and the Fiscal Space database on them) give the year holding most of
its months, so Australia's WDI "2000" is a year earlier; UIS gives the year it ends. The engine's
2000 flows are calendar 2000. The study fixed a criterion first (each value a calendar-Y estimate,
one rule across sources, published values only) and found that only calendarisation passes: each
fiscal year's span from a curated table of first months and source labelling rules, and calendar Y
as the overlap-weighted combination of the fiscal years overlapping it, by levels over calendar-Y
GDP where the source has levels, else by ratios. No code or pack data change here; the builder is
#1688.

## Decisions

### D1. Which span does a fiscal table read for calendar Y when a source reports a fiscal year?

Options:

- A. Calendarise: a builder table `fiscal_years.toml` records per source and country the fiscal
  year's first month and the source's labelling rule (the year it begins, ends, or holds most of
  its months), each line with the source note it rests on; a value for calendar Y combines the
  fiscal years overlapping Y weighted by their months in Y, as levels in national currency over
  calendar-Y GDP where the source publishes levels, else as the weighted mean of the ratios; one
  overlapping fiscal year only takes it alone, flagged `fiscal_year_single`. A ratio of two
  series (a COFOG group's share of its division) is formed within each fiscal year that reports
  both, then weighted, so it stays a share. A stock dated in the calendar (the gross debt at the
  end of 1999, ADR 0889) is not averaged: it is interpolated linearly in time between the
  published fiscal-year-end stocks either side of the date, one side alone taken as it is and
  flagged `fiscal_year_single`. ADR 0892's window
  counts calendar years: a fiscal year is read when it overlaps the window, and none that begins
  after calendar Y. A source note naming a fiscal year the table lacks stops the build.
- B. The majority-of-months label for every source (the IMF and World Bank rule): one rule, but
  up to six months off calendar Y, a reform year split on the wrong side.
- C. The fiscal year holding 1 January Y: the tax system in force at tick 0, but up to nine months
  off calendar Y the other way, and calendar reporters' values are not on that basis.
- D. Labels as published: Australia's Revenue Statistics and WDI values describe years twelve
  months apart.

Recommendation: A, because the engine's start flows are calendar-year flows and calendar
reporters' values are calendar years, overlap weighting is the only rule that puts every source and
country on that quantity with published values alone (the UNESCO-OECD-Eurostat collection weights
overlapping periods the same way), and the table makes each source's convention explicit where the
sources disagree.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0907

## Earlier decisions this touches

- ADR 0892: its window counts calendar years, and fiscal years enter through D1.
- ADR 0886, ADR 0888, ADR 0903, ADR 0904: kept; each flow they read passes through D1.
- ADR 0889: kept; the end-1999 debt is a dated stock, interpolated to 31 December 1999 (D1), and
  the interest rate's gross interest a flow.

## Shortcuts that stay

- Where a source gives only ratios, calendarisation weights the ratios, not the levels; the error
  is second order.
- A reporter whose fiscal year starts after January contributes months of Y+1 to its calendar-Y
  value, as a calendar reporter's Y value spans all of Y; ADR 0812's label rule (never a later
  year) is unchanged, and no fiscal year that begins after Y is read.

## Follow-ups

- Builder (#1688, after #949): `fiscal_years.toml` from each source's own notes, the span map, the
  weighting and the flag; a test on Australia's 2000 Revenue Statistics rows (half July 1999 to
  June 2000, half July 2000 to June 2001).

## Spec changes

- 9.6: the read rule (ADR 0907).
- `specs/money/SPEC.md`, Pack tables: the read rule and the flag (ADR 0907).
