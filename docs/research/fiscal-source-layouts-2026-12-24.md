# The fiscal tables' files: dataflows, codes, fiscal years, VAT rates and licences

Date: 2026-12-24. For #1776 (RFC 0578). Read through a web fetch tool from structure pages,
publications and series metadata. No data file was downloaded: `sdmx.oecd.org` and `ec.europa.eu`
refused this session. Everything marked inferred is checked by the builder's first real run.

## Files

`scripts/fetch_table_sources.py` holds the addresses. `econ::fiscal::load` holds the filters.

| File | Dataflow or address | Rows read |
|---|---|---|
| `oecd_rsglobal.csv` | OECD.CTP.TPS, `DSD_REV_COMP_GLOBAL@DF_RSGLOBAL` | MEASURE TAX_REV, SECTOR S13, UNIT_MEASURE PT_B1GQ, CTRY_SPECIFIC_REVENUE _T, STANDARD_REVENUE _T, T_1100 to T_5124 |
| `oecd_rsafrica.csv`, `oecd_rsasap.csv` | `DSD_REV_COMP_AFRICA@DF_RSAFRICA`, `DSD_REV_COMP_ASAP@DF_RSASAP` | MEASURE NONTAX_REV; T_NTR_BA rents and royalties, T_NONTAX |
| `oecd_cit.csv` | `DSD_TAX_CIT@DF_CIT` | MEASURE CIT_C, TARGETING ST |
| `oecd_table11.csv` | OECD.SDD.NAD, `DSD_NASEC10@DF_TABLE11` | TRANSACTION OTE, ACCOUNTING_ENTRY D, UNIT_MEASURE XDC, EXPENDITURE GF01 to GF10 and GF0107, GF0403, GF1002, GF1003 |
| `oecd_table12_rev.csv` | `DSD_NASEC10@DF_TABLE12_REV` | ACCOUNTING_ENTRY C; OTR, D2, D45, D5, D61, D91 |
| `eurostat_gov_10a_exp.csv` | gov_10a_exp | MIO_NAC, S13, na_item TE; Greece is EL and the United Kingdom UK |
| `eurostat_gov_10a_main.csv` | gov_10a_main | TR and D45REC in MIO_NAC, TR in PC_GDP |
| `Fiscal-space-data.xlsx` | World Bank Prospects Group, 2026 file | Sheets ggdy, pby, fby; a Country Code column and year headers (inferred from the documentation) |
| `WPS5356.txt` | World Bank Documents and Reports | Tables 3.3.1 to 3.3.4; an economy in two tables takes the first. The text is not UTF-8 (found on the real file, 2026-12-30): it is read as Windows-1252 |
| `gmsd_military_burden.csv` | Our World in Data, from the authors' `estimates_milburden` file | Entity, Code, Year and one value column, percent of GDP |
| `wdi_*.zip` | World Bank API | ten indicators |

- The Latin American edition of Revenue Statistics has no non-tax tables.
- A zero in CIT_C may mean a missing rate; the builder treats zero as unpublished.
- Revenue Statistics' ratios for fiscal-year countries divide by the same fiscal year's GDP, so
  levels over calendar GDP repair nothing (RFC 0578 D1).

## Fiscal years

`fiscal_years.toml` holds one table per kind of source, since they label the same year differently.

- Revenue Statistics and its editions: country tables of the Asia and Pacific 2025 and 2026, Africa
  2025, Latin America and the Caribbean 2026 editions, Revenue Statistics 2022 (Canada, fiscal
  years until 2000) and 2024 (Box 1.2).
- OECD accounts: Government at a Glance 2015, for Australia, New Zealand and Japan.
- WDI from IMF Government Finance Statistics: a year ending on or after 30 June is named by the
  year it ends (help desk article 201203); the ends are those of WDI 1998, Primary data
  documentation.
- Fiscal space database: IMF World Economic Outlook, April 2019, Statistical Appendix, Table F.
- Health: WHO Global Health Expenditure Database, methodology and country notes, 2020.

## VAT rates

`vat_rates_2000.toml` holds 28 rates from the OECD's corrigendum to Consumption Tax Trends 2008,
Table 3.8, and 8 from the European Commission's VAT Rates Applied in the Member States. The two
agree on every member both list. Australia's tax began on 1 July 2000, after the origin, so it has
no row. No other economy has a rate, which leaves its VAT on the effective path of ADR 0884.

## Licences

The metadata pages of the ten WDI series read by the builder give CC BY 4.0. MS.MIL.XPND.GD.ZS,
which ADR 0888 reads for defence, gives "Use and distribution of these data are subject to
Stockholm International Peace Research Institute (SIPRI) terms and conditions". Those terms ask
for a licence for commercial use and limit reproduction to less than a tenth of a data set. The
manifest already rejects SIPRI and names the Global Military Spending Dataset (CC0) in its place.

That dataset is a latent-variable model over many sources (Barnum, Fariss, Markowitz and Morales
2025), SIPRI's among them, from 1816 to 2019, divided by GDP estimates of the same authors' model.
Its values are means of an estimate and will differ from any one source's. Our World in Data
publishes the burden as a CSV; the authors' own file is in R's format.

## Sources read

- OECD: https://search.oecd.org/about/publishing/42342144.pdf (corrigendum)
- European Commission list: https://ft.dk/samling/20111/almdel/sau/spm/101/svar/835571/1044631.pdf
- World Bank metadata: https://databank.worldbank.org/metadataglossary/world-development-indicators/series/MS.MIL.XPND.GD.ZS and the pages of the ten series
- SIPRI terms: https://www.sipri.org/about/terms-and-conditions
- Our World in Data: https://ourworldindata.org/grapher/military-spending-as-a-share-of-gdp-gmsd and https://api.ourworldindata.org/v1/indicators/1293113.metadata.json
- Shadow economy text: https://documents1.worldbank.org/curated/en/311991468037132740/text/WPS5356.txt
