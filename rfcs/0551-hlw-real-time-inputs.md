# RFC 0551. HLW's per-origin runs keep latest-vintage inputs, with the US revision effect reported

Status: accepted
Date: 2026-12-22
Design sections: 9.3, 15.4; `specs/money/SPEC.md` (Equations: policy rule; Invariants); amends ADR 0901
Release: 1.0, P5a (#1678; option D of RFC 0548)
Research: [Real-time input vintages for HLW's per-origin runs](../docs/research/hlw-real-time-inputs-2026-12-22.md)

## Summary

ADR 0899 re-runs HLW at each origin on the workbook's inputs cut at Y-1 Q3, with the quarters
before the cut at their latest vintage, as ADR 0461 allows where no open source holds a real-time
vintage. RFC 0548 left option D, real-time vintages of every input, to a study. The study fixed a
criterion first (a vintage by 1 January of every scored origin for real GDP and HLW's own core
inflation in all three economies; an open source under ADR 0461; material revisions). Revisions
are material: in a Laubach-Williams model the data part alone has a standard deviation of 0.45 pp
(Clark and Kozicki), the same order as RFC 0548's look-ahead. But no source passes coverage and
licence: Canada has no vintages before 2015 in any source found, the euro area's real-time database
starts in 2001 and is for research only, and every core-inflation vintage (Philadelphia Fed RTDSM,
ALFRED, ECB) is research-only or barred from commercial use; the OECD revisions database in the
manifest holds headline prices only, from February 2000. The runs keep latest-vintage inputs, and
each origin's report puts Cho and Williams' (2025) synthetic real-time US estimate, HLW's own
programs on real-time US data, beside the US r*0 so the size of the data part is visible. No code
or pack data change here; the report line joins #1677.

## Decisions

### D1. Do HLW's per-origin runs take real-time vintages of their inputs?

Options:

- A. No: the pre-origin values stay latest-vintage (ADRs 0461, 0899), and each origin's report
  adds Cho and Williams' (2025) synthetic real-time US r* for Y-1 Q3 beside the origin's US r*0,
  report-only, next to ADR 0901's real-time workbook comparison; reopened when an open source holds
  real GDP and HLW's core inflation vintages for the US, Canada and the euro area from 1999.
- B. Real-time where a vintage exists (US from RTDSM, euro area from the ECB database after 2001),
  latest elsewhere, flagged: economies and origins treated differently, and no core-inflation
  vintage is open.
- C. Real-time everywhere with headline-price substitutes from the OECD revisions database:
  changes HLW's inflation measure, so ADR 0901's exact replication has no HLW run to match, and
  still misses 1 January 2000.

Recommendation: A, because it is the only option that treats every economy and origin alike under
ADR 0461's open-source test, it keeps ADR 0901's exact replication of HLW's own programs, and the
report measures the error it leaves for the largest economy from HLW's authors' own real-time runs
instead of hiding it.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0906

## Earlier decisions this touches

- ADR 0899: kept; its inputs stay latest-vintage before the cut.
- ADR 0461: kept; HLW's inputs fail its open-source test for real-time vintages.
- ADR 0901: its report gains the Cho and Williams line (D1).

## Shortcuts that stay

- The pre-origin inputs are latest-vintage, so r*0 carries the data-revision error (a standard
  deviation near 0.45 pp in Clark and Kozicki's Laubach-Williams runs), reported for the US.

## Follow-ups

- #1677 (the per-origin runs, on the Mac): the report line, from the Cho and Williams spreadsheet
  pinned by hash.

## Spec changes

- `specs/money/SPEC.md`, Equations (policy rule): the inputs before the cut are latest-vintage
  (ADR 0906); Invariants: the HLW origin replication report line (ADR 0906).
