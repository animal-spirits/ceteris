# Fiscal pack tables: columns, sources and the values no table holds

Date: 2026-12-22. Issue #1663 (#949 tables 11 and 12; #1651 item 1). Feeds RFC 0545.

## Question

`section.fiscal` must be built from pack tables and Section 17 defaults only (ADR 0418, RFC 0373
D2; spec 14). No fiscal table, builder, reader or `EconInputs` field exists. #949 proposes two
tables, `econ_fiscal` ((country, instrument) to effective rate, base share, informality,
capacity; country to debt) and `econ_spending` ((country, function) to share), leaves the column
names to the builder PR, and names two sources the manifest does not admit: `unu-wider-grd`
(`use = "rejected"`, CC BY-NC-SA 3.0 IGO) and `imf-data` (`closed_source_only`, user fetch only).
RFC 0542 (ADRs 0868 to 0874) fixed who pays each instrument and how the 2000 debt opens, and needs
from the pack: each country's general government gross debt at the end of 1999, the revenue of
each instrument, and the spending shares.

What the engine holds (`crates/ceteris-econ/src/fiscal.rs`):

- per country, per instrument (eight: personal income, payroll and social contributions, VAT
  and sales, corporate, tariffs, excises, resource royalties and state-enterprise profits,
  seigniorage): `rate` tau, `base`, `informality`, `capacity` kappa, all but the base in [0, 1]
  (`EconWorld::with_fiscal` asserts it);
- per country: `compliance`, `depreciation` and `build_rate` (P22, Free, Calibrated, no start
  value);
- for every country at once: `spending_share` over seven categories (pensions, health,
  education, social transfers, defence, infrastructure, energy subsidies) as a share of the
  tick's revenue, `capacity_spend` per instrument as a share of GDP, and one `interest_rate` per
  tick (#546).

Revenue is `tau Base (1 - informality) kappa compliance` (9.6). Capacity moves by
`k' = k (1 - d) + g s (1 - k)`.

## Findings

### 1. Only the product of tau, kappa, compliance and the formal share is observed in 2000

A cross-section of 2000 revenue by instrument, divided by the run's base, gives the effective
rate `tau (1 - informality) kappa compliance` and nothing finer. The split matters for what comes
after 2000:

- a counterfactual on a statutory rate (a VAT rise of two points) moves revenue by the change
  times the collection efficiency, which is how revenue offices cost rate changes; this needs tau
  to be the statutory rate and kappa the efficiency of collection;
- capacity building (P22) moves kappa toward 1, so kappa must start below 1 for capacity to mean
  anything, and the term `(1 - k)` makes kappa = 1 a ceiling;
- formalization (ADR 0031, P163, not built) moves the informal share, which must be its own
  number for that channel to work.

Keen (2013, IMF WP/13/111, abstract read) defines VAT C-efficiency, revenue over the standard
rate times consumption, as "an indicator of the departure of the VAT from a perfectly enforced
tax levied at a uniform rate on all consumption", split into a policy gap (rate differentiation,
exemptions) and a compliance gap; for EU members the policy gap is "in almost all cases far
larger than" the compliance gap. A kappa inverted against the standard rate is therefore a
collection efficiency that holds both gaps, not pure enforcement capacity. That is the measured
quantity; no cross-country source separates the two for 2000.

Statutory rates exist as single numbers only for VAT (the standard rate) and corporate tax (the
statutory rate). Personal income tax is progressive, payroll contributions have ceilings and
several rates, excises are specific per product, and royalty regimes differ by deposit, so for
those an effective rate on the base is the only scalar a table can hold.

### 2. Revenue by instrument: OECD Global Revenue Statistics replaces UNU-WIDER GRD

- **OECD Global Revenue Statistics Database** (read: the OECD brochure): "135 economies across
  the world", built from the OECD Revenue Statistics (data from 1965) and the regional editions
  for Africa (36 countries), Asia-Pacific (36 economies) and Latin America and the Caribbean,
  each with data from 1990; the Africa edition also "compiles comparable tax revenue and
  non-tax revenue statistics". Categories: personal income tax, corporate income tax, social
  security contributions, VAT, other taxes on goods and services, other taxes. The OECD
  classification codes used below (1100 personal, 1200 corporate, 2000 social security, 3000
  payroll, 4000 property, 5111 VAT, 5121 excises, 5123 customs, 6000 other) are from knowledge of
  the OECD Interpretative Guide, not re-read. The manifest's `oecd-stats` entry already covers
  Global Revenue Statistics under the OECD's CC BY 4.0 default (licence read in October; the OECD
  terms and open-by-default pages did not render to the fetch tool today) and notes that
  Revenue Statistics may carry ATAF and CIAT partner data, so the notices are checked at fetch.
- **UNU-WIDER GRD** stays rejected (non-commercial, share-alike; `sources.toml`).
- **IMF GFS, WEO, HPDD** stay out: the IMF terms (read 2026-12-22) say "For any potential
  commercial reuse of IMF Data, email copyright@imf.org to request permission" and bar "bulk
  download of information by automated technology without explicit permission"; no Creative
  Commons licence.
- **WDI fiscal series from GFS** carry `License_Type` "CC BY-4.0" in the World Bank API metadata
  (read 2026-12-22 for GC.TAX.INTT.RV.ZS, GC.TAX.YPKG.RV.ZS and GC.XPN.INTP.RV.ZS; source line
  "Government Finance Statistics Yearbook and data files, International Monetary Fund (IMF)"),
  which is the condition the `wdi` entry sets for bundling a series. They are central government
  and coarser (income taxes not split into personal and corporate; goods and services not split
  into VAT and excises), so they serve as a fallback for group totals, not as the primary.

Royalties (GFSM 1415, rent) are non-tax revenue; the global database's categories are taxes. The
regional editions that publish non-tax revenue give them where they exist; for other countries
no open 2000 source was found in this study, so a donor's ratio of royalties to section B value
added is the remaining evidence. State-enterprise profits arrive only as state-cell dividends
(ADR 0870), so no dividend column is needed.

### 3. Statutory rates

- **Corporate income tax.** OECD Corporate Tax Statistics, statutory CIT rates: the second
  edition "covers 109 jurisdictions from 2000-2020" (Box 1, read); later editions add
  jurisdictions. OECD data, so the same licence reading as `oecd-stats`; it needs its own
  manifest entry or a role line on `oecd-stats`.
- **VAT standard rate.** OECD Consumption Tax Trends tabulates standard VAT rates of OECD members
  back to the 1970s (known, not re-read for 2000 coverage). A search for an open panel of 2000
  standard rates for non-OECD countries found none; commercial compilations (PwC, KPMG, VATCalc)
  are current-year and proprietary, and the IMF's compilations fall under the IMF terms.

So a statutory rate is published for about half the countries for CIT and for the OECD members
for VAT. Where neither is published, the collection efficiency must come from somewhere else; P2's
donor rule (same World Bank region, closest log GDP per person; `econ::people::donor`, ADRs 0014,
0724) gives the efficiency of a country of similar income and region. Besley and Persson (2014,
JEP 28(4), abstract read) tie low tax collection to the same forces that keep income low
("weak institutions, fragmented polities ... a poor norm for compliance"), which is the reason to
match on income and region.

### 4. Informality

- The World Bank's **Informal Economy Database** (Elgin, Kose, Ohnsorge and Yu 2021; brief read
  2026-12-22) gives eleven measures for up to 196 economies, 1990 to 2020, among them DGE and
  MIMIC output estimates, self-employment, informal employment and employment outside the formal
  sector. The page states no licence, only a citation request; under the manifest's rules a
  source with no licence stated is `closed_source_only` and must be cleared before an open
  release.
- **ILOSTAT** (`ilostat`, CC BY 4.0 since 3 May 2023, already in the manifest) publishes the ILO
  modelled estimates of employment by status in employment for nearly every country from 1991
  (known from the ILOSTAT catalogue, not re-read today). The share of own-account and
  contributing family workers in employment is one of the IED's own measures (self-employment)
  and is available for 2000 everywhere. ILOSTAT's informal employment rate (SDG 8.3.1) is
  survey-based and sparse before 2005.

So a measure with full 2000 coverage under a cleared licence is the ILO modelled self-employment
share; it is a proxy for the informal share of the wage, consumption and profit bases, coarser
than an output measure.

### 5. Spending by function

- **COFOG.** Eurostat `gov_10a_exp` (metadata read): EU members, Iceland, Norway and
  Switzerland; divisions "should start in 1995, subject to derogations"; groups (second level)
  "compulsory for general government only, subject to derogations, from 2001 onwards". Eurostat
  data of EU, EFTA and candidate countries are reusable with attribution (the manifest's reading
  for `eurostat-sbs-regional`). The OECD's general government expenditure by function (National
  Accounts) covers the other OECD members under `oecd-stats`' licence (coverage by year known in
  outline, not re-read). The COFOG divisions (01 general public services with 01.7 public debt
  transactions, 02 defence, 03 public order, 04 economic affairs with 04.3 fuel and energy, 05
  environment, 06 housing and community amenities, 07 health, 08 recreation, culture and
  religion, 09 education, 10 social protection with 10.2 old age and 10.3 survivors) are from
  knowledge of the UN classification; the Eurostat page read names the ten divisions and the
  public debt transactions and old age groups without codes.
- **IMF GFS COFOG** covers more countries but is IMF data (excluded above).
- **WDI function series** carry `License_Type` "CC BY-4.0" (read 2026-12-22): education
  SE.XPD.TOTL.GD.ZS (source UNESCO UIS), domestic general government health expenditure
  SH.XPD.GHED.GD.ZS (source WHO Global Health Expenditure Database), military expenditure
  MS.MIL.XPND.GD.ZS (source SIPRI). These three give health, education and defence for nearly
  every country (GHED starts in 2000, known); pensions, other social protection, economic affairs
  and general services have no open global series for 2000.

The engine's seven categories leave out general public services other than interest, public order
and safety, and recreation, culture and religion, which together are a large part of primary
spending (order of 5 to 9 percent of GDP in EU members around 2000, from memory of Eurostat
COFOG tables, not re-read). Without a category for them either the shares sum to less than primary
spending over revenue, which turns the 2000 primary balance into a surplus, or they are spread
over categories they do not belong to. Energy subsidies are the negative wedges of system 233
(ADRs 0640 to 0642, #949 table 13); a spending category for them as well would pay them twice.

In P5a spending is paid as transfers by population (ADR 0361) and only the education category
is read by another system (223, #1647), so the split of the residual matters to no run before
P6 budgets; the level (the primary balance) matters to the debt path at once.

### 6. Debt, balances and interest

- **World Bank Cross-Country Database of Fiscal Space** (`wb-fiscal-space`, already in the
  manifest): Data Catalog "License: Creative Commons Attribution 4.0", 202 countries, 1990 to
  2022 (read). The 2017 working paper (Kose, Kurlat, Ohnsorge and Sugawara, WPS 8157, read)
  lists general government gross debt (186 countries), primary balance (184) and fiscal balance
  (191), all in percent of GDP, from the IMF and the World Bank, and "no series" for interest
  payments or an effective interest rate. The difference of primary and fiscal balance is net
  interest.
- **WDI GC.XPN.INTP.RV.ZS** (CC BY-4.0, read): interest payments on government debt as a percent
  of revenue, central government (the limitations field notes consolidation varies).

Net interest understates the cost of gross debt where a government holds interest-earning assets
(a net creditor's net interest is negative), and the opening balance is gross debt (ADR 0869), so
gross interest over gross debt is the rate consistent with the account; net interest is the
fallback, floored at zero.

### 7. The values no table holds

- **Compliance.** Nothing in 2000 data separates a country-wide compliance factor from kappa
  (finding 1), and nothing moves it before Section 10 institutions (P6). A value of 1 is a
  normalisation, not an estimate: kappa then carries collection efficiency.
- **P22, depreciation and build rate, and capacity spending.** Besley and Persson (2009, AER
  99(4), abstract read) model fiscal capacity as an investment; the register identifies P22 from
  revenue-to-GDP paths (Calibrated, P9). No 2000 cross-section gives capacity spending per
  instrument; tax-administration cost data (OECD Tax Administration series, ISORA) start in the
  mid-2000s (known, not re-read) and have not been audited for licence. With `d = 0` and `g = 0`
  capacity stays at its inverted 2000 value, so the 2000 collection efficiencies hold and
  revenue moves with the bases and the formal share; that is the status quo the P9 fit departs
  from, the same start-at-off practice as P03b (ADR 0508). Any `d > 0` with zero capacity spending
  would make revenue decay from tick 1, a drift with no counterpart in data.
- **Interest rate.** Per country from finding 6, annual, compounded to the tick:
  `(1 + r)^(1/12) - 1`.

### 8. The CI pack fixture

`tests/fixtures/pack-ci` keeps 31 countries (EU 27, GBR, USA, CHN, JPN) and one rest-of-world
economy built by `subset_ci.toml` rules (key, sum, GDP-weighted mean, any). Columns stated as
shares of GDP combine correctly by the GDP-weighted `mean`, flags by `any`; a rate does so only
when weighted by what it prices (the interest rate by debt; corrected 2026-12-22, RFC 0546). The kept
countries exercise both paths: the EU members, GBR, USA and JPN have Revenue Statistics and
COFOG rows, and CHN has Revenue Statistics (Asia-Pacific edition) but no open COFOG, so it takes
the function-series path. A table in money units would need `sum` and a currency for the rest of
world, which shares avoid.

## What the evidence settles

- Tables carry data only, as shares of GDP and annual rates; the kernel's tau and kappa are
  computed at section load against the run's own tick-0 bases.
- tau is statutory for VAT and corporate tax where the OECD publishes it, effective elsewhere;
  kappa starts as the collection efficiency; instruments without a statutory rate take the
  country's VAT efficiency, else its corporate one, else its donor's.
- Revenue from OECD Global Revenue Statistics, fallback WDI GFS group totals split by a donor,
  then a donor; rates from OECD Corporate Tax Statistics and Consumption Tax Trends; informality
  from the ILO modelled self-employment share; debt and balances from the World Bank fiscal space
  database; gross interest from WDI, net interest as fallback.
- Spending: an eighth category for general services; energy subsidies zero (system 233); COFOG
  from Eurostat and the OECD, else WDI health, education and defence with the rest split by a
  donor's COFOG proportions; level set by the 2000 primary balance.
- Compliance 1 (normalisation); P22 starts at zero with zero capacity spending (marked
  shortcut, #546) until the P9 fit.

## Not verified

- The OECD licence statement (CC BY 4.0 since July 2024) is the manifest's earlier reading; the
  OECD pages did not render today.
- 2000 coverage per country of the Global Revenue Statistics, Consumption Tax Trends and OECD
  COFOG tables is not counted here; the builder counts it and logs it.
- The OECD and COFOG classification codes, the ILO modelled status-in-employment series, GHED
  starting in 2000, and the size of general services in EU spending are from knowledge.
- No open 2000 source for royalties outside the regional Revenue Statistics editions was found;
  the search was short.

## Corrections

2026-12-22 (#1666). Finding 8 said rates combine correctly by the GDP-weighted mean; the interest
rate needs debt weights and the statutory rate a mean over the members that publish one (RFC
0546, ADR 0893). Gap years follow ADR 0812's window, not the nearest year either side (ADR 0892).
