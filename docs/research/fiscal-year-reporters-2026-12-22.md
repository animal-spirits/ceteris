# Fiscal-year reporters in the fiscal tables

Date: 2026-12-22. Issue #1685 (found under #1668). Feeds RFC 0552.

## Question

ADR 0892 reads every fiscal series "for the origin year, else the latest of the five years before
it, never a later one". The model's 2000 flows are calendar 2000. Several sources label a
fiscal-year reporter's year by a convention of their own, so "2000" can be a twelve-month span
that starts or ends up to nine months away from calendar 2000, and the same country's "2000" can
be different spans in two sources. Revenue Statistics' Australian "2000" is July 2000 to June 2001,
after the 1 July 2000 GST, while tick 0 is January 2000 under the wholesale sales tax. Which
span should each fiscal table read for calendar Y?

## Criterion, fixed before the comparison

An option passes when all three hold:

1. Same quantity. Every country's value estimates its calendar-Y ratio, the quantity a calendar
   reporter's value is and the engine's 2000 flows are.
2. Same rule across sources. A country's spans in two sources resolve to the same calendar
   year, whatever each source's label.
3. Data only. Nothing the builder cannot read from the sources and their own notes; no
   interpolation of a missing year.

## Evidence

**Conventions by source.**

| Source | Rule | Fiscal-year reporters met (2000) |
| --- | --- | --- |
| OECD Revenue Statistics, members | label is the year the fiscal year begins | Australia and New Zealand (July to June), Japan (April to March), Canada federal and provincial (April to March, "2005 and earlier"; another sentence of the same note says calendar from 2001, to be checked); UK and US calendar |
| OECD Revenue Statistics, regional editions | not found (country notes unreachable) | builder reads each country's "Details of tax revenue" note |
| WDI government finance (IMF GFS) | majority of months: "assigned to the calendar year containing the larger share of the fiscal year period"; a fiscal year ending before 30 June is the earlier year, on or after 30 June the later; relabelled, not converted | Australia's WDI "2000" is July 1999 to June 2000, a year apart from Revenue Statistics' |
| IMF WEO and Fiscal Monitor (and so the World Bank Fiscal Space database, built on them) | the same majority rule; spans in the WEO appendix "Economies with exceptional reporting periods" | April to March: India, Iran, Myanmar, Lesotho, Afghanistan, Hong Kong, Singapore, Botswana, Jamaica, Barbados, Eswatini, St. Lucia; July to June: Pakistan, Egypt, Bangladesh, Bhutan, Ethiopia, Mauritius, Bahamas, Tonga, Samoa; August to July: Nepal, Fiji; October to September: Thailand, Haiti, Trinidad and Tobago |
| Eurostat COFOG | calendar year (ESA 2010) | none |
| WHO GHED (via WDI) | a fiscal year beginning in July goes to the later calendar year | as WDI |
| UIS education expenditure | the twelve-month period ending in the reference year | label is the year the fiscal year ends |

Sources: OECD "Details of tax revenue" country notes, read through allthatstats.com's mirror of the
OECD metadata (secondary); World Bank Data Help Desk article 201203; IMF Fiscal Monitor October
2023 methodological appendix; IMF WEO database appendix, October 2025; World Bank Fiscal Space
database list of indicators and WPS 8157; Eurostat gov_10a_exp metadata; WDI SH.XPD.PUBL.ZS
metadata; UIS glossary; Eurostat UOE methodology.

**Conversion practice.** The IMF and World Bank relabel by the majority of months and do not
convert. The UNESCO-OECD-Eurostat collection weights the school years that overlap a financial
year by their overlap to put enrolment on the financial year, a time-weighting precedent. No IMF
or OECD formula for calendarising fiscal ratios was found.

**What the shift does.** Up to six months under the majority rule, nine under Revenue Statistics'
begin-year label for April-to-March reporters, and twelve between two sources for Australia. A
reform inside the window moves a whole instrument: Australia's general consumption taxes change
code (5112 to 5111) at 1 July 2000; India's state sales taxes and Pakistan's GST changes fall
inside such windows in other years.

## Options

- A. Calendarise. A curated table records, per source and country, the fiscal year's first month
  and the source's labelling rule, with the note it comes from; the builder maps each labelled
  value to its span, and the calendar-Y value is the overlap-weighted combination of the (at most
  two) fiscal years overlapping Y: levels in national currency over calendar-Y GDP where the
  source publishes levels (Revenue Statistics), else the overlap-weighted mean of the ratios. A
  country with only one overlapping fiscal year in its source takes that one, flagged. ADR 0892's
  window applies to calendar years: a fiscal year may be read if it overlaps the window.
- B. Majority of months for every source (the IMF and World Bank rule): passes 2 and 3; fails 1
  by up to six months, and keeps half a reform year on the wrong side.
- C. The fiscal year containing 1 January Y (the system in force at tick 0): fails 1 by up to
  nine months the other way, and treats calendar and fiscal reporters differently.
- D. Labels as published (ADR 0892 as it stands): fails 1 and 2; Australia's revenue and its
  WDI-based fallbacks describe years twelve months apart.

Option A passes all three: the overlap weights are the same rule for every source, every value is
a calendar-Y estimate, and it combines published values only, the two adjacent ones a calendar
reporter's year itself spans. Under the ratio fallback the error against a levels calendarisation
is second order (the ratios' covariance with GDP growth within a year).

## Limits

- The OECD member notes were read through a secondary mirror; the regional editions' notes and the
  WDI country "Special Notes" could not be read here. The builder reads every source's own note
  and fails when a country's note names a fiscal year the table lacks.
- Canada's Revenue Statistics note is ambiguous for 2000 (April-to-March "for 2005 and earlier",
  calendar "from 2001"); the builder resolves it from the note's full text.
- Calendar Y needs the fiscal year that begins in Y for reporters whose year starts after
  January, so its data reach into Y+1; calendar reporters' own Y values cover Y itself, so the
  target is the same quantity.

## Sources

- OECD, Revenue Statistics, "Details of tax revenue" country notes (via allthatstats.com).
- World Bank, Data Help Desk, "How are fiscal years treated in WDI?" (article 201203); WDI series metadata SH.XPD.PUBL.ZS and GC.REV.XGRT.GD.ZS.
- IMF, Fiscal Monitor, October 2023, methodological and statistical appendix; World Economic Outlook database appendix, October 2025.
- World Bank, Fiscal Space database, list of indicators (2026); Kose, Kurlat, Ohnsorge and Sugawara (2017), WPS 8157.
- Eurostat, gov_10a_exp metadata; UOE joint data collection methodology. UNESCO UIS glossary.
- UN Statistics Division, SNAAMA metadata notes.
