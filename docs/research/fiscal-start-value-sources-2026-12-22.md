# Fiscal start values: informality, royalties and per-instrument capacity

Date: 2026-12-22. Issue #1665 items 2, 3 and 4 (follow-ups of RFC 0545). Feeds RFC 0549.

## Question

RFC 0545 left three start values on marked shortcuts until a source under a cleared licence covers
2000:

- item 2: informality of the income, payroll, VAT, corporate and excise bases is the ILO modelled
  share of own-account and contributing family workers in employment (ADR 0885), a proxy; RFC 0545
  D3 says an output measure replaces it when a cleared source has 2000 coverage;
- item 3: royalties (GFSM 1415, rent) come from the regional Revenue Statistics editions' non-tax
  tables, else from the donor's ratio of royalties to section B value added (ADRs 0886, 0892), so
  every OECD member and every country outside the regional editions rests on a donor;
- item 4: one administrative efficiency `kappa_adm` (the country's own VAT kappa, else its own
  corporate kappa, else a donor's) serves every instrument without a published statutory rate
  (ADRs 0884, 0894).

Item 1 (capacity spending per country and the P22 depreciation and build rates) is fitted at P9
(ADR 0890) and is out of scope here; #1665 stays open for it.

## Criterion, fixed before the comparison

A candidate passes an item when all three hold:

1. Coverage. Values for 2000, else for the latest year from 1995 to 1999 (ADRs 0812, 0892), for
   the countries the item needs: item 2, at least 150 economies and all 31 named countries of the
   CI fixture (EU 27, GBR, USA, CHN, JPN); item 3, countries outside the regional Revenue
   Statistics editions, at least the fixture's OECD members (EU 27, GBR, USA, JPN); item 4, the
   instruments without a statutory rate (personal income, payroll, excises) in more than one
   country.
2. Licence. Read on the provider's own page or repository record, and admissible under
   `sources.toml` for a release pack (ADRs 0005, 0050; `pack check-sources --profile release`):
   commercial use allowed, not closed-source-only, a confident reading, no account and no payment.
   A licence type the manifest has not yet accepted for another source, or any term that needs an
   account, payment or permission, is Antonio's question and is not registered.
3. Measure. The quantity the ADR holds: item 2, the share of output outside the tax net (RFC 0545
   D3's "output measure"); item 3, general government revenue from rent on natural resources
   (GFSM 1415, SNA D.45) in 2000; item 4, collection efficiency or a tax gap per instrument.

A source that passes and changes an accepted ADR goes to an RFC; an item with no passing source
is a negative result and its shortcut stays.

## Item 2: an informal output share

### Candidates

| Candidate | Measure | 2000 coverage | Licence, read where | Verdict |
|---|---|---|---|---|
| World Bank Informal Economy Database (Elgin, Kose, Ohnsorge and Yu 2021): DGE and MIMIC series | Informal output, percent of official GDP; DGE for 158 economies over 1990 to 2018, MIMIC for 160 over 1993 to 2018 (CEPR DP 16497, read) | Yes | Brief page: no licence, a citation request only (read 2026-12-22, fetch tool's copy of 2026-12-05). The World Bank Group Terms and Conditions (the "terms of use for datasets" address, amended 25 July 2025, read 2026-12-22) license only Data Catalog datasets and Open Knowledge Repository items on their own terms; for other material "you may make non-commercial uses thereof, but you may not make any derivative work or commercial use". The Bank's Reproducible Research Repository record of a 2025 package (FR_LAC_2025_380) lists the database as "Creative Commons Attribution 4.0 International License (CC BY 4.0)" but gives as its licence URI that same Terms page. The database is not found in the Data Catalog. | Fails licence: two World Bank readings conflict, and the provider's own page states none. Stays `closed_source_only`. Clearing it needs written confirmation from the Bank, a request in Antonio's name (his question, below). |
| Schneider, Buehn and Montenegro (2010), "Shadow Economies All over the World: New Estimates for 162 Countries from 1999 to 2007", World Bank Policy Research Working Paper 5356 | Shadow economy, percent of official GDP, MIMIC index calibrated to 2000 base values from Schneider (2007); "the shadow economy includes all market-based legal production of goods and services that are deliberately concealed" from public authorities | 162 countries, yearly from 1999 to 2006 (developing countries) or 2007 (Eastern Europe and Central Asia, high-income OECD), "depending on data availability"; Tables 3.3.1 to 3.3.4; every EU member, GBR, USA, CHN and JPN has a 2000 value (fetch-tool reading of the paper's text, 2026-12-22) | Open Knowledge Repository record (handle 10986/3928, read 2026-12-22): dc.rights "CC BY 3.0 IGO", dc.rights.uri http://creativecommons.org/licenses/by/3.0/igo/, rights holder World Bank. The Terms page names OKR items as licensed on their own terms. The manifest already admits CC BY 3.0 IGO for release (`ocha-cod-ab`: commercial use, no share-alike). | Passes. |
| IMF: Medina and Schneider (2018), IMF WP/18/17, MIMIC for 158 countries, 1991 to 2015; Kelmanson et al. and other IMF series | Shadow economy, percent of GDP | Yes | IMF Copyright and Usage (read 2026-12-22, copy of 2026-12-21): "For any potential commercial reuse of IMF Data, email copyright@imf.org to request permission"; "Copying or downloading IMF Content in any systematic way" needs written permission; no Creative Commons licence. Manifest: `imf-data` closed-source-only. | Fails licence (permission needed). |
| Elgin and Oztunali (2012), Bogazici WP 2012/05, DGE estimates | Informal output, percent of GDP | 161 countries to 2009 (from knowledge); superseded by the database above | No licence on the paper or on the QoG DataFinder record (read 2026-12-22, copy of 2026-11-25). | Fails licence (none stated). |
| ILOSTAT: informal employment rate (SDG 8.3.1), employment outside the formal sector | Employment, not output | Survey-based; 72 emerging and developing economies over various years from 2000 to 2018 (CEPR DP 16497, Table 1a); no advanced economies. ILO modelled estimates of informality exist "only" as "regional and global aggregate estimates" (ILOSTAT modelled-estimates page, read 2026-12-22) | CC BY 4.0 (`ilostat`, ILO rights page read 2026-10-25 by the manifest) | Fails coverage and measure. |
| ILO modelled self-employment share (the incumbent, ADR 0885) | Employment | Nearly every country, 2000 | CC BY 4.0 | Fails measure (an employment proxy); kept only as the incumbent. |
| Penn World Table 11 | No informality variable (from knowledge; the manifest's role is capital, productivity and prices) | n/a | CC BY 4.0 | Fails measure. |

### Findings

1. Every cross-country output series of informality descends from one of two families: MIMIC
   estimates calibrated to Schneider's base values, and DGE estimates. The database's DGE series is
   "benchmarked to Schneider et al. (2010)" and its MIMIC series replicates Schneider, Buehn and
   Montenegro (2010) (CEPR DP 16497, read). So the 2010 paper is the root of the output levels in
   the database too, and it is the one under a stated open licence.
2. The 2010 paper reports country-year values in printed tables, not a data file: a builder parses
   the pinned PDF or text and checks the parse against row counts and averages printed beside each
   row. The revised version on the OKR carries a footnote that the first estimates "needed to be
   revised due to a serious calibration error (sign switch)"; the builder pins that revised file.
3. Level. MIMIC identifies an index only; levels come from the calibration values (footnote 23:
   base values "from the year 2000 and taken from Schneider (2007)"; footnote 24: for some
   developing countries "base values originating from the year 2005 because of data
   availability"). The level for those countries therefore rests on a 2005 estimate projected back
   by the index. Breusch (2005) criticises MIMIC levels as set by the calibration (from knowledge,
   not re-read). These are the measure's known limits; the ILO modelled estimates are likewise
   model values revised with later information, and ADR 0812 governs the year of the value read.
4. Measure against the incumbent. The share of the run's bases outside the tax net is a value
   share. An employment share overstates it where informal work is less productive than formal
   work, which La Porta and Shleifer (2014, JEP 28(3)) document across countries (from knowledge,
   not re-read), and in high-income economies counts self-employment that is mostly taxed. The
   2010 paper's definition (concealed market production, to avoid taxes, contributions and
   regulation) is the untaxed share itself.
5. How the share enters the base. The estimates are percent of official GDP. The run's bases are
   official national-accounts aggregates, which the SNA requires to be exhaustive, including
   concealed production (the OECD's 2002 handbook on the non-observed economy; from knowledge).
   Taken as within the base, the share `s` applies to the base as it stands. Taken as outside
   official GDP, `s / (1 + s)` would describe output the run's base does not contain, which should
   not shrink that base at all. So the coherent use is `informality = s` (percent over 100).

### Recommendation

The 2010 paper passes all three tests. Replace ADR 0885's self-employment share with its 2000
shadow-economy share of official GDP (1999 where 2000 is missing, the only earlier year in it),
for instruments 0, 1, 2, 3 and 5 as now; a country it misses takes its donor's share among
countries with one (P2's rule), `informality_imputed`, so the column holds one measure (RFC 0549
D1). The Informal Economy Database's DGE series stays out until its licence is cleared, which is
Antonio's question.

## Item 3: royalties outside the regional editions

### Candidates

| Candidate | Measure | 2000 coverage | Licence, read where | Verdict |
|---|---|---|---|---|
| Eurostat `gov_10a_main`, item D.45r "Rent, revenue" (D45REC) of general government (S13) | SNA/ESA D.45 rent receivable: rent on land and subsoil assets, GFSM 1415's counterpart | EU members, Iceland, Norway, Switzerland; "most series should start in 1995, subject to country derogations" (metadata page, read 2026-12-22, copy of 2026-10-14); D45REC listed among the items (DBnomics mirror, read 2026-12-22) | Eurostat reuse with attribution for EU, EFTA and candidate countries; the manifest's reading (`eurostat-sbs-regional`, checked 2026-10-31, high) and ADR 0891's role for `gov_10a_exp` | Passes for EU and EFTA rows; per-country 2000 coverage counted by the builder. |
| OECD National Accounts Table 12, "Annual government non-financial accounts and key indicators" (DSD_NASEC10@DF_TABLE12), transaction D45 | Same SNA D.45 | 46 reference areas in the dataset structure, including every OECD member and BRA, BGR, CHN, HRV, IDN, ROU, RUS, ZAF (DBnomics mirror of the structure, read 2026-12-22); D45 among the transactions; years from 1959 for most series; which areas report D45 for S13 in 2000 is not verified (the OECD and DBnomics data hosts were not reachable from this session) | OECD default CC BY 4.0 (`oecd-stats`, manifest reading of 2026-10-23, medium) | Passes for the areas that report it; per-country 2000 coverage counted by the builder. |
| WDI natural resource rents (NY.GDP.TOTL.RT.ZS and the oil, gas, coal, mineral and forest series) | Economic rent: "the difference between the price of a commodity and the average cost of producing it", over GDP (metadata glossary, read 2026-12-22, copy of 2026-10-25) | Nearly every country, 2000 | License type "CC BY-4.0" | Fails measure: rent accruing to producers, not government revenue; the government's share of rent is the unknown. |
| ICTD/UNU-WIDER Government Revenue Dataset (resource revenue columns, from knowledge) | Resource tax and non-tax revenue | Wide | UNU-WIDER copyright page (read 2026-12-22): material "licensed under a Creative Commons Attribution-NonCommercial-ShareAlike 3.0 IGO"; manifest `unu-wider-grd` rejected | Fails licence. |
| IMF GFS, World Revenue Longitudinal Data | Rent (1415) | Wide | IMF terms, as in item 2 | Fails licence. |
| EITI summary data | Payments by extractive companies to governments | 55 implementing countries; reporting begins with the Initiative (2003) and mostly covers years from the mid-2000s (from knowledge; the pages read give no earliest year) | "Unless otherwise noted, you may republish our content for free" with credit (eiti.org Content Use Policy, read 2026-12-22, copy of 2026-12-21); not a standard licence and the summary data restate national reports | Fails coverage (2000); licence unclear. |
| Haber and Menaldo (2011) fiscal reliance | Fuel and mineral revenues over total revenue, which "includes taxes and royalties" and state-firm transfers (APSR supplement, read 2026-12-22, copy of 2026-10-21) | 18 producers, to 2006 | No licence or release terms stated | Fails measure (includes taxes the corporate instrument holds), coverage and licence. |
| National sources (statistical offices, revenue agencies) | Varies | Country by country | Varies | Not assessed one by one: the OECD members among them are covered by Table 12; for the largest producers outside both the regional editions and Table 12 (the Gulf states, Iran, Iraq, Libya, Algeria, Azerbaijan, Turkmenistan) no open 2000 source was found in this search. |

### Findings

1. D.45 rent receivable of general government is the national-accounts counterpart of GFSM 1415,
   the concept RFC 0545 named for royalties: royalties on subsoil assets are rent in the SNA, and
   land rent is in both (classification from knowledge; the Eurostat item list read names
   D.45r). Taxes on mining profits stay in corporate tax, as in the regional editions.
2. Eurostat's and the OECD's general government accounts cover the OECD members and the EU, which
   today all take the donor's ratio, plus several large producers (RUS, BRA, IDN, ZAF, CHN) where
   Table 12 reports them. Among the members outside the regional editions are the producers with
   the largest royalty receipts (NOR, CAN, AUS, GBR, USA, NLD, DNK; from knowledge).
3. The gap that stays on the donor is the Gulf, North African and Caspian producers. No open 2000
   series of their royalty receipts was found; their state oil companies' profits arrive as
   state-cell dividends (ADR 0870), so only royalties proper rest on a donor there.

### Recommendation

Add one step before the donor in ADR 0886's royalty chain: after the regional editions' non-tax
tables, general government D.45 rent revenue over GDP from Eurostat `gov_10a_main` (EU and EFTA)
and OECD National Accounts Table 12 (other areas), read under ADR 0892's window; then the donor
(RFC 0549 D2). The builder counts and logs the countries on each path (ADR 0862).

## Item 4: per-instrument administrative capacity

### Candidates

| Candidate | Instruments | 2000 coverage | Licence | Verdict |
|---|---|---|---|---|
| EU VAT gap studies: Reckon (2009) for EU-25 over 2000 to 2006 (abstract read 2026-12-22); the later CASE series (from knowledge) | VAT only | EU members | Commission content is CC BY 4.0 "unless otherwise indicated" (Commission legal notice, read 2026-12-22, copy of 2026-12-20); a contractor's study may carry its own notice | Fails measure: VAT's kappa is already inverted from data; the gap does not reach the instruments without a rate. |
| IMF/OECD/CIAT/IOTA ISORA; its precursor RA-FIT | Tax administration operations, collections by tax type | ISORA's first round covered fiscal years 2014 and 2015 (IMF data portal and ISORA 2016 paper, read 2026-12-22); RA-FIT about 2011 to 2013 (from knowledge) | IMF data portal; participants from ISORA 2020 agree to public-domain release, earlier rounds under IMF terms | Fails coverage (no 2000) and measure (no efficiency per instrument). |
| OECD Tax Administration comparative series | Administrative cost ratios, aggregate | From the 2004 edition (from knowledge, not re-read) | `oecd-stats` | Fails coverage and measure. |
| IRS tax gap, tax year 2001 | Individual income, corporate, employment taxes; estate and excise only combined | United States only (IRS, February 2006, read 2026-12-22, copy of 2026-10-14) | US government work | Fails coverage (one country). |
| HMRC tax gap; EU Fiscalis tax gap project group reports | PIT, CIT, excises by country | From 2005-06 (HMRC) and the 2010s (from knowledge) | Varies | Fails coverage. |
| IMF RA-GAP | VAT, CIT and others by country | Country studies from the 2010s, mostly unpublished (from knowledge) | IMF terms | Fails coverage and licence. |

### Findings and recommendation

No source gives collection efficiency for personal income tax, payroll contributions or excises
for 2000 in more than one country. The shortcut of ADR 0884 (with ADR 0894's donor pool) stays:
it is the only scalar the 2000 data identify for those instruments. Negative result; no RFC item.
A per-instrument start value becomes possible only with tax-gap series by instrument, which start
after 2005; that is P9 work alongside item 1.

## Question reserved to Antonio

The Informal Economy Database could replace or check the 2010 paper's levels (it adds DGE
estimates for 158 economies to 2018) only once its licence is clear, and clearing it means writing
to the World Bank in his name. Reserved, not registered:

> The World Bank's Informal Economy Database states no licence on its own page; the Bank's
> Reproducible Research Repository records it as CC BY 4.0, but cites the Bank's general terms,
> which allow only non-commercial use without derivatives for material outside the Data Catalog.
> Should a request for written confirmation of the licence be sent to the World Bank Prospects
> Group in your name?
> (a) Yes, ask for CC BY 4.0 confirmation; the DGE series becomes a cross-check of the informality
> column if granted.
> (b) No; Schneider, Buehn and Montenegro (2010) under CC BY 3.0 IGO is enough.

## What the evidence settles

- Informality: Schneider, Buehn and Montenegro (2010), shadow economy over official GDP, 2000 (1999
  where missing), donor otherwise; CC BY 3.0 IGO on the Open Knowledge Repository record.
- Royalties: general government D.45 rent revenue from Eurostat and OECD Table 12 before the donor.
- Per-instrument capacity: no 2000 evidence; ADR 0884's `kappa_adm` stays.
- Capacity spending and P22: P9 (item 1), not studied here.

## Not verified

- Country-year values of the 2010 paper were read only through the fetch tool's reading of its
  text; which countries use 2005 base values is not listed in the part read; the builder parses
  the pinned file and counts.
- Which areas report D.45 for general government in 2000 in Table 12 and `gov_10a_main`: the OECD
  SDMX and World Bank API hosts refused this session, so no file was downloaded; the dataset
  structures were read on the DBnomics mirror and Eurostat's metadata page.
- The OECD licence reading (CC BY 4.0) is the manifest's of 2026-10-23.
- The SNA and GFSM classification of royalties as D.45 and 1415, EITI's start, the OECD Tax
  Administration series' start, RA-FIT's years, La Porta and Shleifer (2014), Breusch (2005) and
  the OECD's 2002 non-observed economy handbook are from knowledge.

## Sources read

- World Bank, Informal Economy Database brief: https://www.worldbank.org/en/research/brief/informal-economy-database
- World Bank Group, Terms and Conditions: https://www.worldbank.org/en/about/legal/terms-of-use-for-datasets
- World Bank Reproducible Research Repository, package 330 metadata: https://reproducibility.worldbank.org/metadata/export/330/json
- Elgin, Kose, Ohnsorge and Yu (2021), CEPR DP 16497: https://repec.cepr.org/repec/cpr/ceprdp/DP16497.pdf
- QoG DataFinder, IED and SHEC records: https://datafinder.qog.gu.se/dataset/ied, https://datafinder.qog.gu.se/dataset/shec
- Schneider, Buehn and Montenegro (2010), OKR record: https://openknowledge.worldbank.org/entities/publication/256e1cbc-c288-591f-a6ac-91d8338196b3/full; text: https://documents1.worldbank.org/curated/en/311991468037132740/text/WPS5356.txt
- Medina and Schneider (2018): https://www.imf.org/en/Publications/WP/Issues/2018/01/25/Shadow-Economies-Around-the-World-What-Did-We-Learn-Over-the-Last-20-Years-45583
- IMF Copyright and Usage: https://www.imf.org/en/About/copyright-and-terms
- ILOSTAT, ILO modelled estimates and informality topic: https://ilostat.ilo.org/methods/concepts-and-definitions/ilo-modelled-estimates/, https://ilostat.ilo.org/topics/informality/
- WDI metadata, NY.GDP.TOTL.RT.ZS: https://databank.worldbank.org/metadataglossary/adjusted-net-savings/series/NY.GDP.TOTL.RT.ZS
- Eurostat `gov_10a_main` metadata: https://ec.europa.eu/eurostat/cache/metadata/EN/gov_10a_main_esms.htm; DBnomics mirrors: https://db.nomics.world/Eurostat/gov_10a_main, https://db.nomics.world/OECD/DSD_NASEC10@DF_TABLE12
- UNU-WIDER copyright and GRD pages: https://www.wider.unu.edu/about/copyright, https://wider.unu.edu/about-grd
- EITI: https://eiti.org/open-data, https://eiti.org/how-we-collect-and-publish-eiti-summary-data
- Haber and Menaldo (2011), APSR online appendix: https://static.cambridge.org/content/id/urn:cambridge.org:id:article:S0003055410000584/resource/name/S0003055410000584sup001.pdf
- Reckon (2009): https://ideas.repec.org/p/tax/taxstu/0029.html; European Commission legal notice: https://commission.europa.eu/legal-notice_en
- ISORA: https://data.imf.org/en/Datasets/RAFIT-Consolidated/About-RA-FIT, https://www.imf.org/en/publications/departmental-papers-policy-papers/issues/2019/03/07/isora-2016-understanding-revenue-administration-46337
- IRS, tax year 2001 tax gap: https://www.irs.gov/pub/newsroom/taxgap021406.pdf
