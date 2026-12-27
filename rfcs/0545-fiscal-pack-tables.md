# RFC 0545. Fiscal pack tables: columns, sources and the values no table holds

Status: accepted
Date: 2026-12-22
Design sections: 9.6, 16, 17.1; `specs/money/SPEC.md` (State components, Fiscal state, Pack tables, Parameters)
Release: 1.0, P5a (#1663; #949 tables 11 and 12, #1651 item 1)
Research: [Fiscal pack tables: columns, sources and the values no table holds](../docs/research/fiscal-pack-tables-2026-12-22.md)

## Summary

`section.fiscal` is built from pack tables and Section 17 defaults only (ADR 0418), and no fiscal
table exists. #949 proposes tables 11 and 12, leaves their columns to the builder PR, and names a
revenue source the manifest rejects (`unu-wider-grd`, non-commercial share-alike) and one it keeps
out of every pack (`imf-data`, commercial reuse needs the IMF's permission). RFC 0542 (ADRs 0868
to 0874) fixed each instrument's payer and how the 2000 debt opens. This RFC fixes the tables'
names, keys, columns and units, their sources under ADRs 0005 and 0050 with the fallback for
countries a source misses, how section load turns the data into the kernel's rates and
capacities, and where the values no table holds come from: compliance, P22's start values,
capacity spending and the interest rate. It adds a spending category for general services and
makes the spending shares and the interest rate per country, which the code (#1657, #1651)
implements. No code changes here.

## Decisions

### D1. Which tables, keyed how, in what units?

Options:

- A. Three tables of data, no model quantity in them; amounts as shares of GDP, rates annual:
  - `econ_revenue.arrow`, key (country, instrument 0..7 in `fiscal.rs` order): `revenue`
    (general government revenue of the instrument in 2000 over 2000 GDP), `statutory_rate` (the
    VAT standard rate on 1 January 2000 for instrument 2, the statutory corporate rate for 3,
    zero elsewhere), Boolean `rate_published` (the rate is a published statutory rate),
    `informality` (D3; zero for tariffs, royalties and seigniorage), `year` (`u16`, the source year
    used, 0 on a donor row), Booleans `revenue_imputed` (a donor's ratio), `revenue_split` (a
    group total split by a donor's proportions) and `informality_imputed`;
  - `econ_fiscal.arrow`, key country: `debt` (general government gross debt at the end of 1999
    over 2000 GDP), `primary_balance` (2000, over GDP), `other_revenue` (2000 general government
    revenue outside the eight instruments: property and other taxes, non-tax revenue other than
    royalties, grants; over GDP), `interest_rate` (annual effective rate on gross debt, D7),
    Booleans `debt_missing`, `primary_balance_imputed`, `other_revenue_imputed`,
    `interest_net`, `interest_imputed`;
  - `econ_spending.arrow`, key (country, category 0..7 in `fiscal.rs` order, D5): `spending`
    (2000 primary spending of the category over GDP), `year`, Booleans `cofog` (from a COFOG
    table) and `spending_imputed` (a donor's proportion).
  Section load converts with the run's own 2000 GDP of the country, so the tables need no
  currency, and the flags follow the manifest's imputation count (ADR 0862).
- B. #949's two tables with model columns (effective rate tau, base share, capacity kappa): kappa
  and tau depend on the run's bases, which the pack builder does not have, and a stored kappa
  would be a second representation of a quantity the section computes.
- C. Money amounts in 2000 US dollars: needs exchange rates in the reader and a `sum` rule for
  the CI fixture's rest of world, where shares combine by the GDP-weighted mean.

Recommendation: A, because a table of published ratios is data a reader can check against its
source, the inversion against the run's own bases (D2) reproduces each inverted instrument's
2000 revenue exactly whatever the run's GDP, and shares aggregate correctly in the CI fixture (D9).

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0883

### D2. Is tau a statutory or an effective rate, and where does kappa start?

Options:

- A. Statutory where a statutory rate is published, kappa the collection efficiency inverted at
  section load: with `R*` the table's revenue times the country's GDP per tick and `B` the base
  the kernel measures at tick 0 (wage bill for 0 and 1, pop spending for 2 and 5, the profit pool
  for 3, section B sales for 6), compliance 1 (D8):
  - VAT and corporate tax with `rate_published`: tau the statutory rate,
    `kappa = R* / (tau (1 - informality) B)`;
  - the country's administrative efficiency `kappa_adm` is VAT's kappa, else corporate tax's,
    else its donor's `kappa_adm` (P2's rule, `econ::people::donor`, among countries with one);
  - personal income, payroll, excises, and VAT or corporate tax without a published rate:
    `kappa = kappa_adm`, `tau = R* / (kappa (1 - informality) B)`; excises' `R*` is the table's
    excise revenue less the energy wedges' tick-0 excise revenue when `section.energy_policy` is
    on (ADR 0870), floored at zero;
  - tariffs and royalties: kappa 1, informality 0 (9.6: they need little capacity); royalties'
    tau is `R* / B`; tariffs' revenue is the TARIFF receipts (ADR 0870), the table's column
    validates them and the gap is logged;
  - seigniorage: tau 0 (ADR 0870).
  An inverted kappa above 1 becomes 1 with tau the effective rate, and a tau above 1 refuses the
  section with the country and instrument named; each clamp is counted in the section's log.
- B. Effective for all, kappa 1: reproduces 2000 but kappa sits at P22's ceiling, so capacity
  can only fall, and a rate edit has no efficiency between law and revenue.
- C. Statutory for all: no single statutory rate exists for progressive income tax, payroll
  with ceilings, specific excises or royalty regimes, and no open source has 2000 rates beyond
  OECD members.

Recommendation: A, because a statutory rate times C-efficiency is how a rate change is costed
(Keen 2013), kappa below 1 gives P22 room to work, the effective rates where no statutory rate
exists are the only scalar the data hold, and the inversion reproduces the 2000 revenue of each
instrument it is inverted for exactly on the run's own bases (tariffs, seigniorage and the
excise floor excepted; Corrections).

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0884

### D3. Where does informality come from?

Options:

- A. The ILO modelled estimates of employment by status in employment, 2000 (`ilostat`, CC BY
  4.0): own-account workers and contributing family workers over total employment, for
  instruments 0, 1, 2, 3 and 5; zero for 4, 6 and 7. A country the estimates miss takes its
  donor's share, flagged.
- B. The World Bank Informal Economy Database (DGE output share): states no licence, so
  `closed_source_only` until cleared, and its DGE series misses some countries.
- C. Zero, folded into kappa: kappa would then rise toward 1 as if informal activity were taxed,
  and formalization (ADR 0031) would have no share to move.

Recommendation: A, because it covers nearly every country in 2000 under a licence the manifest
already holds, self-employment is one of the Informal Economy Database's own measures (Elgin,
Kose, Ohnsorge and Yu 2021), and it keeps the formal share apart from capacity. An output measure
replaces it when a cleared source has 2000 coverage (follow-up).

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0885

### D4. Which sources give revenue and rates, and what does a country they miss take?

Options:

- A. In order, each step flagged:
  1. OECD Global Revenue Statistics (`oecd-stats`): 1100 personal income; 2000 and 3000 payroll
     and social contributions; 5111 VAT; 1200 corporate; 5123 customs; 5121 excises; royalties
     (GFSM 1415 rents) from the regional editions' non-tax tables where published; property and
     other taxes into `other_revenue`. The nearest year in 1998 to 2002 where 2000 is missing,
     the year recorded (the ADR 0283 rule).
  2. Else WDI's GFS-based series with `License_Type` CC BY-4.0 (`wdi` allowlist): taxes on
     income, profits and capital gains; on goods and services; on international trade; social
     contributions, each a share of revenue, split within a group (personal and corporate; VAT
     and excises) by the donor's proportions, `revenue_split`.
  3. Else the donor's ratios to GDP, `revenue_imputed`; royalties outside the regional editions
     take the donor's ratio of royalties to section B value added.
  Statutory rates: OECD Corporate Tax Statistics (corporate, from 2000), OECD Consumption Tax
  Trends (VAT, OECD members); none are imputed, D2 handles the rest. `unu-wider-grd` and
  `imf-data` are not read.
- B. UNU-WIDER GRD as #949 names it: rejected in the manifest (non-commercial, share-alike).
- C. IMF GFS: commercial reuse needs the IMF's permission and bulk download is barred (IMF terms,
  read 2026-12-22); a paid build cannot carry it.

Recommendation: A, because Global Revenue Statistics covers 135 economies on one classification
under CC BY 4.0, the WDI series are the open route to the IMF's GFS totals, the donor rule is the
pack's rule for a missing country (ADRs 0014, 0724) and matches on income and region, which
drive tax structure (Besley and Persson 2014).

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0886

### D5. Which spending categories, and what is in each?

Options:

- A. Eight categories, adding general services, mapped from COFOG: pensions 10.2 and 10.3;
  health 07; education 09; social transfers 10 less 10.2 and 10.3; defence 02; infrastructure
  04, 05 and 06, less 04.3 where the group is reported; energy subsidies zero, since they are the
  negative wedges of system 233 (ADRs 0640 to 0642, #949 table 13); general services 01 less
  01.7, 03 and 08. Interest (01.7) is not a category: system 232 pays it on the debt. 9.6's list
  gains general services; `N_SPENDING` becomes 8 in the implementing PR.
- B. Seven categories, the residual spread over them pro rata: puts police, courts and public
  administration into pensions and health.
- C. Seven categories, the residual dropped: the shares sum below primary spending over revenue,
  so every country starts with a primary surplus the data do not show.

Recommendation: A, because primary spending is then covered exactly as COFOG divides it, the
2000 primary balance is reproduced, and no subsidy is paid twice.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0887

### D6. Which sources give spending, and at what level?

Options:

- A. Level: total primary spending is total revenue (the eight instruments plus `other_revenue`)
  less the primary balance of `wb-fiscal-space`, one source for every country's balance.
  Composition: COFOG general government from Eurostat `gov_10a_exp` (EU, EFTA) and the OECD
  (other members), groups from 2001 where 2000 lacks them; else WDI's CC BY-4.0 series for
  health (WHO GHED), education (UNESCO UIS) and defence (SIPRI), with the rest of primary
  spending split over pensions, social transfers, infrastructure and general services by the
  donor's COFOG proportions among countries with COFOG rows, `spending_imputed`. Categories are
  scaled to the level, and section load sets each country's `spending_share` to the category
  over total revenue, so the shares apply to the revenue the run collects and the primary
  balance keeps its 2000 ratio to revenue.
- B. IMF GFS COFOG for all: excluded (D4).
- C. Shares over the eight instruments' revenue only: spending would include what grants and
  other revenue pay for, and debt would grow by that much more than in data.

Recommendation: A, because every series read is under a cleared licence, health, education and
defence (the categories other systems read or will read) are measured for almost every country,
and only the split of the residual, which no system reads before P6 (ADR 0361), rests on a donor.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0888

### D7. Where do the 2000 debt and the interest rate come from?

Options:

- A. Debt: `wb-fiscal-space` general government gross debt, end of 1999, converted to a share of
  2000 GDP with WDI nominal GDP in local currency; a country without it opens at zero with
  `debt_missing` (ADR 0869). Interest rate, per country: gross interest (WDI GC.XPN.INTP.RV.ZS
  times total revenue) over end-1999 gross debt; else net interest (primary less fiscal balance
  of `wb-fiscal-space`) over that debt, floored at zero, `interest_net`; else the donor's rate,
  `interest_imputed`. Annual in the table; section load holds `(1 + r)^(1/12) - 1` per tick for
  the run (#546 item 3), one per country, which the implementing PR makes a per-country field.
- B. One rate for every country (the engine's present field): a held world rate misprices debt
  service by several points between countries.
- C. Net interest everywhere: a net creditor's rate on gross debt would be negative.

Recommendation: A, because the opening balance is gross debt (ADR 0869), gross interest over it
is the rate that balance bears, both series are under cleared licences, and the fallbacks are
flagged.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0889

### D8. Where do compliance, P22's start values and capacity spending come from?

Options:

- A. Compliance 1 for every country, a normalisation (new Section 17 row): no 2000 source
  separates it from kappa, which carries it (D2). P22 starts at `d = 0` and `g = 0` per tick and
  capacity spending at zero for every instrument, so capacity holds its 2000 value: a Section 17
  default, marked as a shortcut tracked by #546, until the P9 fit to revenue-to-GDP paths, which
  then needs capacity spending per country (follow-up).
- B. Literature values of d and g with zero capacity spending: revenue decays from tick 1, a
  drift with no counterpart in 2000 to 2001 data.
- C. Capacity spending from tax-administration cost data: OECD and ISORA series start in the
  mid-2000s and their licence is not audited; and with any `d > 0` it needs per-country
  steady-state values the engine has no field for.

Recommendation: A, because only the product is identified in 2000, zero is the nested status quo
the P9 fit departs from (as P03b starts off, ADR 0508), and a default stays a marked shortcut with
an issue (ADR 0418).

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0890

### D9. What do the manifest and the CI pack fixture need?

Options:

- A. The builder PR adds manifest entries or role lines for OECD Corporate Tax Statistics,
  Consumption Tax Trends and general government expenditure by function (under `oecd-stats`'
  licence), Eurostat `gov_10a_exp` (EU, EFTA rows only), the WDI allowlist series of D4, D6 and
  D7, and an ILOSTAT role line for status in employment; `pack check-sources` stays clean. The CI
  fixture carries the three tables for its 31 countries and the rest of world, with
  `subset_ci.toml` rules: keys `key`; every share, ratio and rate `mean` (GDP-weighted); flags
  `any`; `year` `first`. Its countries exercise both spending paths (CHN has no open COFOG).
- B. The fixture carries only the countries with full data: the fallback path would go untested.

Recommendation: A, because the switch-on tests then run both paths on CI, and GDP-weighted means
of GDP shares are the rest of world's own ratios.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0891

## Earlier decisions this touches

- ADR 0418: kept; P22's zeros and capacity spending are Section 17 defaults marked as shortcuts.
- ADRs 0869, 0870: kept; D1 places ADR 0869's "table 11" debt in `econ_fiscal`, and D2 takes the
  excise revenue net of system 233's wedges as ADR 0870 assigns fuel excises to them.
- ADR 0361: kept; the spending shares become per country and gain an eighth category.
- #949's proposals for tables 11 and 12 (names, `unu-wider-grd`, `imf-data`, a stored kappa) are
  replaced by D1, D4 and D6.

## Shortcuts that stay

- Capacity holds its 2000 value until P22 is fitted (#546).
- Informality is the self-employment share, a proxy, until an output measure under a cleared
  licence covers 2000.
- One administrative efficiency serves the instruments without a statutory rate.
- Grants and other revenue are not received; spending scales with the revenue the run collects.
- Royalties outside the regional Revenue Statistics editions rest on a donor.

## Follow-ups

- Builder (owner-side, #949 tables 11 and 12): the three tables, manifest entries, CI fixture.
- Code (#1657, #1651): per-country `spending_share` and `interest_rate`, `N_SPENDING` 8, the
  section-load inversion of D2, a new fiscal snapshot tag.
- P9: capacity spending per country and the P22 fit.
- An informal output share under a cleared licence; a 2000 royalty source.

## Spec changes

- 9.6: spending categories gain general services, energy subsidies are system 233's wedges; the
  pack tables, the load-time inversion, the sources, compliance and P22's start (ADRs 0883 to
  0891).
- 16: the government revenue and spending row replaced by the sources of D4, D6 and D7 (ADRs
  0886, 0888, 0889).
- 17.1: P22's start values (ADR 0890); new P216, compliance (ADR 0890).
- `specs/money/SPEC.md`: State components (kappa's initialisation), Fiscal state, a Pack tables
  section, Parameters (ADRs 0883 to 0891).

## Corrections

2026-12-22 (#1666, from CodeRabbit's review of #1664). The recommendations of D1 and D2, 9.6 and
ADR 0884's topic said the inversion meets every instrument's 2000 revenue exactly; it meets it for
the instruments it inverts (personal income, payroll, VAT, corporate, excises, royalties). Tariffs
collect the run's TARIFF receipts, which the table's column checks with the gap logged;
seigniorage is zero (ADR 0870); and where the energy wedges' tick-0 excise exceeds the table's
excise revenue, the excise instrument floors at zero and the total exceeds the table. The money
SPEC's Invariants gain D6's closure, the eight categories summing to total revenue less the
primary balance, with its tolerance and tests. Three choices the review found are decided in RFC
0546: D4's nearest year in 1998 to 2002 and D6's groups from 2001 give way to ADR 0812's window
(ADR 0892, amending ADRs 0886 and 0888); D9's GDP-weighted mean for every rate gives way to the
debt-weighted interest rate and a statutory rate over the members that publish one (ADR 0893,
amending ADR 0891); and D2's inversion and D7's rate gain defined zero cases and a donor pool of
measured values only (ADR 0894, amending ADRs 0884 and 0889). Their text above stands as decided.
