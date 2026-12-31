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

### Every country of the second check

Error in percent against section C of 2000 (Mexico: section C of 2000 for D4; its D3 pair is of 2003, above). World
manufacturing and extraction's part of industry are in percent. An empty cell has no value in DOSE for the window. Canada
was in the check of D3 alone.

| Country | Share of world manufacturing | Extraction of industry | D3 B | D3 C | Population | Gridded GDP | Their mean | Total output | Total output less extraction |
|---|---|---|---|---|---|---|---|---|---|
| USA | 25.80 | 3.4 | 6.7 | 5.2 | 13.8 | 13.5 | 13.4 | 13.0 | 13.0 |
| DEU | 6.87 | 0.2 | 3.7 | 3.6 | 13.6 | 10.4 | 12.0 | 9.2 | 9.3 |
| GBR | 3.83 | 7.7 |  |  | 24.0 | 30.7 | 26.5 |  |  |
| ITA | 3.54 | 1.6 | 6.6 | 7.0 | 31.9 | 24.8 | 28.1 | 19.3 | 19.5 |
| FRA | 3.48 | 0.0 | 5.2 | 5.2 | 19.4 | 22.3 | 20.5 | 18.4 | 18.4 |
| MEX | 2.62 | 15.3 |  |  | 26.1 | 15.7 | 19.4 | 15.8 | 14.9 |
| ESP | 1.66 | 0.0 | 9.6 | 9.6 | 22.2 | 18.9 | 20.3 | 18.3 | 18.3 |
| NLD | 0.93 | 10.4 | 7.0 | 7.5 | 29.7 | 32.3 | 31.0 | 17.0 | 16.7 |
| SWE | 0.92 | 0.0 | 3.8 | 3.8 | 11.6 | 18.8 | 15.0 | 13.3 | 13.3 |
| TUR | 0.85 | 0.8 | 7.6 | 7.4 | 47.1 | 48.4 | 47.0 | 18.3 | 18.2 |
| BEL | 0.72 | 0.0 |  |  | 24.9 | 23.6 | 24.0 |  |  |
| AUT | 0.62 | 0.3 | 4.3 | 4.4 | 14.0 | 16.0 | 14.3 | 15.6 | 15.6 |
| FIN | 0.53 | 0.0 | 2.6 | 2.6 | 9.6 | 11.7 | 9.7 | 12.2 | 12.2 |
| POL | 0.48 | 0.2 | 4.3 | 4.3 | 9.2 | 8.6 | 7.5 | 6.5 | 6.5 |
| DNK | 0.41 | 10.2 | 2.4 | 1.6 | 11.2 | 25.6 | 17.4 | 13.2 | 13.2 |
| IRL | 0.40 | 0.1 | 3.6 | 3.6 | 16.1 | 19.4 | 16.5 | 16.7 | 16.8 |
| PRT | 0.31 | 0.0 | 7.8 | 7.8 | 24.7 | 26.9 | 25.6 | 24.4 | 24.4 |
| CZE | 0.25 | 0.2 | 5.6 | 5.4 | 13.6 | 15.4 | 14.3 | 14.6 | 14.7 |
| GRC | 0.21 | 0.1 | 9.9 | 9.9 | 16.0 | 13.6 | 14.4 | 19.3 | 19.3 |
| HUN | 0.16 | 0.1 | 5.4 | 5.4 | 20.1 | 22.1 | 20.2 | 17.9 | 17.8 |
| ROU | 0.12 | 4.5 | 5.8 | 7.1 | 20.9 | 15.7 | 17.8 | 10.3 | 11.0 |
| SVK | 0.07 | 0.4 | 7.1 | 7.1 | 16.6 | 7.2 | 9.6 | 6.2 | 6.3 |
| HRV | 0.06 | 2.2 | 6.5 | 6.2 | 32.7 | 24.0 | 28.1 | 15.2 | 15.2 |
| LTU | 0.03 | 1.4 | 5.7 | 5.7 | 15.8 | 11.4 | 12.3 | 10.5 | 10.5 |
| BGR | 0.03 | 0.5 | 16.2 | 16.3 | 25.8 | 25.0 | 23.6 | 20.0 | 20.0 |
| EST | 0.02 | 4.9 | 5.0 | 5.6 | 12.9 | 9.2 | 4.9 | 9.6 | 9.8 |
| Median | | | 5.7 | 5.6 | 18.0 | 18.9 | 17.6 | 15.4 | 15.0 |

What this leaves: the stand-ins misplace a sixth of a country's factories, and the option of total output was chosen
knowing the error of an earlier part of the same data. A look at DOSE's own later industry, which decided nothing, agrees:
in Russia total output of 2000 is 15% away and the mean 27%, in Peru 11% and 40%.

DOSE's regions matched provinces by name alone, so Banten, Telangana, Alborz, Bogota, Lima Province and others that were
split off or are spelt otherwise shared what other regions left. The table of regions now says which provinces a DOSE
region holds, checked against the people DOSE gives it.

### What has no accounts yet

Russia's Goskomstat printed industry by region for 2000, but no licence for it was found. Yugoslavia stays on the stand-in:
Eurostat has Serbia's regions for 2000 but none of Montenegro's or Kosovo's. Åland is no province of the pack. Portugal's
districts are not unions of NUTS 3 regions, so each region goes to the district that holds most of it.

### Countries whose provinces are municipalities, found in the first rebuild, 2026-12-30

Latvia, Slovenia and North Macedonia were left out of the table at first, since their provinces are municipalities. But a
DOSE region that has the name of a town, or an alias of it, then stood on that one town: Cēsis had 9.5% of Latvia's
factories with 0.1% of its people, and Krško 12.9% of Slovenia's with 1.1%. The table now says which of the 25
statistical regions each of their 396 municipalities is in, as the offices of statistics list them (Latvia as of 2024,
as Eurostat's codes LV00A to LV00C are; Slovenia as of 2015; North Macedonia with its towns before 2013). Their people add
up to those of the regions. Section C of 2000 places the factories by region, and gridded GDP inside one.

`check_factories` lists every region of DOSE whose value stands on provinces with less than half or more than twice the
people that DOSE gives it, so that such a match is seen.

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
