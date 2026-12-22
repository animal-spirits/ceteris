# Real-time input vintages for HLW's per-origin runs

Date: 2026-12-22. Issue #1678 (option D of RFC 0548). Feeds RFC 0551.

## Question

ADR 0899 has each origin Y re-run HLW's 2023 programs on the pinned workbook's input series cut at
Y-1 Q3. The values of the quarters before the cut are the latest vintage, which ADR 0461 allows: an
origin pack takes a real-time vintage only "where an open source holds it", and keeps the rest
latest-vintage, flagged. RFC 0548 left option D, the same runs on real-time vintages of every input
series, to this study: is there a source, how much would r*0 move, and should the runs switch?

HLW's inputs per economy (NY Fed, HLW 2023 data notes): real GDP, core inflation (US core PCE,
Canada core CPI, euro area HICP excluding energy) and the policy rate; inflation expectations are
a four-quarter average of past inflation, so they inherit the inflation vintage. Policy rates are
not revised.

## Criterion, fixed before the comparison

The runs switch to real-time inputs only if all three hold:

1. Coverage. A vintage as published by 1 January of each scored origin (2000, 2019, 2022 at least)
   of real GDP and HLW's own inflation measure, for the US, Canada and the euro area, so every
   origin and every economy is treated alike (RFC 0548's one-method rule).
2. Licence. ADR 0461's test: an open source, admitted by `sources.toml` for a release pack.
3. Materiality. Published evidence that data revisions alone move an HLW or Laubach-Williams r*
   by an amount comparable with RFC 0548's look-ahead (0.1 to 0.4 pp).

## Evidence

**Sources.**

| Source | Covers | First vintage | Terms | Passes 1 and 2 |
| --- | --- | --- | --- | --- |
| ALFRED (St. Louis Fed) | US GDPC1; core PCE (PCEPILFE) | GDPC1 1991; PCEPILFE August 2000 | FRED terms bar commercial use without the Bank's consent and redistribution; manifest entry `alfred` is `commercial_use = false`, out of every pack | no: core PCE misses 2000, terms |
| Philadelphia Fed RTDSM | US output; core PCE (PCONX) | PCONX 1996Q1 | "informational, educational, and research purposes only"; the Bank's SPF is admitted only as `closed_source_only` estimation input | no: not open |
| ECB Real-Time Database | euro area real GDP, HICP excluding energy and unprocessed food | January 2001 (38 series reconstructed to 1999) | "should be used for research purposes only"; HLW's HICP excluding energy not confirmed in it | no: not open, 2000 only reconstructed, not HLW's series |
| Statistics Canada real-time tables | Canada GDP, CPI | reference period January 2015 | open licence | no: starts 2015 |
| Bank of Canada staff database (SWP 2018-52) | Canada | n/a | "will be made available publicly"; no download found | no |
| OECD STES revisions (`oecd-stes-revisions`, in the manifest) | GDP, headline consumer prices, 60 areas | edition 2000-02 | OECD terms, commercial use (manifest) | no: headline prices only, first edition after 1 January 2000 |

Sources: alfred.stlouisfed.org series pages and fred.stlouisfed.org/legal/terms;
philadelphiafed.org PCONX page and privacy notice; data.ecb.europa.eu RTD data information and
Giannone, Henry, Lalik and Modugno (2012, CEPR DP 7673); statcan.gc.ca real-time tables and
Open Licence; bankofcanada.ca SWP 2018-52; `crates/ceteris-pack/config/sources.toml`.

No source passes criterion 1 for Canada at any origin, or for the euro area at 2000 except by
reconstruction, and none passes criterion 2 for core inflation in any of the three economies.

**Materiality.** Clark and Kozicki (KC Fed RWP 04-08), a Laubach-Williams model on 22
vintages from 1982 to 2003: the real-time estimate differs from the final smoothed one by -0.49 pp
on average (s.d. 0.57); the data-revision part alone has a standard deviation of 0.45 pp, larger
for older points, while one-sided filtering dominates recent estimates. The ECB puts HLW's own
revisions at up to 1 pp (Economic Bulletin 1/2025, box 8). Cho and Williams (2025, NY Fed, on
fedinprint.org; Liberty Street Economics, March 2025) publish "synthetic real-time" HLW estimates for the
US from 1995Q4, today's programs on second-release NIPA data, with the data in a spreadsheet linked
from fedinprint.org. US GDP growth revisions average 1.21 pp absolute from advance to latest
(1999 to 2022, BEA Survey of Current Business, August 2024); Canada's quarterly growth revisions
0.32 pp (1981 to 2007, Statistics Canada); the euro area's annual growth s.d. 0.19 pp (DP 7673).
Criterion 3 holds: revisions are material, the same order as RFC 0548's look-ahead.

**The programs.** HLW's code reads the series held in the current-estimates workbook (US from
FRED, Canada from IMF IFS and Statistics Canada, euro area from the Area-Wide Model extended with
ECB data), so a vintage run replaces the data-preparation step.

## Options

- A. Keep ADR 0899's latest-vintage pre-origin values (ADR 0461), and make the data part of the
  error visible: each origin's report puts Cho and Williams' synthetic real-time US r* for Y-1 Q3
  beside the origin's US r*0, report-only, as ADR 0901 already does with the real-time workbook
  from 2015Q4. Passes 2 and treats every economy alike; the material error stays, measured for the
  US.
- B. Real-time where any vintage exists (US from RTDSM, euro area from the RTD after 2001), latest
  elsewhere, flagged. Fails 1 (economies and origins treated differently) and 2 (no open core
  inflation vintages).
- C. Real-time everywhere with substitutes (headline CPI from the OECD database for Canada and the
  euro area). Changes HLW's inflation measure, so ADR 0901's exact replication of HLW's own run has
  nothing to replicate against, and still misses 1 January 2000.

Option A is the only one that passes 1 and 2; it fails none, and it reports the size of what it
leaves, so criterion 3's error is measured rather than hidden. It is reopened when an open source
holds HLW's GDP and core inflation vintages for all three economies from 1999.

## Limits

- Licences were read from the providers' pages through this session's fetch tool; RTDSM's
  research-only clause is the privacy-notice wording, the only terms page found.
- The euro area HICP measure in HLW's data notes (HICP excluding energy) was not matched against
  the RTD's series list.
- Cho and Williams' synthetic series uses second-release data, not the vintage of 1 January; for
  Y-1 Q3 the second release is out by late November, before 1 January, so it is the right vintage
  for the cut quarter but later releases of earlier quarters may differ.
- The NY Fed code archive could not be downloaded here.

## Sources

- Holston, Laubach and Williams (2023), "Measuring the natural rate of interest after COVID-19", NY Fed Staff Report 1063, data notes.
- Clark, T. and S. Kozicki (2004), "Estimating equilibrium real interest rates in real time", Federal Reserve Bank of Kansas City RWP 04-08.
- Cho, J. and J. C. Williams (2025), "Comparing apples to apples: 'synthetic real-time' estimates of the natural rate", Federal Reserve Bank of New York (fedinprint.org); Liberty Street Economics, March 2025.
- Laubach, T. and J. C. Williams (2016), FEDS 2016-011.
- ECB Economic Bulletin 1/2025, focus box on natural rate estimates.
- Giannone, D., J. Henry, M. Lalik and M. Modugno (2012), "An area-wide real-time database for the euro area", Review of Economics and Statistics 94(4); CEPR DP 7673.
- BEA (2024), revisions to GDP and GDI, Survey of Current Business, August 2024.
- Statistics Canada, 13-604-M 2011068, Table 5; Real-time tables; Open Licence.
- Federal Reserve Bank of St. Louis, ALFRED; FRED terms of use. Federal Reserve Bank of Philadelphia, Real-Time Data Set for Macroeconomists.
