# RFC 0690. Factories by province: section C accounts of the origin, then DOSE's industry less what is not factories

Status: accepted
Date: 2026-12-30
Design sections: 5.2, 16
Release: 1.0 (#1974, #1975, with the rebuild of #1529)
Research: none; sources and numbers below

## Summary

The pack spreads each country's manufacturing (goods 3 to 6) over its provinces by DOSE, else by gridded GDP, else
by population (ADR 0014). Two faults came to light with ADR 0812, which fills a gap only from the five years up to
the origin.

1. DOSE has no value for BEL, HUN, LTU, MEX, MYS, PER and RUS from 1995 to 2000, so they fall back to gridded GDP.
   Against the dropped values of a later year it misplaces 33.5% of manufacturing in Hungary, 13.4% in Belgium and
   8.3% in Lithuania (half the sum of the absolute differences of province shares). France, the United Kingdom,
   Portugal, Ireland, Latvia and others are on gridded GDP already, because no DOSE region matches a province.
2. DOSE's `man_grp_pc_lcu` is all industry, ISIC Rev 4 sections B to F, not section C (Wenz et al. 2023, Table 2).
   Mining, power and construction pull factories towards them in every country.

Regional accounts publish section C by region for 2000 in many countries.

## Decisions

### D1. May province shares of a later year fill a gap at the origin, because they move slowly?

Options:

- A. No. ADR 0812 holds for them as for every series.
- B. Yes, flagged. The Hungarian shares of 2001 are closer to those of 2000 than gridded GDP is. But 15.4 scores
  subnational output out of sample, so a later share would leak into a scored target, and ADR 0812's reason is that a
  forecast from the origin uses only what the origin could know.

Recommendation: A. It also settles Hungary's row totals of 2001 in ADR 0287, for which D2 has values of 2000.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30.
Row: ADR 1242 (extends ADR 0812)

### D2. What places manufacturing in the provinces?

Options:

- A. A chain per country: section C of the regional accounts, latest year of ADR 0812's window; else DOSE's industry
  as D3 says; else the stand-in of D4. A table in the pack config says which regions make up which provinces; a region
  over several provinces is shared by gridded GDP. Sources: Eurostat `nama_10r_3gva` (EU, NUTS 3), BEA GDP by state,
  ONS value added by local authority, INEGI value added by state, and for Belgium, whose regional accounts begin in
  2003, wages of section D by NUTS 2 region in Eurostat's `sbs_r_nuts03`.
- B. The same sources for the seven countries alone. France, Italy, Spain and the United Kingdom would stay on gridded
  GDP or on a rest share, with the data at hand.
- C. Keep DOSE and gridded GDP.

Recommendation: A, because it is the measured quantity itself, at the origin, in about half of world manufacturing.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30. Canada (Statistics Canada, table 36-10-0402-01) joins the sources, since the check of D3 had
its accounts at hand. A region over several provinces is shared by the stand-in of D4 and not by gridded GDP alone.
Row: ADR 1243 (amends ADR 0014)

### D3. What does DOSE's industry column place where no section C account exists?

Options:

- A. The region's industry less what the pack itself puts there of mining, oil and gas, power and construction, not
  below zero, scaled to the national manufacturing.
- B. The column as it is, as today, under a level that says that it is all industry.

Recommendation: A if it passes the check below, else B.

Decision: C, the option added below, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30. It passed its check: over Canada, Denmark, Mexico and the Netherlands the median
error falls from 12.1% to 7.9%, and the worst change is 0.6 points in the Netherlands.
Row: ADR 1244 (amends ADR 0014)

### D4. Which stand-in fills a country with neither?

Options: gridded GDP, population, or their mean.

Recommendation: the one with the lowest median error in the check below.

Decision: DOSE's output of all sectors in the window where it has it, less extraction as in D3, else the mean of the shares
of gridded GDP and population, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30. Their medians, 15.4% and 17.6%, are the lowest and under 20%.
Row: ADR 1245 (amends ADR 0014)

## The check, fixed on 2026-12-30 before any of the data was seen

The error of a country is half the sum of the absolute differences between its shares and those of section C in 2000,
over the regions of the source.

- D2: at most 1% in every country placed by accounts.
- D3: tested on the countries that have both section C and DOSE. A is taken if its median error is below B's and no
  country with over 1% of world manufacturing gets worse by more than 2 percentage points.
- D4: tested on every country with section C. If the best median is over 20%, the coordinator hears it before the
  rebuild, and the error is written here whatever it is.

### Result on the first data, 2026-12-30

22 countries have section C, DOSE and a row in the small pack. Option A of D3 fails: its median error is 10.2%, that of
B 5.6%. It fails because the pack places power and construction by population, and because good 1 counts refining,
which is section C.

### An option added after that result, and its check, fixed before the data for it was seen

- D3, option C: the region's industry less crude oil and gas extraction alone (ICIO B06 and B09, without refining),
  which the pack places by measured fields. Tested where extraction is over 5% of the industry of the country (its goods
  1 to 8), with Canada in 2000 (Statistics Canada) and Mexico in 2003 (INEGI, DOSE's first year) added, since the 22
  hold almost no oil country. C is taken if its median error over these countries is below B's and no country with over
  1% of world manufacturing gets worse by more than 2 points. With fewer than four such countries B stays.
- D4 is tested as fixed above, now with gridded GDP for every country and not only for those the pack places by it.
  DOSE's total output of the window is a fourth option, added after its error was seen (median 15.2%, population 16.6%).

### Result on the second data, 2026-12-30

Gridded GDP, people and output by good for all 4,594 provinces of the full pack, the ICIO extraction of each country, and
Canada's accounts. The country's error in percent, for D3 where extraction is over 5% of industry:

| Country | Extraction of industry | B, the column as it is | C, less extraction |
|---|---|---|---|
| Canada, 2000 | 14.9 | 17.3 | 8.3 |
| Mexico, 2003 | 15.3 | 23.8 | 15.9 |
| Netherlands, 2000 | 10.4 | 7.0 | 7.5 |
| Denmark, 2000 | 10.2 | 2.4 | 1.6 |
| Median | | 12.1 | 7.9 |

Over the other countries C moves the median from 5.6% to 5.7%; the United States, 3.4% extraction, goes from 6.7% to
5.2%. Statistics Canada leaves extraction blank for New Brunswick, Nunavut and Prince Edward Island, read as none.

For D4, over 26 countries with section C: population 18.0%, gridded GDP 18.9%, their mean 17.6%, all by median, worst
Turkey near 47% for each. Over the 24 of them that have total output by region: total output 15.4%, 15.1% less
extraction, the mean 17.0%, population 16.4%, gridded GDP 17.4%.

What this leaves: the stand-ins misplace a sixth of a country's factories, and the option of total output was chosen
knowing the error of an earlier part of the same data. A look at DOSE's own later industry, which decided nothing, agrees:
in Russia total output of 2000 is 15% away and the mean 27%, in Peru 11% and 40%.

DOSE's regions matched provinces by name alone, so Banten, Telangana, Alborz, Bogota, Lima Province and others that were
split off or are spelt otherwise shared what other regions left. The table of regions now says which provinces a DOSE
region holds, checked against the people DOSE gives it.

### What has no accounts yet

Russia's Goskomstat printed industry by region for 2000, but no licence for it was found. Slovenia, North Macedonia,
Latvia and Serbia are in Eurostat's table for 2000 and not in the table of regions: their provinces are municipalities, and
together they hold under 0.1% of world manufacturing. Åland is no province of the pack. Portugal's districts are not unions
of NUTS 3 regions, so each region goes to the district that holds most of it.

## Spec changes

- 5.2 and 16: the sources that place output in provinces.
- `specs/econ/SPEC.md`: the province proxies.

## Evidence

- Wenz, L. et al. (2023). DOSE, Global data set of reported sub-national economic output. Scientific Data 10, 425,
  doi:10.1038/s41597-023-02323-8, Table 2.
- Tashman, L. J. (2000). Out-of-sample tests of forecasting accuracy: an analysis and review. International Journal of
  Forecasting 16(4), 437-450.
- Eurostat metadata of the regional accounts: Lithuania and Hungary from 2000, Belgium from 2003.
- INEGI (2005). La industria textil y del vestido en México, edición 2005, cuadro 1.3.
- Statistics Canada, table 36-10-0402-01, GDP at basic prices by industry, provinces and territories.
