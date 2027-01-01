# Money SPEC

Status: approved (Antonio, 2026-11-10). P5 Branch 0 spec; most of it is built behind switches (`specs/SWITCHES.md`, `specs/p5/PLAN.md`); ADRs 0025, 0040, 0042, 0043, 0080, 0090, 0168, 0176, 0202 and 0204 accepted by RFC 0337 (2026-11-10)
Phase: P5 (P5a money and fiscal, P5b banks, debt and flows)
Design sections: 7.4, 9.1 to 9.14, 15.3 to 15.5, 17, 19.2, 19.4, 21.1; ADRs 0025, 0040, 0042, 0043, 0080, 0090, 0095, 0100, 0168, 0176, 0202, 0204, 0227 to 0231, 0233, 0236, 0242, 0278, RFC 0286; plan `specs/p5/PLAN.md`

## Purpose

`ceteris-finance` (balance sheets, rules, banks, asset markets, sovereign debt, flows) and the
money and fiscal parts of `ceteris-econ` own claims and the state's budget: sector balance
sheets and the matrices that close them, monetary and exchange-rate regimes and policy rules,
the fiscal state, banks and their contagion, asset-price clearing, sovereign debt and
restructuring, capital flows. It reads real output, wages, prices, trade balances and population
from `specs/econ/SPEC.md`, `specs/trade/SPEC.md` and `specs/pop/SPEC.md`; it writes interest, taxes,
transfers, credit conditions and the exchange rate back. It does not own the real price rule and
investment orders (`specs/econ/SPEC.md`; Branches E and D build them against this contract),
elections and fiscal politics (P6), war finance (P7), hazards of pandemics and technology jumps
(P8), endogenous monetary union entry and exit (fixed at t0 until 2.0, ADR 0242; observed
entries are replay events, ADR 0670), derivatives and credit
derivatives (excluded, 9.8), or non-1.0 asset classes (ADR 0207). Until Branch A the observed
imbalances stay exogenous transfers (9.5, ADR 0100) and profits are owned nationally (ADR 0308).

## State components

| Component | Entity | Type | Units | Initialized from |
|---|---|---|---|---|
| Sector balance sheet | (country, sector in {households, enterprises, banks, government, central bank}) x instrument | `i128` | local currency minor units | National financial accounts (OECD, ECB, Fed Z.1), imputed elsewhere (9.1, 9.14) |
| Rest-of-world position | country x instrument | `i128` | minor units | IMF IIP, Lane and Milesi-Ferretti (2018) |
| Holdings matrix | (holder class, instrument) | `i128` | minor units | IMF CPIS, ECB SHS, US TIC (research pack, 9.14) |
| Transactions-flow matrix | (country, sector, flow) | `i128` | minor units per tick | Built by the tick from journal postings, not initialized |
| Regime | country | enum | n/a | Ilzetzki, Reinhart and Rogoff de facto classification (9.2) |
| Currency bank, retired flag | currency | country index, `bool` | n/a | The bank fixed when the layer opens, that of its largest country by base nominal GDP; not retired (ADRs 0674, 0676, 0965) |
| Expected inflation pi^e_a, last index I_a | currency area | `f64` | per month, index | 0 and the area's base index at t0 (ADR 0484) |
| Policy rate, neutral-rate filter state | central bank | `f64`, small struct | per year | Policy-rate series; initial r* from published HLW estimates (ADRs 0176, 0182) |
| Reserves | central bank | `i128` | minor units | total reserves of December 1999 in wb-gem, else P280 (ADRs 1157, 1158) |
| Fiscal capacity kappa | (country, revenue instrument) | `f64` | share | Collection efficiency inverted at section load from `econ_revenue` against the run's tick-0 bases (ADR 0884) |
| Public capital k | country | `f64` | ratio to the path at the opening infrastructure share | 1 (ADR 0977) |
| Bank archetype book | (country, archetype) | `i128` loans, deposits, equity; `f64` rates, `z_b` | minor units | `econ_banks` at section load (ADR 1023) |
| Term loan | enterprise | `i64` | minor units | The country's loans by base gross operating surplus (ADR 1023) |
| Latent demand eta | (investor class, asset) | `f64` | logit units | Backed out so 2000 holdings reproduce exactly (9.9); data-determined |
| Asset price P, quantity Q | asset | `f64`, `i128` | price index, units | 2000 market values |
| Sovereign debt stock | (state, currency, maturity bucket) | `i128` | minor units | BIS debt securities, Arslanalp and Tsuda (9.8) |
| Default and restructuring state | state | enum, `f64` | n/a | Default history (Cruces and Trebesch; Horn, Reinhart and Trebesch) |
| Province housing stock, price | province | `f64` | dwellings, price index | Residential price series, land availability (ADR 0040) |
| Capital pipeline | (cell, asset class, stage) | `f64` | work in progress, money | 2000 steady state of ADR 0089 (ADR 0204) |
| Risk-appetite state | world | 4 `f64` | premium a year, log size of surprises | 0, its average (9.12, RFC 0620) |
| Event log | world | core `EventLog`, 20 bytes an event | events | Empty at t0; a tagged section closing the snapshot while a logging section is on or it holds an event (ADRs 0786, 0788) |

Money amounts are exact integers; `i128` where flows can exceed `i64` (aggregates, world and
rest-of-world accounts, as in ADR 0106). Prices, rates and ratios are `f64` (ADR 0108's f64 rule
stands). No `HashMap` reaches state.

**Bounds (ADR 0236).** The demand system is about 2,000 assets by 2,000 investor classes
worldwide (9.9), held block-sparse by home bias; at one `i128` per nonzero holding and a few
percent density this is in the low megabytes at 2150. These are estimates from the design text,
not measurements; Branch A replaces them with measured sizes and a stated bound per table before
it merges. The transactions-flow matrix is rebuilt each tick, not stored. The capital pipeline
is bounded by the longest stage (ADR 0204 time to build) times cells times two classes
(structures and equipment, ADR 0617). Event logs of crises and restructurings are bounded by
retention (ADR 0212). A peg's bank takes up its
financier's balance in `i64` transfers, at most `MAX_ABSORB_STEPS` (4,096) of them, about 3.8e18
numeraire units per balance (`crates/ceteris-econ/src/fx.rs`, #1174). A checkpoint whose financier
balance lies beyond that, or whose financier account lies beyond the ledger, is refused at decode
with a `DecodeError`, never moved step by step
(`restore_rejects_a_financier_balance_a_peg_cannot_move_in_bounded_steps`).

## Pack tables (ADRs 0883 to 0891, 0980 to 0985, 1312 to 1315)

Written by `pack build` (`econ::fiscal`) when every source below is cached and the origin has its
`vat_rates_Y.toml`, else left out together (ADR 0983). Built from `oecd-stats` (Global Revenue Statistics, Corporate
Tax Statistics, general government expenditure by function, National
Accounts Table 12), Eurostat `gov_10a_exp` and `gov_10a_main`, `wb-fiscal-space`, `wdi`, `gmsd` and
`wb-shadow-2010`, with the curated VAT rates (ADR 0981); never from `unu-wider-grd` or `imf-data`.
The CI pack fixture carries the same tables for its countries and rest of world (shares of GDP by
GDP-weighted `mean`; `interest_rate` by `mean_by:debt`, the debt-weighted mean, GDP-weighted where
the combined debt is zero; `statutory_rate` by `mean_if:rate_published`, the GDP-weighted mean over
members with a published rate; `unrated_revenue` by `unrated_unless:rate_published`, the members' own plus the instrument revenue of members without a published rate, over the combined GDP; flags `any`; ADRs 0891, 0893, 0904), and the same rules combine any pack
country built from several source economies. A missing column in a source, or a code with no values, fails the build.
Amounts are shares of the country's GDP, rates annual. A fiscal-year reporter's values are first put
on calendar years: `fiscal_years.toml` gives each source's fiscal year and label rule per country,
and calendar Y combines the fiscal years overlapping it by their months in Y, as the source's
ratios to GDP (ADR 0980), a COFOG group's share formed within each
fiscal year before weighting; `debt`, a stock at the end of 1999, is interpolated in time between the
fiscal-year-end stocks either side; one overlapping year or side alone is flagged `fiscal_year_single` (ADR 0907). Every series is read for 2000, else for the
latest year from 1995 to 1999, never a later one (ADRs 0812, 0892).

| Table | Key | Content |
|---|---|---|
| `econ_revenue.arrow` | country, instrument 0..7 | `revenue` (2000, over GDP; tariffs validate the receipts), `unrated_revenue` (the part of `revenue` no published rate prices: sales and turnover taxes 5112 and 5113 for 2, else 0, and 0 on WDI-split and donor rows; ADR 0904), `statutory_rate` (VAT standard rate on 1 January 2000 for 2, statutory corporate rate for 3, else 0), `rate_published` (only where the country's own 5111 is above zero for 2), `informality` (shadow economy over official GDP, Schneider, Buehn and Montenegro 2010, 2000, else 1999, else the donor's, for 0, 1, 2, 3, 5; 0 for 4, 6, 7; ADR 0902), `year` (`u16`, 0 on a donor row), `revenue_imputed`, `revenue_split` (WDI's groups for 0, 2, 3 and 5, and unallocated income taxes for 0 and 3, split as a donor's), `informality_imputed` |
| `econ_fiscal.arrow` | country | `debt` (general government gross debt at the end of 1999 over 2000 GDP), `primary_balance` (2000), `other_revenue` (2000 revenue outside the eight instruments), `interest_rate` (annual: gross interest over the end-1999 debt, else net interest floored at 0, else the donor's, also where that debt is zero or missing (ADR 0894); gross interest is COFOG 01.7 before WDI's, ADR 0985), `debt_missing`, `primary_balance_imputed`, `other_revenue_imputed`, `interest_net`, `interest_imputed`, `fiscal_year_single` |
| `econ_spending.arrow` | country, category 0..7 | `spending` (2000 primary spending, over GDP; categories sum to total revenue less the primary balance), `year`, `cofog`, `spending_imputed` |
| `econ_banks.arrow` | country, archetype 0..4 (9.11's order) | `loans` (to enterprises at the end of 1999, over 2000 GDP), `capital` (total capital over risk-weighted assets), `loan_rate`, `funding_rate`, `cost_rate` (running costs less fees, over loans), annual, 2000; all zero for a country without national accounts data (ADRs 0369, 1023). No pack has it yet (#575) |
| `econ_state_share.arrow` | country | `oil_gas`, `power`: the state's part of 2000 value added in oil and gas extraction and in power, 0 to 1 (ADR 1215). No pack has it yet (#949) |

Revenue: Global Revenue Statistics (1100, 2000 and 3000, 5110 (5111, 5112, 5113; ADR 0904), 1200, 5123, 5121; royalties from
the regional editions' non-tax tables, else general government rent revenue D.45 from Eurostat
`gov_10a_main` for EU and EFTA rows and OECD National Accounts Table 12 elsewhere, ADR 0903), the latest year from 1995 to 1999 where 2000 is missing
(ADR 0892), taxes left unallocated (1300) by the country's own split of 1100 to 1200, else a donor's
(ADR 0982); else WDI's GFS group totals
split by the donor (instrument 2 at the donor's 5110 share of 5100; same World Bank region, closest log GDP per person, `econ::people::donor`),
where an oil state's persons pay at most what the donor's persons pay over GDP and its companies the rest (ADR 1321);
else the ratios of a donor among all countries with taxes, an oil state's (oil and gas rents above 10% of GDP) from another oil state (ADR 1314). Total revenue: Eurostat's TR, else Table 12's total over its own taxes times Revenue Statistics'
total, else taxes plus the regional editions' or WDI's non-tax revenue, else WDI's, the last two only of the balance's year
and where revenue less the balance is at least government consumption (ADR 1312), else, where the year's taxes are measured outside an oil state, taxes plus a donor's
other revenue (ADR 0982); else the primary balance plus the spending that government consumption gives, `NE.CON.GOVT.ZS` times
(`GC.XPN.TOTL.GD.ZS` + `GC.NFN.TOTL.GD.ZS` less interest) over consumption in the country's latest year with them from 1995, else
the middle ratio of the countries without general government accounts (ADR 1313). A donor's taxes and royalties above `spending + primary_balance` are scaled down to it by one factor (ADR 1319). A WDI revenue or consumption below 1% or above 100% of GDP is missing.
Primary balance: `wb-fiscal-space`, else the country's own central government accounts of 2000, else a donor's (ADR 1315). The build stops, naming every
country, where primary spending is not above 0 and at most GDP. Spending: pensions (COFOG 10.2, 10.3), health (07),
education (09), social transfers (10 less 10.2, 10.3), defence (02), infrastructure (04 to 06
less 04.3), energy subsidies (0: system 233's wedges), general services (01 less 01.7, 03, 08);
from COFOG where published, else WDI health (GHED) and education (UIS) and `gmsd` defence (ADR 0984) with the
rest in the donor's COFOG proportions (ADRs 0887, 0888). A COFOG group (10.2, 10.3, 01.7, 04.3) is
the country's share of the group in its division in the latest year from 1995 to 2000 that reports
it, applied to the 2000 division, else the donor's share among countries reporting the group in
that window; with none the build stops naming the group (ADR 0892).

## Equations

Notation follows spec/09. Parameter IDs are those of spec/17 where they exist; marks one
the accepting RFC must register (codes are taken only in that PR).

**Matrices (9.1; Godley and Lavoie 2007).** Balance-sheet matrix `B` (sectors by instruments,
columns sum to the instrument's issuer liability) and transactions-flow matrix `T`: every row
and column sums to zero each tick. Agent claims aggregate to the sector entries exactly, in
integers (Caverzasi and Godin 2015). Every asset is someone's liability: the who-to-whom matrix
sums to zero (V0, 9.8).

**Policy rule (9.2, 9.3; ADR 0176).** A bank's `pi_t` and `y_t` are its currency area's: the
consumption-weighted buyer price level of the area's cells, and the sums of its countries' real
value added and potential (ADR 0966). When a union entry changes an area's membership, its banks'
remembered price levels and base output are multiplied by the area's current value on the new
membership over that on the old. Prices are measured against a trend of
`pi*` a year (ADR 0243), `pi*` the target of the bank that sets the country's rate, so `pi_t = pi* + ln(P_t / P_(t-12))`
and an economy at rest is at its target; before the run prices were at their first level (ADRs 1037, 1038, 1058).
`i^_t = max(lb, r*_t + pi_t + a_pi (pi_t - pi*) + a_y y_t)`, and the rate goes to it as
`i_t = i^_t + P269^(1/3) (i_(t-1) - i^_t)`, whoever follows an anchor with it; a surprise (ADR 0619) comes on top and leaves nothing
behind (ADR 1120; `monetary.rs`; test `a_bank_moves_a_fifth_of_the_way_in_a_quarter`),
with coefficients P35 per central bank and `r*_t` the one-sided HLW Kalman filter state
(published variances), updated once a year by HLW's quarterly stage-3 model run verbatim over the
year's four quarters, the intercept taking the fourth quarter's r* (ADR 0875); P35's intercept is
the 2000 initial value of `r*`. The quarter's observations are the log of its mean monthly real
value added over the base, `pi*` plus the annualized log change of its mean price level, and its mean policy
rate less the four-quarter moving average of that inflation (ADR 0876). Before the origin a run
has no series: 1999Q4's mean price level is January 2000's level (so prices at rest
give 2000Q1 inflation pi*, ADR 1058), 1999's quarterly inflation is pi* in
the 2000Q1 lags and in the four-quarter averages of 2000Q1 to 2000Q3, the 1999Q3 and 1999Q4 real
rates are r*0 (ADR 0882), and output lies on the bank's trend, `g0/6` below the base in 1999Q4 and
a further `g0/4` in each quarter before it, with trend output at a zero gap (ADRs 0878, 0969). The
update runs in the first month of each year, after that month's rates are set, on the last year's
four quarters. All eleven parameters come
from one owner-side run per origin Y of HLW's pinned 2023 programs on the pinned workbook's input
series cut at Y-1 Q3, the last quarter released by 1 January Y, the quarters before the cut at
their latest vintage (ADRs 0461, 0906), curated in `hlw_Y.toml` with one
row per covered economy and a source per value, the United States' for every other bank (ADRs
0681, 0877, 0899); the filter starts from that run's one-step prediction to Y-1 Q4, r*0 and g0
as filtered at Y-1 Q3 with z0 = r*0 - c g0 and the predicted covariance `F P F' + Q` (ADRs 0878,
0900), and HLW's COVID terms off (ADR 0879). `y_t` is the log of
the area's real value added over its potential, value added at every enterprise's
natural-rate employment L0 under the tick's productivity and capital (`A VA0`), L0 moving with the
province's labour supply where population is on (ADR 1006), and the base of
HLW's output is real value added at the first step (ADR 0686). Each bank's 2000 values
come from the pack table `econ_monetary`, one row per currency (ADR 0682): its regime and anchor
derived from wb-gem's 1998 and 1999 official rates by Shambaugh's (2004) 2% band against a larger
currency already decided as unpegged, taken in descending order of 1999 GDP, freely falling
above 40% inflation (ADR 0677, #1316), from the extended new-LCU rate and CPI, a shared currency
from its first covered member and its members' summed GDP, a currency wb-gem lacks floating (ADRs
0683, 0684); r*0 and g0 from that origin run's estimates (1999Q3 carried to 1999Q4 for 2000)
for the United States, Canada and the euro area, the mean of the three for every other
bank (ADRs 0678, 0899, 0900); a_pi and a_y from one cited estimate per bank, Taylor (1993) where none lies in
P35's range (ADR 0679); pi* the target in force on 2000-01-01, a ceiling taken as stated, 2% with none (ADRs 0680,
0685); `inflation` the December 1999 CPI over December 1998, pi* without it (ADR 1096);
`reserves` wb-gem's total reserves of December 1999 over 1999 GDP, summed over the members that have both, and
`reserves_source`, null where it has none (ADRs 1157 and 1158). The annual
update is built (`hlw.rs`, `Policy::with_hlw`) and stays off from a run until those parameters are
in the pack (#1677) and the replication and band tests below pass on them (ADRs 0681, 0880,
#1314). A peg's filter is held at its
fallback rule (a float that pegs freezes its own); when the peg breaks the filter restarts there
at the next annual update and learns from the year after (#1308): the intercept stays at the
fallback rule's r* that year and the filter runs no quarterly step, restarting from that r* with
the trend growth it held, z = r* - c g and the start covariance of ADR 0878, with that year's four
quarterly observations as its lags (output and real rate from the fourth and third quarters, the
four inflation lags from the fourth, third, second and first, trend output at the fourth, third
and second at a zero gap) (ADR 0881). Asset purchases at the
bound enter the demand system as one more investor (9.9). Hard pegs take the anchor's rate, defend the
parity from reserves and stop when they do not cover what is offered; no premium is added to the rate under pressure (ADR 1060). Dollarized and union
members take the anchor's rate, whatever the anchor's regime, so a chain of pegs and followers
reaches its floating root and one with none gets 0 (#1305). Regime transition hazards on inflation,
reserve cover and recent peg breaks come from the hazards register (ADR 0242, Branch I); at zero rates regimes stay fixed.
Each switch a bank makes is one event in the world's log: the tick, system 230, kind 1
(`events::REGIME_SWITCH`), the country, and the index in `regime_hazard::CLASSES` of the class
switched to; a drawn class the bank has no regime for changes nothing and is not logged (ADR 0787).
The hazards make the monetary section a logging section. Under `section.peg_spells` (RFC 0705, ADR 1279, off by default)
each bank that pegs when the section opens leaves its peg at the rate 1 / (12 P348) a month and, once it floats, pegs again to
the same anchor at 1 / (12 P349), whatever its inflation and reserves, until the P9 fit supplies coefficients. A peg that begins
in a run holds what the currency is worth in the anchor's that month (`Policy::parity`, 1 for the pegs of the opening), restated
where either drops zeros or enters another currency (tests `spells_last_as_long_as_in_the_record`,
`a_peg_begins_again_at_the_rate_of_the_day`, `a_peg_keeps_its_worth_through_new_units`). With `section.moving_parity` on and a position of the financiers in it, a currency whose
bank gives its peg up is expected below the rate it held by P344 min(q_c / (P347 Y_c), 1), in the way of ADR 1273 (`a_peg_that_lenders_paid_for_ends_in_a_fall`).
A Policy edit `rate_shock.<country>` adds `size x 2^(-(m - m0)/P210)` to that country's rule from
the edit's month m0, never taking the rate below that rule's lower bound, and every peg and union
member on its chains takes it with the anchor's rate (ADR 0619).

**Fiscal state (9.6; ADR 0042).** `R_{j,i} = tau_{j,i} Base_{j,i} kappa_{j,i} compliance_j`;
kappa rises with spending on capacity and depreciates slowly (Besley and Persson 2009);
informality shrinks Base. Spending categories as 9.6; deficit `= spending + interest - revenue`,
financed by borrowing or monetary financing, budgets set by the state AI under institutional
rules (Section 10). Energy wedges and state energy cells (ADR 0278) enter as per-unit wedges and
profits to the government account, so either needs the fiscal system on and is refused without it
(the account is untouched while fiscal is off, ADR 0359; tests `energy_policy_without_fiscal_is_refused`
and `state_cells_without_fiscal_are_refused`, #630). A wedge's amount per country and good is
the wedge times the units bought there, rounded half to even once and split over the buyers by
their units, paid under TAX or, for a subsidy, GOV_TRANSFER (ADRs 0640 to 0642; test
`energy_wedge_is_paid_on_the_units_bought_in_the_country`, #631). Buyers and labour's wage floor read the
buyer price `p0 (p + t) / (p0 + t0)`, `p0` the base price and `t0` the wedge buyers paid at the base, both in
base money (ADRs 1001, 1002; test `base_energy_wedges_move_no_choice_until_they_change`). The government account is a ledger account per country
(ADR 0359) with Flows TAX, GOV_TRANSFER and GOV_INTEREST (ADR 0360); FINAL_DEMAND for a government purchase, the Policy edit `final_demand.<country>.<good>`: `round_half_even(v x MINOR_PER_UNIT)` minor units a month in the country's unit, refused when not finite, below 0 or beyond the ledger's minor-unit range, standing until set again, split over the country's provinces by population by largest remainder (ADR 0968) and spent at E3 at each province's buyer price through the sourcing of the ADR 0099 government share, the account paying the destination market for what is filled and keeping the rest, refused while fiscal is off (ADR 0910); MONEY_SCALE for the god-mode edit `money_scale.<country>`, which multiplies every money balance of the country's currency by lambda, each rounded half to even, the mint taking the difference, with `Consumption::after` and a pending one-off scaled alike (ADR 0909); and ONE_OFF for a one-off
transfer, the Policy edit `one_off.<country>`: `round_half_even(v x population x MINOR_PER_UNIT)`
minor units paid at the start of the edit's tick's E3 and split over the pops by population as spending is,
refused while fiscal is off (ADR 0710); spending is paid to pops as
transfers by population (ADR 0361), but for the government's own purchases (below); taxes are collected once per tick after E4, income and payroll
from pops on their wage income, VAT from pops on their spending, each split by largest remainder,
and corporate tax from the profit pool at E4 before it pays out (ADR 0362); the deficit is borrowing, the account's balance minus the debt
(ADR 0363), held nowhere else: interest is charged on minus the balance less what is set aside for purchases, and only fiscal flows
(taxes, transfers, interest, state-cell dividends, money issued) move the account, checked at
every tick (RFC 0454, ADR 0627; tests `energy_and_state_cells_move_the_debt_through_fiscal_flows`
and `end_tick_catches_planted_accounting_violations`, #630). The account is the general
government's treasury single account (ADR 0868). The 2000 debt `D_c` (table 11, gross, end of
1999) opens when the section opens, before the first tick: the government account pays `D_c` to
the country's debt holders' account under `GOV_DEBT` (Flow 24, no transactions-flow row), an
inert wide account opened with the section, after every account there is, and read as households
(ADRs 0869, 1095). Payers by instrument (ADR 0870): income and payroll from pops by wage income, VAT and
non-fuel excises from pops by spending, corporate tax from the pool at E4; with fiscal on, E4 moves
the rebate account's TARIFF and EXPORT_TAX receipts to the government account under TAX before the rebate pays
out, and those receipts are the tariff instrument's revenue, taxes on international trade (GFSM 1151 and 1152; ADR 0908); royalties
`tau x sales` of each enterprise of an extractive good (one that holds a division of ISIC section B, goods 1 and 2 of the ten; ADR 0970) at E4 before its payout, under TAX; state-enterprise
profits only by the state cells' DIVIDEND, on the goods and shares of `econ_state_share` (ADR 1215); seigniorage zero, and a rate on it or on the trade
taxes refused by `with_fiscal`. Interest is `round((i_g - n_c) x (-G_start))`, `i_g` the rate per tick, `n_c` the growth that the run leaves out (below; negative interest is paid by the pops, ADR 1096) and `G_start` the account's balance when the tick opens; the spending share reads the revenue of E4 and 232 (ADR 0871)
at each instrument's reference rate, the rate the run started with (ADR 0972). The Policy edits
`tax_rate.<country>.<instrument>`, `spending.<country>.<category>` and `transfer.<country>` set a
rate, a share and a transfer of `round_half_even(v x population x MINOR_PER_UNIT)` minor units a
month, paid with the spending by population, each standing until set again (ADRs 0971, 0973). With the energy
policy on, `energy_tax.<country>.<energy good>` (0 crude oil and gas, 1 refined fuels, 2 electricity) sets the wedge to
the value times the good's base cost in the country, the mean of its provinces' base prices by base income, or
multiplies the wedge in force (ADR 1013). No ceiling
on the overdraft before system 237 (ADR 0872); households save part of it (econ SPEC, Final demand; ADR 1097). Public capital (ADRs 0977 to 0979): `A = A_cal
k^P173`, `k` the stock over the path it would have had at the run's opening infrastructure share, from 1 by
`k' = k + (P217 / 12)(x - k)` each month, `x` the share (category 5) over that share. The stock's 2000 level and a
constant efficiency (P174) cancel in `k`; an edit from a zero share is refused. r minus g is
not reported yet (#2059).

**Government purchases (ADRs 1014 to 1018; `fiscal::Purchases`).** `section.fiscal` hands each government the
purchases its pops made for it. Let `F_k` be the final demand pop k pays for in the first tick, `g_c` the government
share and `S_c` a month's spending on health, education, defence and general services. The government takes the
part `theta_c = min(1, S_c / (g_c F_c))` of its share over and spends the part `phi_c = min(1, g_c F_c / S_c)` of `S_c` on
goods, both held. A pop with money m then buys `(1 - theta_c) g_cg`, `s_cg` and `h_c` of `m / (1 - theta_c g_c)`. At 232
`R_c' = R_c - paid + phi_c S_c` is set aside in the account and pops are paid the spending less `phi_c S_c`; at the next E3 `R_c` is
split over the provinces by `theta_c g_c F_i / N_i(0)` times their people now, and there over the goods by `g_cg` at the price index
(`demand::fixed_shares`), consumed on arrival. A standing `final_demand` purchase shares what markets leave unspent in proportion. The first `R_c`
moves from the pops to the account at the opening, by `F_k`. The energy wedge on what a government buys is booked in its receipts and moves no
money. The same holds for
infrastructure spending and the investment share `s_c` (ADR 1017), each with its own `theta`, `phi` and `R`; the pops' shares are then over
`1 - theta_c g_c - theta^I_c s_c`. With capital on, every pipeline of the country keeps `1 - theta^I_c` of its order, work in progress, capital and
reference capital, and the order rule of its references (ADR 1018; `Capital::hand_over`). Off, and in a world built by `with_fiscal`, ADR 0361 holds. Tests:
`world/tests/rfc0587.rs`, `a_government_buying_fuel_taxes_itself_without_moving_money`.

**Fiscal start (ADRs 0883 to 0891, 0974 to 0976; `crates/ceteris-econ/src/fiscal_start.rs`).** `section.fiscal` reads the three tables above, is refused by name
without them, goes on after every other section (one switched on later is refused), and reads the run's
tick-0 bases B from the first tick of a copy of the world with every rate at zero, then of one with the royalties
set (ADR 0975) (wage bill for income and payroll, pop spending for VAT and excises, the profit
pool for corporate tax, sales of the extractive goods for royalties), with `R* = revenue x GDP / 12` per tick and
compliance 1 (P216). VAT and corporate tax with a published statutory rate take it as tau and
`kappa = R* / (tau (1 - informality) B)`, the VAT's on its rated part, `kappa = (R* - U*) / (t
(1 - informality) B)` at the statutory rate `t` with `U* = unrated_revenue x GDP / 12`, its tau then `R* / (kappa (1 -
informality) B)` and `R* - U* <= 0` taking the effective path with the rate logged (ADR 0905); the country's `kappa_adm` is its own VAT kappa so
inverted with `R* > 0`, else its donor's among
countries with their own (P2's rule on `econ_countries.region` and the run's own base GDP per person; ADR 0974), never a donated value nor its corporate kappa, which serves that tax alone (ADR 1318); every other instrument takes
`kappa_adm` and `tau = R* / (kappa (1 - informality) B)`; tariffs and royalties kappa 1,
informality 0, the tariff revenue being the TARIFF receipts; seigniorage tau 0. 
`section.energy_policy` opens the same system with system 233's wedges on refined fuels and takes its place:
a country's wedge and its base are `max(fuels, 0) x GDP / 12`, at most the excises' `R*`, over the units of
the fuel good bought in the first tick, `fuels` from `econ_energy_wedges` (a negative ratio, fuel sold below its
untaxed price, is logged and starts at 0), and excise `R*` is net of it (ADRs 0999, 1000, 1003). A kappa above 1 is
set to 1 with an effective tau. Where tau would be above 1, `R*` is held to what tau = P366 collects and the rest joins
`other_revenue`, except royalties, which refuse the section naming the country (ADR 1320; `a_tax_above_its_base_is_held_and_named`);
both are in the section log (ADR 0884). Zero denominators (ADR 0894): an inverted
instrument with `R* = 0` (royalties with `R* = B = 0` included) takes tau 0 and kappa `kappa_adm`
(royalties 1; 1 where no country can donate), logging a published rate left unused; with `R* > 0`
a published rate of 0 takes the effective path; with `R* > 0` and `(1 - informality) B = 0` all of `R*`
joins `other_revenue` (ADR 1320), and for royalties the section refuses; a `kappa_adm` needed elsewhere with no donor
refuses it. Each inverted instrument then meets its 2000 revenue exactly, but for the part held back; tariffs collect the
run's receipts, which the table's `revenue` checks with the gap logged, and seigniorage is 0 (ADR
0870). The opening debt is `debt x GDP` (ADR 0869). `n_c = (inflation + g) / 12 - ln(w_c)`, from the row of the country's currency in `econ_monetary` and `w_c` the month's growth of output by its workforce with population on (ADR 1011) and by the world's growth with `section.growth` on (ADR 1229), is what prices and output would add to nominal GDP where the run holds them still; savers put that much of their interest back into new debt (ADR 1096; `world/tests/rfc0622.rs`). Without the table it is 0. Each country's `spending_share[k]` is its
`spending` over total revenue (the eight instruments, less what fuel wedges take, plus `other_revenue`), eight categories
(ADRs 0887, 0888), and its interest rate per tick `r_c = (1 + r)^(1/12) - 1` (ADR 0889); both are per
country. With monetary policy on, each month before interest is charged `r_c += (1 - (1 - P236)^(1/12)) (max(r_c0 + (i_c - i_c0 + q_c) / 12, 0) - r_c)`,
`q_c` the premium of Sovereign debt below,
`i_c` the annual policy rate and `r_c0`, `i_c0` the rates of the first such month (ADRs 1065 and 1066; `world/tests/rfc0609.rs`). P22 starts at zero with zero capacity spending (ADR 0890).
Spending is `S_c = s_c R_c max(1 - (P251 x_c + P252 (d_c - d_c0) + f_c) / (rho_c s_c), 0)`, `s_c` the sum of the shares, `R_c` the month's
revenue at the reference rates, `rho_c` the instruments' revenue over GDP in 2000, `x_c` the log of the country's output over its
potential (ADR 0686) and `d_c = D_c rho_c / (12 R_c)` its debt over GDP, `d_c0` that of the first month; every category takes the same
factor. With `section.state_cells` on, `s_c` and every `spending_share[k]` in it are times `1 + V_c / R_c`, `V_c` the month's DIVIDEND to the government, so that the government spends the same share of both (ADR 1216; `section_switches.rs`, `state_cells_switches_on`). P251 and P252 are those of high-income countries where GDP a head in 2000 reaches the floor of ADR 0700 (ADR 1085; `world/tests/rfc0617.rs`).
`f_c` starts at 0. Each month a mean of the deficit over GDP, interest at the whole rate included, closes a twelfth of its gap to the
month's; while that mean is above P285, `f_c` rises by `P286 / 12`, and while it is below 0, `f_c` falls by as much, to 0 at least (ADR 1171;
`world/tests/rfc0655.rs`).

**Asset-price clearing (9.9).** `w_{i,a} = exp(delta_{i,a}) / (1 + sum_b exp(delta_{i,b}))`,
`delta_{i,a} = gamma_i E_i[r_a] + beta_i' x_a + eta_{i,a}`; prices solve
`P_a Q_a = sum_i A_i w_{i,a}(P)` monthly. Damped Newton on log prices, block-sparse Jacobian,
fixed iteration count, fixed reduction order; each class's demand slopes down in its own price;
a residual counter per market records every tick the fixed count leaves error above tolerance.
Exchange rates clear here jointly (Gabaix and Maggiori 2015 as the special case, ADR 0228).
Housing is cleared per province outside the system against a slowly adjusting stock (9.10).

**P5a exchange rates (ADR 0228; ADRs 0403 to 0407, RFC 0366; off by default).** Until the
demand system clears rates in P5b, each floating currency follows ADR 0228: q_c is the financier
account's balance in c after the tick's payments, Q_c = q_c that balance in c's own units, never
at the last rate (RFC 0496, RFC 0498),
`e_c(t) = m_c(t-1) exp(g_c(t) - g*(t) - Gamma_c Q_c(t))` (e_c numeraire per unit of c, measured against the two price trends; `g_c = (P265 (s_c - v_c) + P264 v_c) / 12` what the stance of c's bank is expected to earn, `g*` the numeraire's; `s_c = i^_c - pi_c - r*_c + v_c` the stance, a year, at the rate the bank's rule asks for (ADR 1120), with `pi_c` inflation over twelve months as the bank's rule reads it and `r*_c` the rule's neutral rate, 0 without monetary policy, and `v_c` the part of it that is a surprise, ADR 0619's shock; ADRs 1100 and 1101, amending ADRs 0622, 0748 and 1059; tests `a_point_of_surprise_moves_the_currency_as_in_the_event_studies`, `the_stance_is_what_the_rule_adds_to_inflation_and_the_neutral_rate`), Gamma_c = P184 / Y_c(t), and
`m_c(t) = m_c(t-1) + (1 - 2^(-1/P272)) (e*_c(t) - m_c(t-1))`, the expectation of the rate at equal stances and a closed position, on its way to purchasing power `e*_c = (I_n(t) / I_n(0)) / (I_c(t) / I_c(0))`, I the area's price index of ADR 0484, n the numeraire's and 0 the month `section.fx` opens (ADR 1125; `fx.rs`; tests `a_dear_currency_is_expected_back_in_line_with_prices`, `a_currency_settles_when_trade_is_slow`); where the index is taken again over other members or prices, I(0) moves with it (`Currencies::retake_level`). Under `section.moving_parity` (RFC 0694, ADR 1257, off by default) purchasing power follows the real rate: each month I_c(0) is multiplied by `(e_c(t) / e*_c(t))^(1/P333)`, so `e*_c` stands for the average of c's past real rates in logs, of mean age P333 (tests `a_moving_parity_keeps_part_of_a_real_change`, `a_lasting_deficit_moves_a_moving_parity_on`). Under `section.fading_transfers` (RFC 0700, ADR 1271) each month's loss of transfers moves it too: with `x_c = L_c / (P341 T_c)`, L_c what the transfers of c's countries fall by this month and T_c half of what they sell to and buy from the countries of other currencies in it, I_c(0) is multiplied by `exp(x_n - x_c)` (`fx::follow_transfers`, test `parity_follows_the_transfers`). Where a bank can't defend its peg, m_c becomes the rate it held times `exp(-P344)`, and I_c(0) moves so that this is parity (RFC 0701, ADR 1273, test `a_peg_that_breaks_starts_its_float_cheaper`). While a currency falls freely (P325), or the numeraire does, `m_c` is first multiplied by `exp(pi_n - pi_c)`, the month's inflation of the two areas (ADR 1231, `fx::follow_prices`, test `a_currency_falls_with_its_prices_once_they_rise_fast`). Without monetary policy no bank holds prices and `m_c(t) = m_c(t-1) + (1 - 2^(-1/P185)) (e_c(t) - m_c(t-1))` (ADR 0405). e_c(0) = m_c(0) = 1. The financier's expected log excess return on holding c, `g_c - g* + ln(m_c / e_c)`, equals Gamma_c Q_c (RFCs 0496 and 0624, replacing the form of ADR 0622, which it equals to first order in Gamma_c Q_c at equal stances where i* = 0 and e_c(t-1) = e_c(0), with a difference of half its square: test `near_a_zero_position_the_rule_is_adr_0622s_to_first_order`). The rate is positive at every position (`a_surplus_position_past_the_old_pole_has_a_positive_rate`, `the_full_packs_position_past_the_old_pole_has_a_positive_rate`) and does not read its own last value (`the_rate_does_not_read_its_own_last_value`): ADR 0622's `1 / (1 + i* + Gamma_c q_c e_c(t-1))` had a pole at Gamma_c Q_c = -(1 + i*) and a position revalued at each new rate, which carried a held short position to the pole (#1188). A held position has a fixed premium, e_c / m_c = exp(-Gamma_c Q_c) at equal stances, so without monetary policy the rate moves at the constant rate (1 - 2^(-1/P185)) (exp(-Gamma_c Q_c) - 1) a month until trade closes the position (`a_held_surplus_position_has_a_fixed_premium_and_a_finite_rate`); with it the rate settles at that multiple of e*_c. System 231 stops the run only where the rate leaves f64, |Gamma_c Q_c| in the hundreds (`a_rate_outside_f64_is_refused`). Y_c(t) is the area's annual potential output at this tick's posted prices (RFC 0498, ADRs 0757 to 0759): 12 times the sum, over the enterprises of the countries the currency has this tick, of VA0 times the drift and capital factors of A times the posted price of the enterprise's output over the data state's price of it (ADR 0098), in c's units; Gamma_c Q_c is the position as a share of the area's nominal output. Invariants: at the data state Y_c(t) is the annual base value added Y_c(0), exactly on the fixture and within 1e-12 relative under country price levels (`at_the_data_state_the_scale_is_annual_base_value_added`); prices and the balance of c times k leave the rate within 1e-9 relative (`a_redenomination_leaves_the_premium_unchanged`); the same balance at twice the prices or twice the potential has half the premium, within 1e-9, and employment changes no bit of the rate (`own_inflation_shrinks_the_premium_of_a_fixed_balance`, `potential_growth_shrinks_the_premium_and_employment_does_not_enter`). Posted prices are set at T4 from last tick's rate, so the rate still does not read itself, and "held" above means at unchanged output prices: through them a deficit currency's premium shrinks as it depreciates and a surplus currency's grows as it appreciates, stable for |Gamma_c Q_c| times the pass-through of the rate into the area's output prices below 1 and not bounded in P5a (ADR 0760). A currency whose Y_c(t) is not finite and positive stops system 231 by name (`a_currency_without_nominal_output_is_refused`). The snapshot holds P184 and the decay, not Gamma_c (ADR 0761; `a_fifth_version_currencies_section_is_refused`). The gate of ADR 0407 is scored on the pre-registered ensemble of RFC 0378 (32 money-unit kicks; met only when every member meets it). It is a recorded no-go with this expectation, and a relative-purchasing-power anchor (ADR 0413) failed it too and was not adopted (`docs/research/p5-bop-gate-2026-11-28.md`); the closure stays off. Outcome (ADR 0414, RFC 0368): P5a keeps the E3 package, the layer and rule stay off by default as the P5b nesting reference, and the x10 index gap is recorded in `docs/calibration-tolerances.md`. The
numeraire is the currency of the largest base nominal GDP. Money is held per currency (ADR 0404):
one mint and one financier account per currency, cross-currency payments only through the
financier, conserved exactly per currency (test `bop_money_conserved_per_currency`). Under `section.own_rates` a pegged bank's
rate is P342 of its anchor's and `1 - P342` of its own, which moves to the rule it would float on at P269 (RFC 0701, ADR 1272, off by
default; its stance is measured from its own rule and neutral rate; `Policy::set_own_rates`, test `a_pegged_bank_sets_part_of_its_rate_itself`). Pegs trade
with the financier at parity from reserves until they break (ADR 0210); unions share one q.
Reserves are numeraire money in one ledger account per currency, endowed by the numeraire's
mint before the first tick (flow RESERVES); a peg's trade posts both legs, its currency from the
financier to its mint and that position's value, rounded to a minor unit, from its reserve
account to the numeraire's financier, and a defence the reserves do not cover sells what is left
and floats (RFC 0454, ADRs 0628 and 0629; test
`a_peg_trades_the_position_against_its_reserves_then_breaks`). A pack run endows every
bank but the numeraire's with its `reserves` of `econ_monetary` times `Y_c`, P280 of `Y_c` without a source, once `section.monetary`
and `section.fx` are both on (RFCs 0647 and 0651, ADRs 1146, 1147, 1157 and 1158, `fx::fund_reserves`; tests
`central_banks_start_with_reserves`, `a_central_bank_starts_with_its_own_reserves`,
`a_peg_holds_on_its_first_reserves`).
Under `section.lent_deficits` (RFC 0704, ADR 1277, off by default) the bank of a peg with parity `P_c` takes
`max(min(q_c, R_c / P_c - k_c Y_c), q_c - P347 Y_c)` of its currency from the financier each month and not all of its position `q_c`, with `R_c` its
reserves and `k_c` what they were over `P_c Y_c` when the section opened. A negative amount is the bank buying reserves. The peg still breaks
where the reserves don't cover the amount (`lent_deficits::taken`; tests `lenders_pay_for_what_the_reserves_do_not`,
`lenders_pay_for_the_deficits_of_a_peg`, `lenders_stop_when_a_country_owes_too_much`).
Each country's currency is its `econ_currencies` row on 2000-01-01 (ADRs 0525, 0526). A default run holds it for the run; with replay's policy family on, the loader emits each later entry into a currency another country already used as `Edit { kind: Policy, source: replay, target: currency_union.<country>.<host>, value: 1 }` at the row's `from`, treats a change of code by every user at once as a relabel with no event, and refuses any other change (ADRs 0670 to 0672; 14 entries and 25 relabels in today's table). At the entry tick every account of the country moves to the host's currency U at the model's cross rate e_X / e_U, each balance rounded to the nearest minor unit (ties to even) with the residual on U's mint; a currency left with no country hands its financier's balance and its reserve to U's and is retired, keeping its index with e and m frozen and no area (ADRs 0673, 0674). The country reads U's pi^e from that tick; the last index and the money anchor's I0 and M0 of U, and of X if X carries on, are re-taken on the new membership (ADR 0675). The host's rate rule is scaled from the entry tick by the union's output, its own plus the entrant's at the cross rate, since Y_c(t) is summed over the tick's members and the entrant's posted prices were restated (ADR 0759; within 1e-12 relative, `a_union_entry_scales_p184_by_the_unions_output`). A currency's bank is fixed when the layer opens and an entrant's bank leaves policy, X's largest remaining country taking X's bank if the entrant held it (ADRs 0676, 0965). Built by #952 (RFC 0472 build notes): the entrant's regime passes to its heir (X's next bank, or U's bank if X retires) when the heir anchored on it, other banks anchored on it re-point to the heir, and the entrant follows the root of U's bank's follower chain; the heir takes the entrant's neutral-rate filter with its regime; a retiring X's reserves go to U's financier when U is the numeraire; entries are ticked from the map's date, the pack's t0, not from the start-year label. The build refuses an entry that would leave the numeraire with no country. Before the re-take, the entry converts every level in the entrant's local unit at r = e_X / e_U: posted prices of its cells and buyer prices of its destinations, wages, pop income, enterprise sales and profit, the anchor chain's prices of its cells, the policy price levels, the fiscal instrument bases, the energy wedges, the consumption rule's carried balance and expected income, the investment rule's money sums and money tangents; f64 levels times r, integer amounts to the nearest minor unit (ties to even), the smoothed sourcing price, which is in the numeraire, unchanged (ADR 1117) and derived state recomputed; quantities, shares, rates and numeraire amounts are unchanged (ADR 0712). Static nominal references read at run time, today the enterprise loss cap, are read times the country's unit factor u_c, 1 when the layer opens and multiplied by r at each of its entries, carried in the snapshot; the inputs stay as loaded (ADR 0713). Built by #1302 (RFC 0482 build notes): the entrant's investment-rule sums convert with its other levels, gradient runs refuse the currency layer so no tangent converts, and the money anchor's good-level weights read origins in the numeraire (#1363). `section.currencies` builds the layer from that table and refuses naming it when absent; `section.fx` adds the rule with P184 and P185 and refuses unless currencies are on (ADR 0527). Y_c(0) is annual (12 x monthly value added). System 231 runs after 230; i_c = policy rate / 12, 0 without monetary policy. A policy-rate rise appreciates the currency on impact and, once the rate is back, the currency depreciates toward its expectation, reaching it only with no position, Γ_c Q_c = 0 (ADR 0228, ADR 0622; test `a_policy_rate_rise_moves_the_rate_along_the_differential`); under a persistent differential the anchoring expectation lags the rate, so the realised rate keeps rising, a forecast error of the heuristic that 12.2's switching addresses. Financier valuation gains stay on its account until P5b (shortcut, tracked by issue). Module
`crates/ceteris-econ/src/fx.rs` (ADR 0406); gate ADR 0407.

**Dropped zeros (9.2; ADR 1234, RFC 0686).** A currency whose price level is more than P326 = 100 times that of the month `section.fx` opened is
replaced between two months by one of which each unit is 1,000 old ones, and so is each currency pegged to it. The numeraire is not, nor is a currency
pegged to it. Every balance, price, wage, loan, book and index in it is divided by 1,000 and its rate `e` and expected rate `m` are multiplied by it
(`EconWorld::redenominate`, on `restate_local`); the changes of the balances are MONEY_SCALE flows of the next month. System 246, the last before the
assertions, logs it in the month before (`events::ZEROS_DROPPED`), and `EconWorld::first_to_drop_zeros` reads the log: the rate-rise test and the swings
report count such a run as stopped. Tests: `dropping_zeros_changes_nothing_real` and `money_fits_the_ledger_when_borders_get_much_dearer` (CI pack),
`a_currency_drops_zeros_when_its_prices_run_away`.

**Expectations (8.2, 12.2; ADRs 0019, 0484 to 0488; RFC 0398).** One expected inflation per
currency area a of the currencies layer (a country's own currency or its union's), updated
after T4: `pi^e_a <- pi^e_a + g_a (ln(I_a,t / I_a,t-1) - pi^e_a)`, I_a the 12.2 index over the
area's countries (what base consumption costs at buyer prices, ADR 1278, local goods at p_c, ADR 0284).
Price and wage rules in a country read its area's pi^e. The gain follows the area's coarse
Ilzetzki, Reinhart and Rogoff class at the tick (Regime): classes 3, 4 and 6 take g_f (P45,
0.013 a month, which others fitted to surveys of expected inflation with this rule, RFC 0671,
ADR 1207); classes 1 and 2 set
pi^e_a to the anchor area's pi^e (a basket or an anchor outside the model takes g_f); class 5
takes 0.17 a month, fitted with this rule to Hungary's prices and money of 1921 to 1925 (Moffatt
and Salies 2003; P324, ADR 1208). Under `section.anchored_expectations` (RFC 0707, ADR 1281, off by default) an area in no free fall updates to
`pi^e_a <- pi^e_a + g_a (P351 ln(I_a,t / I_a,t-1) - pi^e_a)`, since I_a is counted from the bank's target (test `people_expect_the_target_in_part`). A regime change switches the rule and keeps the current pi^e_a. With the currencies
layer off there is one area, the world, whose index weighs prices by spending, and the update is the P2 rule bit for bit. Built (#778;
`EconWorld::update_expectation`, `area_price_index`, `expected_inflation_at`): a hard peg or
follower whose anchor country is in another area takes that area's pi^e, through chains of pegs;
a peg on its own area or a cycle floats. A currency is in
class 5 while its prices are more than 40% (P325, ADR 1232) above those of a year ago, as its central bank reads them
(`EconWorld::falls_freely`), under `section.anchored_expectations` not counting the month in which they rose most (ADR 1282; test `a_step_is_no_free_fall`); without central banks every float takes P45. The pack has the classes of 2000 (ADR 0677). One
heuristic per expectation: Brock and Hommes (1997) switching (P19) is out of 1.0 unless an
ablation on the 15.7 scores shows a gain (ADR 0488). The survey check (ADR 0487): on 2011:Q1 to
2018:Q4, the Coibion and Gorodnichenko (2015) regression of the four-quarter ex-post error on
the quarterly revision, run on the surveys and on the model's US and euro-area pi^e of a K = 32
ensemble sampled quarterly; the model's pooled coefficient must lie in the survey
coefficient's 90% interval (Newey-West, four lags). Report-only until P9 (RFC 0314 D3). No new
system: the update stays where ADR 0019 put it. Built with P5a after the freeze (#629).

**Banks (9.11; ADRs 1019 to 1023, 1028, 1029, 1040 to 1043, 1045 to 1047, 1051 to 1053, 1061 to 1064, 1067, 1068, 1113, 1138; `banks.rs`, `systems/banking.rs`).** `section.banks` opens one ledger account per country, empty,
and a book per archetype a: term loans `L_a`, deposits `T_a`, equity `E_a`, with `account = sum_a (E_a + T_a - L_a)` exact. An overdraft `O` is
an enterprise's negative balance; archetypes share a country's loans, overdrafts and bad debt in fixed proportions. In E4, for a month:

1. Before payouts, enterprise e pays `(L_e + min(O_e, cap_e)) sum_a share_a max(l_a + q_a + i - i_0, 0) / 12`, `q_a` last month's premium, `i - i_0` the policy rate's change since the book's first month
   (0 with monetary policy off), `cap_e` its loss cap (P148).
2. After payouts, bad debt is `X = sum_e (x_e + y_e)`, `x_e = max(O_e - cap_e, 0)` and `y_e = L_e (P228 h_e + (1 - h_e) min(P230 k_e / 12, 1))` what is lost on the term loan, `h_e = x_e / (O_e + L_e)` the firms that the overdraft closes (ADR 1047) and `k_e` the closures of system 244 in the last quarter, 1 without it (ADRs 1051 and 1052). A write-off is split over the enterprises by `x_e + y_e`; the part on `y_e` lowers the loan and moves no money. Each bank sets aside its outlay, `T_a max(f_a + i - i_0, 0) / 12 + (L_a + O_a) k_a / 12`, writes off
   `R_a = min(X_a, (E_a - m W_a) / (1 - m))` with `W_a = L_a + O_a`, and `z_a = 1 - R_a / X_a` (0 without bad debt). Where that leaves bad debt and `z_a` was above 0 in each of the P227 months before, the government account pays the bank
   `m W_a + (1 - m) X_a - E_a` first, flow RESCUE, a capital transfer, and `R_a = X_a` (ADRs 1045, 1046; only with the fiscal system on).
3. Its dividend leaves `E_a + g (c_a W_a - E_a)` of its opening capital, `g = 1 - (1 - P218)^(1/12)`, `c_a` its 2000 ratio plus the buffer `beta` of `capital_buffer.<country>` (0 until set, ADR 1067), and never less than `m W_a`.
4. What a bank then lacks sets `q_a = P222 max(c_a - E_a / W_a, beta)` (ADRs 1028 and 1068). `sum_a share_a q_a` is added to P212's credit spread in the cost of capital (ADR 1029).
5. Dividends join the profit pool before corporate tax, outlays after it. ADR 0112's write-off against pops stays for countries without a book.
6. With capital on, at the end of system 234 (ADRs 1040 to 1042): `V_e` is the value of enterprise e's capital at its buyer prices, `lambda_e = L_e / V_e` of the first month, and e asks for or
   repays `g (exp(-P249 q) lambda_e V_e - L_e)`, `g = 1 - (1 - P225)^(1/12)` and `q = sum_a share_a q_a` (ADR 1082). `V_e` is taken here and in step 7 times `exp(-P267 (r - r_0))`, `r` the policy rate less a year's expected inflation, of which at most P327 = 15% or the country's trend counts (ADR 1235; test `inflation_past_the_line_makes_no_loan_cheaper`), and `r_0` that of the first month (ADR 1113). The target is held to a quarter of the largest payment the ledger takes. Archetype a lends the demand times its 2000 share, at most `E_a / m - W_a` after repayments, and enterprises get what is lent in proportion to what they
   asked. Deposits `T_a` move with the loans, then fall by the archetype's idle money `max(E_a + T_a - L_a, 0)` (ADR 1053). Pops pay in the net rise of the deposits, by money held, and get back a net fall, by population. With `section.payouts` on, what enterprise e did not pay out in E4 comes off what it asks for or adds to what it repays, up to `L_e` (ADR 1138). Flows LOAN and DEPOSIT, no row of the transactions-flow matrix.
7. Each month `min(max(-B_e, 0), I_e)` is investment not covered, `B_e` the balance before payouts and `I_e` the value of the work put in place. From the order rule's fifth refresh the quarter's sum over the
   quarter's work is taken off the next orders (ADR 1043). `S_e`, 0 at the start, is the credit withheld: with `F = L_e + S_e` before step 6, `S_e = max(F + max(g (lambda_e V_e - F), -F) - L_e, 0)` after it, and `D_e` its rise over the quarter.
   What comes off is the larger of the uncovered sum and `P250 D_e`, or `P250 D_e` alone, either sign, where nothing is uncovered; orders stay within 0 and twice the rule's (ADR 1083). With banks off the uncovered sum alone comes off (ADR 1141).

8. Runs, at the start of system 234. A bank with `(E_a - X_a + R_a) / (W_a - X_a) < (1 - P232) (c_a - beta)` after step 3 (`W_a` net of its write-offs) and `F_a = 0` is run when a uniform on stream (kind 0x5202, entity c), one for all banks of the country, is below `1 - (1 - P233)^(1/12)`; then
   `F_a = P234 T_a` and the event `(234, 1)` is logged, subject c, value a. `F_a` is the part of `T_a` that households hold on the central bank and it lends to the bank: rows LOANS and DEPOSITS of the central bank carry it and no account moves. While `F_a > 0`
   the bank lends nothing new in step 6 and takes back `min(L_a / P235, F_a)` a month from the enterprises of its country, by what they owe, paid out like any repayment; `F_a` falls by every fall of `T_a` (ADRs 1061 to 1064). Without capital on nothing repays it.

9. Missing capital, at the start of system 234 with the calls of step 8. Bank `a` also takes back `P289 max(p_a / P222 - b, 0) L_a / 12` a month, `p_a` its premium of step 4 and `b` the regulator's buffer, both together at most `L_a / P235`
   (ADR 1174; `world/tests/rfc0656.rs`).
10. Default of the government, in system 232 (RFC 0654). Before the other holders pay, each bank with `E_a > 0` pays `P175 h E_a` to the government under `GOV_DEBT`, out of
   its capital, all of a country's banks at most the whole loss; `h` is P287 below the income floor of ADR 0700 and P288 above it. The other holders pay the rest (ADRs 1172, 1173; `world/tests/rfc0656.rs`).

A scale of money, a union entry and a redenomination restate the book with the ledger, the rounding on the largest archetype. Tests: `world/tests/rfc0589.rs`,
`world/tests/rfc0591.rs`, `world/tests/rfc0597.rs`, `world/tests/rfc0599.rs`, `world/tests/rfc0600.rs`, `world/tests/rfc0603.rs`, `world/tests/rfc0608.rs`, `world/tests/rfc0610.rs`, `world/tests/rfc0615.rs`, `world/tests/rfc0628.rs`, `world/tests/rfc0642.rs`, `banks_switch_on`.

**Contagion (9.11, not built).** Up to five archetypes per state with risk-weighted capital,
leverage and liquidity ratios; lending tightens as buffers shrink and eligibility terms push
risky sales. Four channels resolved inside the monthly fixed-point loop: direct exposures, fire
sales on common holdings, funding runs (built: step 8 above), the sovereign-bank loop. Margin-constrained leverage per ADR 0233. Safety-net
levers per 9.11 and ADR 0229 state-triggered rules.

**Housing (9.10; ADRs 0040, 1069 to 1072; `housing.rs`, `systems/housing.rs`).** `section.housing` opens, over the order rule, for each province r a log price `q_r = 0`, its last change `d_r = 0` and homes `H_r = 1`,
all relative to the base, which the first month sets: real value added `Y_r`, people `N_r` and the real mortgage rate `i + q - pi`, the policy rate with the banks' premium less expected inflation, counted up to P327 as above (ADR 1235). Each month, system 236:

1. `f_r = P237 ln(y_r / n_r) - P238 ln(H_r / n_r) - P239 (rate - rate_0)`, `y_r` and `n_r` over the base, `y_r / n_r` at least 0.01. Of `ln(y_r / n_r)` the part that the growth sections have added, `g_c` in what it buys (ADR 1301), counts at `(1 + P238 P171) / (1 + P171) = 1.05` in place of P237, so homes keep their part of an income that grows for good (ADR 1302).
2. `d_r = P241 d_r + P242 (f_r - q_r)`, `H_r += P240 / 12 (exp(P171 q_r) - H_r)` at the price before the change, `q_r += d_r`. A province with no value added or people at the base, or no people now, keeps its price.
3. At system 243, for the enterprise of the good Services in r, the order for structures becomes `(1 - s_r) O + s_r O_0 exp(P171 q_r)` before what it could not pay for comes off, `O` the order rule's, `O_0` its reference and `s_r = min(P243 VA_c / sum O_0, 1)` over the country's Services.

**Mortgages (9.10, 9.11; ADRs 1073 to 1076; `banks.rs`, `systems/banking.rs`).** With `section.housing` and `section.banks` both on, `M_c` is the country's `mortgages` of `econ_banks` times its yearly base GDP, split over provinces with pops by base value added (`M_r`) and over archetypes by their loans (`M_a`), with deposits
and equity at `c_a / 2` against it; no balance moves. Everywhere in Banks `W_a = L_a + O_a + M_a / 2`, running costs count `M_a` whole, and a run takes P234 of `max(T_a - M_a, 0)`.

1. With the loan interest, province r owes `M_r sum_a share_a max(l_a + q_a + i - i_0, 0) / 12`; its pops pay it after payouts by income, flow INTEREST.
2. `u_r = min(P245 / 12 (1 - V_r / R_r)^+, 1) M_r` joins the month's bad debt `X`, whose weight is `k = 1 - U / (2 X)`, `U = sum_r u_r`: `R_a = min(X_a, (E_a - m W_a) / (1 - m k))`, and a rescue pays `m W_a + (1 - m k) X_a - E_a`. What is written off is split over provinces and enterprises by their bad debt.
3. In system 236, after prices move: `V_r = M_r0 v_r / v_r0` the debt that the homes of the base carry now, `v_r` the consumer price level times `exp(q_r)`, base the first month; `R_r += (1 - (1 - P246)^(1/12)) (V_r - R_r)`, `R_r = M_r0` at the start. The province asks for `(1 - (1 - P244)^(1/12)) (H_r V_r - M_r)`, or repays it by the money its pops hold.
4. Archetypes lend as in step 6 of Banks, at most `2 (E_a / m - W_a)`, and nothing while `F_a > 0`; loans go to the province's pops by income, flow LOAN, and count as receipts of the consumption rule. The pops of the country pay in the net rise by the money they hold, or get back a net fall by population, flow DEPOSIT, which moves the rule's carried balance.

5. `mortgage_limit.<country>` sets `D_c` in [0, 0.25] (0 until set; ADRs 1077 to 1079). What is lent anew is `n = 1 - P247 D_c` of the base's, and the loans in place are `s_c = b_c exp(h_c)` of it: `b_c += (1 - (1 - P246)^(1/12)) (n - b_c)`, 1 at the start, and `h_c += (1 - (1 - P273)^(1/12)) (-P268 (r_c - r_c0) - h_c)`, 0 at the start, `r_c` the real mortgage rate that prices read and `r_c0` its first month's (ADR 1126). In step 3 `R_r` moves toward `n V_r`, the
   gap closes toward `s_c H_r V_r`, `s_c` of the month before, and `M_r` moves with `s_c` on top. In Housing `f_r` falls by `P248 D_c`. Of what the rate moves, `M_r (exp(dh_c) - 1)`, the part `1 - P275` is a loan to buy a home or one not made: the consumption rule's carried balance takes it, by income, so it counts as neither receipts nor spending (ADR 1140).

6. With `section.lending_limits` on, before prices move: `x_t = (L_c + M_c) / (12 Y_c)`, `Y_c` the month's GDP, joins the country's last 48, and `g` is the mean of the last 12 less that of the first 12, 0 before there are 48. With one uniform `u` for the country and month on the stream `lending_limits::KIND`,
   `D_c` becomes `min(D_c + P300, 0.25)` where `u < 1 - exp(-P297 exp(P299 g) / 12)` and `max(D_c - P301, 0)` where `u >= exp(-P298 exp(-P299 g) / 12)`. A change is in the event log. A country whose `D_c` an edit has set, or that has one when the section goes on, keeps it. The records are in the snapshot, tag 0x3A6E_6F4C (ADRs 1182 to 1185; `lending_limits.rs`, `world/tests/rfc0660.rs`).

A limit on debt over income is not built. Tests: `housing.rs`, `world/tests/rfc0611.rs`, `world/tests/rfc0612.rs`, `world/tests/rfc0613.rs`, `world/tests/rfc0643.rs`.

**Sovereign debt (9.4; ADRs 0043 and 1165 to 1170).** The premium on new debt is `q_c = P21[k] (d_c - d_c0) + m_c`, `d_c` last
month's debt over GDP, `d_c0` that of the first month, `m_c` what lenders ask of everyone (Risk appetite) and `k` the country's
group: 0 below the high-income floor of ADR 0700; 1 a rich country that makes at most half of the GDP of 2000 of those with its
currency; 2 any other, for which `m_c` is 0. Each month, on one uniform draw a country (kind 0x5204), a country that lenders have
not left defaults with probability `1 - (1 - h_c)^(1/12)`, `h_c = P284 (P283[k] + P21[k] d_c + m_c)` within 0 and 1, 0 in group 2 and
where its debt has no holders. Its holders pay `P175 D_c`, at most what they hold, to the government under `GOV_DEBT`, before interest is
charged, and the event log takes the country and the part lost. Lenders are then away and come back each month with probability
`1 / (12 P176)`. While they are, every category of spending is scaled so that spending and interest come to at most the revenue. Not
built: creditor classes and their bargaining, the state's own choice to default. Tests:
`world/tests/rfc0654.rs`; `debt_report` runs it for decades on the CI pack.

**The IMF (9.4; ADRs 1179 to 1181; `fund.rs`).** A default of country c with no programme open starts one of `F = P294 D_c / d_c e_k`
numeraire, `D_c` its debt before the haircut and `k` its currency. It lends `F / P295` in each of P295 months; in the P296 after them,
with `n` left, it is paid `owed / n`. Interest is `owed R / 12`, `R` the policy rate of the numeraire's bank. A loan of `x` moves `x`
from the numeraire's financier to k's reserve account and `x / e_k` from k's mint to k's financier under `RESERVES`, then `x / e_k` from
there to the government under `LOAN`. What it pays goes back the same way, interest under `INTEREST`, and the bank sells reserves for
it as far as they reach. While lenders are away, `x / e_k` less what the government pays the Fund adds to the revenue that bounds its
spending. What it owes is part of `d_c`. In the sheets it is a loan of the rest of the world to the government, at the rate of
the day. Tests: `fund.rs`, `world/tests/rfc0659.rs`.

**Flows (9.5, 9.12; ADR 0168).** Gross flows emerge from portfolio rebalancing in the demand
system; global risk appetite is the state below; capital controls and sanctions are weights and
eligibility in the demand system. Services trade is a country-pair gravity kernel without routes
(PPML on BaTiS), tourism a logit over destinations buying the destination's local services.

**Risk appetite (9.12; ADRs 1090 to 1092).** With `section.risk_appetite` on, the world has one premium that lenders ask over the losses they expect, a yearly rate, 0 on average. The centre is the country with the largest value added at the base.

1. Each month, on the stream (kind 0x5203, entity 0): `h = P258 h + P259 z_1`, `u = P257 exp(h) z_2`, `m = P256 m + u`, both `z` standard normal, `h = m = 0` at the start. The event `(238, 1)` is logged, subject the centre, value `u`.
2. In country c the premium is `m + P260 s + q`: `s` the policy shock in force at the centre and `q`, 0 at the centre itself, the premium its banks asked last month for want of capital (ADR 1028).
3. It is added to P212's credit spread in the cost of capital (7.4), to the mortgage rate (9.10) and to the `q` of the banks' step 6, so that enterprises aim for less debt.

Tests: `risk.rs`, `world/tests/rfc0620.rs`.

**Investment and entry (7.4; ADRs 0202, 0204).** Specified in `specs/econ/SPEC.md`; this SPEC
owns the cash-call and credit side: orders with a schedule draw finance over the stages, and the
zombie share `z_b` comes from the bank capital gap (zero when banks are off).

**Price rule (ADR 0090, RFC 0286).** Specified in `specs/econ/SPEC.md` and `specs/trade/SPEC.md`;
this SPEC's only dependency is that Branch E re-blesses before any finance branch does.

**HANK reference (ADR 0025).** Sequence-space Jacobian reference in `ceteris-reference`;
gate item 3 compares impulse responses given matched intertemporal MPCs (P37). It is an
oracle, not a system: no ID, no RNG, never in a run's hash.

- Household block (Auclert, Bardoczy, Rognlie and Straub 2021): one liquid asset, budget
  `c + a' = (1 + r_t) a + Z_t e`, `a' >= a_min`, CRRA with EIS `eis`, income state `e` on a
  Rouwenhorst chain with mean 1 under its stationary law. Policies by the endogenous grid
  method from `V_a = (1 + r) c^(-1/eis)`; asset grid double-exponential between `a_min` and
  `a_max`; distribution by the lottery (Young 2010) on the asset grid, then the income chain.
  Outputs `C = sum D c` and `A = sum D a'`.
- Jacobians by the fake-news algorithm from central differences of one backward step (step
  `h = 1e-6`; was 1e-4 before the first run, which missed the brute-force check by crossing the
  kinks of the step, ADR 0420); `J[t][s] = J[t-1][s-1] + F[t][s]`.
- General equilibrium: `dU = -H_U^{-1} H_Z dZ` over stacked paths of length `T`, by dense LU
  with partial pivoting.
- Published checks and tolerances, fixed before the first run (2026-11-30):

| Check | Statement | Tolerance |
|---|---|---|
| Brute force | fake-news `J` of `C`, `A` to `r`, `Z` equals the central-difference Jacobian (step 1e-6, ADR 0420) of the full nonlinear transition, `T = 40`, seven income states | max abs 1e-6 |
| Budget | `sum_t q_t dC_t + q_(T-1) dA_(T-1) = sum_t q_t dZ_t`, `q_t = (1 + r)^-t`, every column (the finite-`T` form of `q'M = q'`, Auclert, Rognlie and Straub 2024) | max abs 1e-8 |
| RA iMPCs | one income state and `beta (1 + r) = 1`: `M[t][s] = (1 - beta) beta^s` (Auclert, Rognlie and Straub 2024) | max abs 1e-8 |
| Gali | that household at zero assets, `C = Y`, NKPC `pi_t = kappa Y_t + beta pi_(t+1)`, Taylor rule `i_t = phi_pi pi_t + phi_y Y_t + v_t`, Fisher `1 + r_t = exp(i_(t-1) - pi_t)`, AR(1) `v`: `Y_t = -(1 - beta rho) Lambda v_t`, `pi_t = -kappa Lambda v_t`, `Lambda = 1 / ((1 - beta rho)(sigma (1 - rho) + phi_y) + kappa (phi_pi - rho))`, `sigma = 1/eis` (Gali 2015, ch. 3), first 40 periods at `T = 300` | max abs 1e-8 |

  Gate item 3 compares the small test world with a set of reference households
  (`ceteris_calibrate::household_reference`): two kinds that differ in patience, fitted to the
  iMPC targets of ADR 0707 and the money of RFC 0634, over two spreads of income and two
  elasticities (ADR 1128). After a one-off transfer to all, at clearing prices (ADR 1135), the
  extra income with the households' own expectations is positive each year and largest within a
  year of the reference's (ADR 1129). With foresight, added up over 1, 2, 3 and 5 years, it lies
  within a tenth of what the households' rule gives alone, where what is spent this month is
  income next month; the reference is reported beside it (ADR 1136). The rule spends 46 to 82%
  of a lasting rise in the year it starts (Blundell, Pistaferri and Preston 2008: 64%, standard
  error 9). After a rate rise signs and timing are read alone (ADR 1134). Per-state calibration (income
  process, P35, fiscal rule, openness) is not built.

## System order

System IDs 230 to 249 are money's block (econ 201 to 210, pop 220 to 229); 243 is the next free
after 242. An ID is part of every RNG stream address and a hash domain: once a system runs under
an ID it keeps it (ADR 0383).
Schedule order is the order of the `schedule()` list, not ID order. Cadence is monthly unless
noted; finance runs after the real economy of the tick (E4) and population, and before the next tick's E1.

| System ID | Name | Cadence | Reads | Writes | Position |
|---|---|---|---|---|---|
| 230 | policy and regimes | monthly | pi, y, reserves, r* | policy rate, regime | after 228 |
| 231 | exchange-rate rule (`fx`, ADRs 0228, 0669, RFC 0496; the r* filter (B3) runs inside 230) | monthly | policy rates and regimes of 230, financier balances, reserves, anchoring expectation | e_c, m_c, a peg's reserve transfers | after 230 |
| 232 | fiscal collection and spending | monthly | Base (wages, employment, pop spending), kappa, rules, the government account's balance (debt) | government ledger account, pop accounts, kappa, K_g (corporate tax: E4 writes the profit pools and the government account); with population's education progression on, the tick's education spending and students added to its drivers (`specs/pop/SPEC.md` A3, #1647) | after 230 |
| 233 | energy policy (C3, ADR 0278) | monthly | units bought (T2b orders, E2 draws, T3 local purchases), wedges | government account, pop and enterprise accounts | after 232 |
| 234 | investment (D1, capital pipeline; draws the stages' goods from the enterprise's stock, ADR 0615) | monthly | orders, enterprise goods | pipeline, K | after 233 |
| 243 | investment order (the 7.4 order rule's refresh, RFC 0477; ADR 0790) | quarterly (`tick % 3 == 2`) | the quarter's sums of 234, area expected inflation | orders for the next three ticks, the rule's expectations and references | after 236 |
| 235 | contagion (the books themselves are stepped inside E4, ADR 1019) | monthly, inside 242's loop | B, P | bank books, runs | with 242 |
| 236 | housing (prices and homes, then mortgages) | monthly | real value added and people by province, policy rate, banks' premium, expected inflation | house prices, homes; 243 reads the homes started | right after 234 |
| 237 | sovereign debt | monthly | fiscal, spreads | debt, default, restructuring | after 242 |
| 238 | risk appetite; the flows of 9.5 when built | monthly | the centre's policy surprise and its banks' premium of last month | risk state | right after 230 |
| 239 | services trade | monthly | incomes | traded services | after 238 |
| 240 | SFC assert (not built: the ledger view's checks run in tests, `p5_sfc.rs`, `sfc_ci.rs`) | monthly | all | | last |
| 241 | investment financing | monthly | orders, credit | pipeline, loans | after 234 |
| 242 | demand-system clearing | monthly | holdings, eta, expectations | P, Q, FX | after 241 |

RNG: only risk-appetite innovations, run thresholds and hazards; each draws from the stream of
its system ID and logs to the event log, with the thinning primitive of P3 so branches share
events of untouched hazards. All reductions use `fixed_sum`.

## Invariants

| Invariant | Statement | Tolerance | Checked where |
|---|---|---|---|
| SFC matrices close | `B` and `T` sum to zero across rows and columns | exact | tests until 240 is built; `matrices_sum_to_zero_across_rows_and_columns_every_tick` |
| Claims aggregate | agent claims equal sector matrices | exact | `agent_claims_aggregate_to_sector_matrices_exactly` |
| Who-to-whom | row and column sums equal positions | exact | `who_to_whom_row_and_column_sums_equal_positions` |
| Goods and money close | with work in progress, claims and reserves | exact | `goods_and_money_close_with_work_in_progress` |
| Government account | only fiscal flows (with `GOV_DEBT`, and `MONEY_SCALE` at a `money_scale` edit, ADR 0909) move it; minus its balance is the debt | exact | `EconWorld::end_tick` (`budget`); `end_tick_catches_planted_accounting_violations` |
| Government budget | per country and tick, the account's change equals its TAX and DIVIDEND receipts less its GOV_TRANSFER, GOV_INTEREST, ONE_OFF and FINAL_DEMAND payments (its own purchases included, ADR 1014), plus its MONEY_SCALE posting, and its TAX at E4 and 232 equals the kernel's revenue (ADRs 0873, 0909, 0910) | exact | `EconWorld::end_tick`; `government_budget_equals_its_ledger_postings_every_tick` |
| Spending closes the primary balance | per country, `econ_spending`'s eight categories sum to total revenue (the eight instruments' `revenue` plus `other_revenue`) less `primary_balance`, in the full pack and for the CI fixture's rest of world; at section load the spending shares sum to one less the primary balance over total revenue (ADRs 0887, 0888) | 1e-12 absolute (shares of GDP and of revenue), fixed in advance | `spending_categories_sum_to_revenue_less_primary_balance` (pack build), `spending_shares_sum_to_one_less_the_primary_balance_ratio` (section load) |
| Debt holders' account | only `GOV_DEBT` and `MONEY_SCALE` move it; with fiscal on it holds the opening debt with every `money_scale` factor since applied in order, each rounded half to even, less what each default took (ADR 1169), every tick (ADRs 0873, 0909) | exact | `EconWorld::end_tick`; `the_debt_holders_keep_the_debt_a_run_opens_with` |
| Current and financial account | close each tick | exact | `current_account_and_financial_account_close_each_tick` |
| Bank books | each country's bank account equals its book's equity plus deposits less term loans, and its enterprises' term loans sum to the book's | exact | `EconWorld::end_tick` (`banks`); `bank_balance_sheets_close_every_tick` |
| Switch-off equals status quo | each mechanism's switch off reproduces the golden hash | bit | `<mechanism>_off_equals_status_quo`, one per mechanism |
| Thread-count independence | state and journal hashes equal at 1, 3 and all threads | bit | `tests/golden.rs` |
| Clearing residual | residual counter zero above tolerance in the gate runs | per Branch K | 234 counters |
| x10 border shock | 1,200 ticks frictionless, no violation, mean abs change of ln p over the last 50 ticks, weighted by the value supplied | 0.0042 | `border_report` (ADRs 1131 and 1132) |
| P5a policy shock | rate shock moves credit, output, inflation, exchange rate with plausible signs and lags | signs and timing as RFC 0451 pre-registers (ADRs 0619 to 0621) on the five sections of ADR 0769 (`section.monetary`, `section.currencies`, `section.fx`, `section.capital`, `section.investment_rule`), `section.local_refill` (ADR 1087), `section.full_cost` (ADR 1107) and `section.consumption` (ADR 1123), with trade slow at a half-life of 30.6 months (S12, ADR 1124): shock P209 and P210, windows over 48 months, 90% CRN intervals over 32 members. At P5b with `section.banks` and `section.housing` too, credit being enterprises' loans and overdrafts and households' mortgages (ADRs 0774, 1118) | `policy_rate_shock_has_plausible_signs_and_lags` |
| Shared currency's bank | the largest country's bank sets a shared currency's rate wherever it sits in the list, on the area's prices and output; a shock on it moves every other currency in the first month and one on a follower is refused | sign, exact | `a_shared_currency_follows_its_largest_country_and_the_areas_data` (ADRs 0965, 0966) |
| P5b HANK | after a payment to all, what the model's own households give by their rule alone, whose share of a lasting rise is the survey's; after a rate rise, the reference's signs and timing | a tenth; two standard errors; signs (ADRs 1134 to 1136) | `the_economy_answers_a_payment_as_its_own_households_do`, `households_spend_of_a_lasting_rise_what_the_survey_found`, `policy_shock_ci` |
| Spreads | respond to debt and stress | sign | `spreads_respond_to_debt_and_stress` |
| One area nests P2 | with one currency area (the layer off, or one currency for every country), the area's expectation equals the world-wide rule and the run equals the world without the layer | bit | `one_currency_area_expectation_equals_the_p2_rule` |
| Areas separate | an area's pi^e moves only with its own index, and a peg's equals its anchor's | exact | `area_expectations_follow_their_own_index_and_pegs_their_anchor` |
| Survey check | model CG coefficient inside the survey's 90% interval, 2011 to 2018 | report-only until P9 | `expectations_pass_the_coibion_gorodnichenko_check` (ADR 0487) |
| Entry conserves money | every currency's accounts sum to zero at and after a union entry | exact | `union_entry_conserves_money_per_currency` (ADR 0674) |
| Entry moves nothing real | at r = 2 and 1/2 every converted f64 level is r times its value before the entry (a bank's remembered levels keep their ratio to what it observes, within 1e-12, ADR 0966), integer amounts exact at 2 and within half a minor unit at 1/2, the smoothed sourcing price unchanged and what the origin shares read of it times r (ADR 1117), and quantities, shares and amounts held in the numeraire unchanged (a retiring currency's reserves move whole to U's account, ADR 0674), also for an entrant whose old currency carries on | bitwise | `union_entry_at_a_cross_rate_converts_the_entrant` (ADR 0715, #1302) |
| Redenomination is neutral | the fixture with its entrant redenominated by 2 at tick 0 and its rate at 1/2, rates held, against the unconverted fixture, both entering the host's union at tick 24 (cross rate 1/2 and unit rates): every country's quantities and numeraire values over ticks 1 to 48 | 1e-4 relative, fixed in advance | `redenomination_is_neutral_across_an_entry` (ADR 0715, #1302) |
| Entry moves nothing real at unit rates | with every rate at 1, the expectation gain at 0 and the money anchor and monetary policy off, an entry leaves output, sales, prices and wages as the run without it | bit | `union_entry_at_unit_rates_moves_nothing_real` (ADRs 0673, 0675) |
| Replay off holds the 2000 map | with S07 off no entry is applied and the goldens hold | bit | `tests/golden.rs`; `replay_off_applies_no_union_entry` (ADR 0670) |
| Entry snapshots replay | a snapshot taken after an entry restores and replays the later hashes | exact | `union_entry_snapshot_replays` (ADR 0674) |
| Table split | the loader reads 14 entries and 25 relabels from today's table and refuses an exit or split row | exact | `currency_table_splits_entries_from_relabels` (ADR 0671) |
| HLW replication | fed the pinned workbook's full input series, from the first quarter HLW's programs read (which gives each sample's first observation its lags), with the full-sample run's parameters and HLW's initial state and covariance, the filter's one-sided r*, g and output gap equal the workbook's at every quarter from each sample's start to 2019Q4, US, Canada and euro area | 0.01 percentage point, fixed in advance | `hlw_replicates_the_pinned_workbook` (ADRs 0880, 0882, #1314) |
| HLW origin replication | fed each origin's cut input series with its `hlw_Y.toml` parameters and HLW's initial state and covariance, the filter's one-sided r*, g and output gap equal that origin run's at every quarter from each sample's start to Y-1 Q3, US, Canada and euro area; each origin's r*0 is reported beside the real-time workbook's estimate of the same quarter where one exists, and the US r*0 beside Cho and Williams' (2025) synthetic real-time estimate for Y-1 Q3, report-only (ADR 0906); a cut sample the programs cannot estimate stops that origin's build, with no fallback to the full sample | 0.01 percentage point, fixed in advance | `hlw_replicates_each_origin_run` (ADRs 0901, 0906, #1659) |
| HLW band | started from a run's 1999Q4 state and covariance (ADRs 0878, 0900) with the 2000 origin's parameters (ADR 0901) and fed the workbook's input series for 2000Q1 to 2019Q4 at the annual cadence, every pre-origin value (1999's output, real rates and inflation in the lags, and the 1999 inflation in the four-quarter averages of 2000Q1 to 2000Q3) from the same series, each year-end r* within one sample-average S.E. of the workbook's one-sided r* | 1.140, 1.603 and 2.739 pp (HLW 2023 Table 1), fixed in advance | `hlw_annual_update_stays_within_the_bands` (ADRs 0176, 0880, 0882) |
| HLW cadence | the rule's intercept r* changes only at the annual update, at no other tick; with the filter frozen the state and journal hashes equal the goldens | bit-exact | `hlw_intercept_moves_only_at_the_annual_update`, `frozen_filter_leaves_hashes_unchanged`, `tests/golden.rs` (ADRs 0176, 0880) |
| Regime switches logged | with the hazards on, one event per regime change, at its tick, country and class; the log survives a snapshot and replays | exact | `regime_switches_are_logged_one_event_each` (ADR 0787) |
| No hazards, no events | hazards at zero log nothing and restore refuses the snapshot without its log; hazards off, or every section off, write no log section and keep the goldens | bit | `no_hazards_log_no_events`, `tests/golden.rs` (ADR 0788) |

Tolerances marked "per Branch H" and "per Branch K" are fixed in writing before the first run;
none changes after seeing results without an RFC (development laws).

## Parameters

| ID | Name | Prior / value | Class |
|---|---|---|---|
| P35 | Taylor-rule coefficients; intercept is the 2000 initial r* | Inflation above 1, output positive | literature, calibrated |
| P45 | Expectation gain by regime class (ADR 0485): g_f for floats; P324 for class 5 (ADRs 1208, 1232) | 0.013 per month, range 0.005 to 0.030 | literature (RFC 0671) |
| P37 | Consumption rule: impact propensity a1, wealth correction lambda, expected-income speed g, target balance ratio w* | spec/17 | a1, lambda calibrated to intertemporal MPCs; g literature; w* data |
| P10 | Depreciation by asset class (range widened to 1 to 35%, ADR 0204) | PWT rates | data |
| P50, P52 | sigma_g by theta class (range 2 to 11, ADR 0202); entry cost f_e | Zipf 1.05; OECD SDBS, Eurostat SBS | literature, data |
| P03a, P03b, P177, P178 | kappa_r, kappa2, kappa_m, kappa_b (ADRs 0090, 0338) | 0.25 traded and 0.05 local (trade SPEC), set in region, 0.2, 0.3 (derived) | free, calibrated |
| P171, P240, P243 | Elasticity of home building to prices; homes completed a year over all homes; home building over GDP | 0.9, 0.0143, 0.048 (ADRs 1071 and 1072) | literature |
| P237 to P239 | House price: elasticities to income and homes a head; fall per unit of the real mortgage rate | 1.6, 1.1, 2.3 (ADR 1069) | literature |
| P241, P242 | House price: part of a month's change that carries on; part of the gap that closes in a month | 0.985, 0.0016 (ADR 1070) | literature |
| P244 to P246 | Mortgages: gap closed in a year; lost in a year per unit of negative equity; made anew in a year | 0.066, 0.178, 0.35 (ADRs 1074, 1076) | literature, data |
| P247, P248 | Mortgage limit: fall of a new mortgage and of what people would pay per point | 1.33, 0.9 (ADRs 1078, 1079) | literature |
| P173, P174, P217 | Public capital elasticity 0.106; efficiency, constant; yearly speed 0.07 | ADRs 0042, 0977 to 0979 | literature, data, literature |
| P218, P222 | Yearly share of the gap to its capital target a bank closes; loan premium per unit of the gap | 0.345 (ADR 1022); 0.161 (ADR 1028) | literature |
| P249, P250 | Fall of an enterprise's debt target per unit of its banks' premium; investment given up per unit of credit withheld | 15 (ADR 1082); 0.33 (ADR 1083) | literature |
| P267 | Fall of an enterprise's debt target per unit of the real policy rate | 2.8 (ADR 1113) | literature |
| P269 | Part of its distance from the rule that a bank's rate keeps a quarter | 0.81 (ADR 1120) | literature |
| P268 | Fall of what households owe on homes in the end per unit of the real mortgage rate | 18 (ADR 1126) | literature |
| P327 | Yearly inflation up to which it lowers the real rate that borrowers see | 15% (ADR 1235) | literature |
| P275 | Part of what the rate moves of net new mortgages that is spent | 0.35 (ADR 1140) | literature |
| P273 | Share of the way there in a year | 0.12 (ADR 1126) | literature |
| P22 | Fiscal capacity depreciation and build rate, with capacity spending | Start 0, 0 and 0 (ADR 0890; shortcut, #546) | free, calibrated in P9 |
| P216 | Compliance | 1, a normalisation (ADR 0890) | numerical |
| P366 | What a tax takes of its base at the start where the whole base would not pay it | 0.78 (ADR 1320) | literature |
| P21, P283, P284 | Spread per unit of debt by group; spread without debt; defaults per unit of spread | 9.4 (ADRs 1165 to 1168) | literature |
| P285, P286 | Deficit above which a government closes it; how fast | 9.6 (ADR 1171) | literature |
| P289 | Share of its loans that a bank does not renew a year per unit of capital ratio it lacks | 9.11 (ADR 1174) | literature |
| P287, P288 | Bonds of its government per unit of a bank's capital, by group | 9.11 (ADR 1172) | literature |
| P175, P176 | Part of the debt lost in a default; mean years until lenders return | 9.4 (ADRs 1169, 1170) | literature |
| delta, eta_e | Firm death rate; entry response (ADR 0202) | BDS, DynEmp; 2008-10 start-up response | data, calibrated |
| Services kernel, 2 | Services elasticity, border friction (ADR 0168) | PPML on BaTiS | estimated |
| Finance free set | Run thresholds, fire-sale impact, diagnostic weight, risk-appetite process (9.14) | spec/17 | free |

**Finance budget.** At most 12 of the 60 free behavioural parameters are finance (9.14; ADR
0233 spent the last of them). Every row above states in its accepting PR which of the
twelve it spends; any that does not fit is a post-1.0 item, not an exception. Demand elasticities
are literature-anchored and latent demand and initial balance sheets are data-determined.

## Equilibrium nesting

With every finance switch off, the economy equals the P4 status quo and every golden holds. With
the neutral-rate filter frozen, hashes are unchanged; with P173 zero, public capital drops out;
with non-binding caps and zero investors, housing equals the status quo; with `z_b = 0` there are
no zombies; with instant orders the investment rule equals the instant rule bit for bit; with
perfect foresight in place of heuristics and frictions off, small-shock responses lie within
tolerance of the sequence-space HANK reference (ADR 0025). With QE and reserve demand off, the
demand system collapses to Koijen and Yogo (2019, 2020).

## Test plan

- Unit: one test per equation above, named as in `specs/p5/PLAN.md` (Branches A to J).
- Property: every invariant above over 100 simulated years at 1, 3 and all threads, including the
  coupling-register check (ADR 0080) over declared read and write sets (19.4).
- Golden: finance-on 120-tick scenario with its hash file under `tests/golden/`; one golden move
  per branch, each a reviewed commit that says re-bless and why; Branch E first.
- Gates: P5a and P5b recorded in `tests/perf/p5a-gate.md` and `tests/perf/p5b-gate.md`.
- Expectations (ADRs 0484 to 0488): the two invariant tests above on the CI pack with the
  currencies layer on and off; the gain fit is a calibration tool run owner-side on the survey
  files, its output and the survey-check report recorded in `docs/calibration-tolerances.md`.
- Union entries (ADRs 0670 to 0676): the five invariant tests above on the fixture with four
  currencies and on the CI pack's table.
- Validation (reported, asserted at P9): the 9.14 targets and 9.13 crisis frequencies against
  Laeven and Valencia (2018, 2026; `ceteris_calibrate::crises`, `crisis_report.rs`, ADRs 1080 and 1081), Claessens, Kose and Terrones's (2011) cycles of credit and house prices (`ceteris_calibrate::cycles`, the same report, ADR 1084), Cruces and Trebesch haircuts, PWT investment paths, HLW estimates.
- Benchmarks: tick cost of each system against 19.2 before each branch merges; the 19.2 finance
  budget is unmeasured today and is measured at Branch A.
- Data: JST Macrohistory is priors-only and never bundled; BIS, IMF, ECB commercial terms and
  the holdings series that ship in the paid build are open (below, issue #231).

## Open questions

- Holdings series in the paid build (plan O3): research pack only until the NC audit (#231).
- Build order inside P5a (plan O2): default balance sheets first, Branch E before any re-bless.
- Whether the 19.2 finance budget fits next to the 45-goods tick (about 200 ms against 160 ms
  budget in the last measurement); unmeasured, so Branch A reports it first.
- The system ID block 230 to 249 is confirmed against the registry (ADR 0383).
