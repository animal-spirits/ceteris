# RFC 0578. Building the 2000 fiscal tables

Status: accepted
Date: 2026-12-24
Design sections: 9.6, 16; money SPEC (Pack tables)
Release: 1.0, P5a (#1776; closes #1680, #1681, #1683, #1688)
Research: [fiscal-source-layouts-2026-12-24](../docs/research/fiscal-source-layouts-2026-12-24.md)

## Summary

RFCs 0545, 0546, 0549, 0550 and 0552 fixed what `econ_revenue`, `econ_fiscal` and `econ_spending`
hold and where each value comes from. Writing the builder met six points they leave open or cannot
be followed on: what a downloaded file says about its fiscal years, where the 2000 VAT rates are,
taxes a source leaves unallocated, a pack built before the files are fetched, a series whose
licence does not allow the use, and which interest is general government's.

## Decisions

### D1. How are fiscal years put on calendar years from the files the builder reads?

ADR 0907 weights levels in national currency over calendar GDP where a source has levels, and stops
the build when a source's note names a fiscal year the table lacks. Revenue Statistics' ratios
already divide fiscal-year revenue by the same fiscal year's GDP, and none of the SDMX or CSV
downloads carries the country notes.

Options:

- A. Weight the published ratios for every source, and read the notes once: `fiscal_years.toml`
  lists each source's reporters and labels with the document they were read in. The build cannot
  check notes it does not have.
- B. Levels over calendar GDP where levels exist. It needs a calendar GDP in national currency for
  fiscal-year countries, which the national accounts of Australia and New Zealand give by fiscal
  year too, so the same problem returns in the denominator.
- C. Scrape the notes from the publications at build time. The publications are PDFs with no
  stable layout.

Recommendation: A, because a ratio of fiscal-year revenue to fiscal-year GDP has no mismatch to
repair, and the weighted mean of two such ratios differs from the ratio of weighted levels only by
the growth between the years times the difference of the ratios.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0980

### D2. Where do the VAT rates in force on 1 January 2000 come from?

ADR 0886 names Consumption Tax Trends. Its online tables start in 2005; the 2000 column is in the
2008 edition's Table 3.8, corrected by a published corrigendum, for OECD members alone.

Options:

- A. A curated `vat_rates_2000.toml`: the OECD's corrigendum, and the European Commission's list of
  VAT rates by date for the members of the Union it covers and the OECD does not. A country in
  neither has no published rate and keeps the effective path of ADR 0884. The two agree on every
  country both list.
- B. A secondary rate database for more countries. Each rate would still have to be checked against
  a national source.
- C. The 2005 rates. Rates moved in between: France's fell from 20.6 to 19.6 in April 2000 and the
  Netherlands' rose from 17.5 to 19 in 2001.

Recommendation: A, because every rate has an official source and a date.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0981

### D3. What is total revenue, and who pays the taxes a source leaves unallocated?

`other_revenue` is total revenue less the eight instruments, and spending is total revenue less the
primary balance, so the total has to be general government's.

Options:

- A. Total revenue over GDP from the first of: Eurostat's TR; OECD National Accounts total revenue
  over the same accounts' taxes and contributions (D.2, D.5, D.61, D.91), times Revenue Statistics'
  total tax ratio; Revenue Statistics' total plus the regional editions' non-tax revenue, or plus
  WDI's other revenue; WDI's revenue, for a country whose taxes are WDI's; a donor's other revenue. Income taxes that Revenue
  Statistics cannot allocate (1300) follow the country's own split of 1100 to 1200, or a donor's
  where it has neither, flagged `revenue_split`. A remainder below zero is zero.
- B. WDI's revenue for every country. It is central government's for most, so a federation's
  states and provinces would disappear from the total and not from the taxes.
- C. Leave 1300 in other revenue. It loses real income taxes from the base they fall on.

Recommendation: A, because it takes general government where a source has it, and scales each
source's level to the taxes it is added to.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0982

### D4. What does a pack hold when the files are not in the cache?

Options:

- A. The three tables are written when every file is cached and the origin has its VAT rates, and
  left out together otherwise, as the sector labour shares and foreign ownership are.
  `section.fiscal` already refuses a pack without them by name.
- B. Require them. Every pack build stops until the files are fetched and pinned, and the origins
  after 2000 cannot be built at all.

Recommendation: A, because the pack's other tables do not depend on these.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0983

### D5. Which series gives defence where COFOG is absent?

ADR 0888 reads WDI's MS.MIL.XPND.GD.ZS. Its metadata gives SIPRI's terms and not the World Bank's CC
BY: commercial use needs a paid licence and reproduction is limited to a tenth of the data. The
source manifest already rejects SIPRI for that reason (`sipri-milex`, replaced by `gmsd`).

Options:

- A. The Global Military Spending Dataset's burden (Barnum, Fariss, Markowitz and Morales 2025, CC0):
  a latent-variable estimate of military spending over GDP for every state, 1816 to 2019, from Our
  World in Data's CSV of the authors' file, which is only published for R.
- B. A donor's COFOG share for defence. It gives a country at war its peaceful neighbour's army.
- C. WDI's series, read and not redistributed. The pack's table is a redistribution.

Recommendation: A, because it is the source the manifest names for the role and covers more
countries. It is a modelled mean of several sources, SIPRI's among them, and the study says so.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0984

### D6. Which gross interest is set over general government debt, and on what does a donor's royalty ratio rest?

ADR 0889 takes WDI's interest, which is mostly central government's, over a general government debt.
ADR 0886 scales a donor's royalties by the value added of section B, which the pack does not hold.

Options:

- A. Interest is COFOG 01.7 of general government where a country reports it (its share of
  spending, times total revenue less the overall balance), then ADR 0889's chain. The royalty ratio
  is to the value added of oil, gas and refined fuels and of coal and other mining, the goods that
  pay royalties (ADR 0970).
- B. Keep WDI first. In a federation it leaves out the states' interest and keeps their debt.

Recommendation: A, because numerator and denominator then cover the same government, and the donor's
ratio multiplies the base the run charges.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0985

## Tests, fixed before the code

1. On made-up sources, a country with every source, a fiscal-year reporter, a country with WDI
   alone, one with a debt alone and one with nothing get hand-worked rows, and in each the spending
   categories sum to total revenue less the primary balance.
2. A COFOG group nobody reports and primary spending at or below zero stop the build by name.
3. The files as fetched, with rows of other sectors beside them, read back as the inputs, and a
   file without one of the codes stops the build by name.
4. In the CI subset, two merged countries' statutory rate, unrated revenue and interest rate weigh
   as ADRs 0893 and 0904 say.

## Not covered

No real file has been read yet: the OECD and Eurostat hosts refused this session, so layouts come
from the structure definitions, and a missing column or a code without values stops the build. The files
are fetched and pinned on the Mac with `scripts/fetch_table_sources.py`; the recut is #949 and
#1604. Coverage per source is then in the build's report line and is reviewed before the pin.

## Spec changes

- 9.6 and 16: the sources of D2, D5 and D6.
- Money SPEC, Pack tables: D1 to D6 and the `fiscal_year_single` column.
