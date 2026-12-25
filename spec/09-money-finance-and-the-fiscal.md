## 9. Money, Finance and the Fiscal State

The financial system is a stock-flow-consistent network of balance sheets in which central banks set policy, commercial banks create money by lending, asset prices move with expectations, and crises propagate through bank, housing and sovereign exposures.

### 9.1 Sectoral balance sheets

Each economy has households, non-financial enterprises, banks, government, central bank and the rest of the world (all other states, endogenous). The balance-sheet and transactions-flow matrices of Godley and Lavoie (2007) are computed every tick and must sum to zero across rows and columns. Agent-level claims (loans, mortgages, bonds, deposits, equity, reserves) aggregate exactly to the sector matrices, the standard SFC-ABM construction (Caverzasi and Godin 2015). The matrices are derived each tick from the ledger and its journal, one pair per state in its currency's units: the currency's mint is the state's central bank and every other account of the currency the rest of the world; each journal flow has one row, owners' loss cover past an enterprise's cap a capital transfer, and a peg's absorption a purchase of reserves (ADRs 0623 to 0626). A central bank's reserves are numeraire money in its currency's reserve account on the ledger: its state's reserves row values them at the exchange rate, a peg's trade is the acquisition and every other change a revaluation (RFC 0454, ADRs 0628 to 0630). With `section.banks` on, each state's bank account is the banks' column, term loans and the deposits that fund them are their own rows, and an overdraft stays in the currency row (ADR 1019). Initial balance sheets come from national financial accounts where available and are imputed elsewhere. Until these balance sheets exist (P5), profits are owned nationally and paid by wealth: each country's pool goes to its pops by the 2000 shares of net personal wealth of its bottom 50%, middle 40% and top 10%, income and wealth perfectly rank-correlated over the mixture of the pops' income distributions at base incomes, fixed at load (ADR 0308). The shares come from a lognormal wealth distribution whose log variance is the income Gini's plus one constant fitted to the US Distributional Financial Accounts of 2000 (ADR 0311; P161); WID, which states no licence, is only a research check (ADR 0312). A foreign-owned share of mining, oil and gas and manufacturing profits, the OECD Analytical AMNE 2000 foreign share of value added capped at 0.8, is paid to the parent countries' pools by AAMNE parent weights (ADR 0309) through one world dividend account in the same tick, as income (ADR 0310).

### 9.2 Monetary and exchange-rate regimes

| Regime | Examples in 2000 | Policy rule |
| --- | --- | --- |
| Floating, inflation targeting | United States, United Kingdom, Brazil | Taylor-type rule on inflation and output gap, effective lower bound, asset purchases when at the bound |
| Managed float / crawling peg | China, many emerging markets | Exchange-rate band defended with reserves and capital controls |
| Hard peg / currency board | Hong Kong, Gulf states | The anchor's rate; reserves defend the peg and constrain it (ADR 1060) |
| Monetary union | Euro area, CFA franc zones | One central bank for many states, no national devaluation |
| Dollarization | Ecuador, Panama | No independent monetary policy |

The model's prices are measured against a trend at each country's inflation target, so constant prices are inflation at the target and an economy at rest keeps its neutral rate (ADRs 0243, 1058). Regimes are initialized from the de facto classification of Ilzetzki, Reinhart and Rogoff and change through transition hazards on inflation, reserve cover and recent peg breaks; entering or leaving a monetary union stays at t0 until 2.0 (ADR 0242). Floating exchange rates are cleared in one place, the global demand system of 9.9: current-account and income flows enter it as net currency demand absorbed by financiers with limited risk-bearing capacity (Gabaix and Maggiori 2015 is that special case), and central banks intervene from reserves as one more investor class.

In P5a floating rates follow Gabaix and Maggiori (2015) with one class of financiers (ADR 0228), built per currency with an anchoring expectation (ADRs 0403 to 0407, money SPEC) and the financier's premium on its log return (RFC 0496), on its position as a share of the area's current nominal potential output (RFC 0498); the demand system of 9.9 replaces it in P5b.

### 9.3 Banks and asset markets

Banks hold reserves, loans, mortgages, bonds and interbank claims against deposits, wholesale funding and equity. Lending creates deposits up to capital (Basel-style) and liquidity constraints; loan rates are the policy rate plus a risk premium from borrower leverage. Bank runs follow a threshold rule on the bank's capital (ADR 1061), to be softened by deposit insurance; contagion runs through interbank exposures (Gai-Kapadia). Housing and equity prices are formed by agents valuing expected rents and earnings with heuristic expectations (Section 12), so leveraged housing booms and busts, the core of 2008, can emerge.

### 9.4 Sovereign debt, default and the IMF

States issue bonds in local or foreign currency. Spreads use a reduced-form default-risk function inspired by Eaton-Gersovitz and Arellano (2008):

```latex
s_{j,t} = f\left( \frac{\text{debt}}{\text{revenue}}, \; \text{deficit}, \; \text{foreign-currency share}, \; \text{reserves}, \; \text{institutions}, \; \text{default history}, \; \text{lender of last resort} \right)
```

Membership in a monetary union without a lender of last resort raises spreads under stress, the mechanism of the euro crisis. Default is a strategic choice of the state AI; consequences are market exclusion, restructuring with haircuts, and financial-sector losses wherever the bonds are held. The IMF is a stylized agent that lends with conditionality (fiscal targets) to states that request it.

Pricing and default are tied: the default probability that prices sovereign debt in 9.10 is the hazard implied by the state AI's own default rule, evaluated on the same state variables (Eaton-Gersovitz consistency), so spreads and realized defaults cannot drift apart. The function above is the prior for that rule, not a second pricing mechanism. Its coefficients are estimated outside the simulation: a logit of default onsets for the fiscal, currency, reserve, institution and history terms, and a spread regression of euro members against stand-alone countries for the union term, with the spread the expected loss at the registered haircut (ADR 0490).

### 9.5 Capital flows and reserves

Savers and banks allocate across domestic and foreign assets through the demand system of Section 9.9, with home bias; central banks accumulate reserves in safe assets, which creates the demand for dollar and euro bonds. Until that layer lands, reserves are numeraire money only, the dollar's 71 percent share of allocated reserves in 1999 (IMF COFER; RFC 0454, ADR 0628). Sudden stops occur when risk appetite drops and foreign holders sell. Targets: current-account and net foreign-asset paths, and capital-flow reversals in 2008 and 2013.

Until this finance module exists (P5), the observed imbalances are exogenous transfers (ADR 0100): each country receives D_c each month from one world transfer account, its current-account deficit as a share of its own GDP times its national income of the previous month, less its income share of the world discrepancy (ADR 0315); the transfers net to zero every tick, in the integer ledger. The shares are the 2000 ones (default) or the observed path 2000 to 2024, fading to zero with a 10-year half-life after it (lab profile); a current account WDI does not report is 0 and flagged, and the world discrepancy is spread pro rata to income (ADRs 0319, 0300, 0315). Households receive D_c in proportion to income and spend it with their income through the three final demanders (ADRs 0320, 0303). With r_g gone, calibration balances each good's world sales and spending by a biproportional rescale of each country's traded final demand, rows its traded absorption at income + D_c, columns the good's world sales less its intermediate use; output and value added stay at the data (ADR 0318; the fixture's value added is scaled by its former r_g so that it is balanced at D_c = 0, ADR 0299).

### 9.6 Fiscal state

Revenue instruments: personal income tax, payroll and social contributions, VAT and sales taxes, corporate tax, tariffs, excises (fuel, tobacco, carbon), resource royalties and state-enterprise profits, seigniorage. Collected revenue is

```latex
R_{j,i} = \tau_{j,i} \times \text{Base}_{j,i} \times \kappa_{j,i} \times \text{compliance}_{j}
```

where kappa is fiscal capacity per instrument (income tax needs administration and formal employment; tariffs and royalties need little), built by investment and depreciating slowly, following Besley and Persson (2009). Informality shrinks the base. Spending: pensions, health, education, social transfers, defence, infrastructure, energy subsidies, general services (public administration, public order, recreation and culture), interest. Initial tax rates, revenue and spending come from international government revenue and finance statistics (ADRs 0883 to 0889). Deficits are financed by borrowing or monetary financing; budgets are set by the state AI under institutional rules (Section 10).

Each country's government holds one wide account on the money ledger, open in every world and untouched while the fiscal system is off (ADR 0359). Taxes, spending and interest post under their own journal Flows, one per row of the transactions-flow matrix (ADR 0360). With `section.fiscal` on, each government buys the ADR 0099 government share of final demand itself, from its account under the Flow `FINAL_DEMAND`, and its pops keep their other shares over the money left to them (ADR 1014). The purchases are a held part of its spending on health, education, defence and general services, the part that meets the first month's government share, at most all of it; infrastructure spending buys the goods of the investment share by the same rules (ADR 1017); the rest of its spending is paid to pops as transfers by population (ADR 1015). System 232 sets a month's purchases aside in the account for the next E3, and what short markets leave unspent stays set aside (ADR 1016). A world given a government without the section keeps the government share in pop spending and pays all spending to pops (ADR 0361). A further government purchase is the Policy edit `final_demand.<country>.<good>`: model money per month, standing until set again, split over the country's provinces by population and bought at E3 through the sourcing of the ADR 0099 share, paid from the account under a Flow of its own, `FINAL_DEMAND`, in the government-consumption row; it needs the fiscal system (ADR 0910). Taxes are collected once per tick after E4: income and payroll from pops on their wage income and VAT from pops on their spending, each split exactly by largest remainder, and corporate tax from the national profit pool at E4 before it pays out (ADR 0362). The deficit is borrowing: the government account may go negative, its balance equal to minus the debt; monetary financing waits for the central bank balance sheet (ADR 0363). The account is the debt's only record: interest is charged on minus its balance, less what is set aside for purchases (ADR 1016), and only fiscal flows move it (RFC 0454, ADR 0627), save the god-mode edit `money_scale.<country>`, which multiplies every money balance of the country's currency, the account and the debt holders' account included, with the mint taking the difference under `MONEY_SCALE`, so the debt scales with the money (ADR 0909). A one-off transfer, the Policy edit `one_off.<country>`, pays an amount per person from the account at the edit's tick, split over the country's pops by population as spending is, parts adding up to the total, under a Flow of its own, `ONE_OFF`, in the transfers row; it needs the fiscal system (ADR 0710).

The account is the general government's treasury single account, a claim on its currency's central bank; subnational accounts wait for Section 10 budgets and a separate debt account for bonds as a ledger instrument (ADR 0868). The 2000 debt opens as its overdraft against one inert debt holders' account per country, opened in every world after the government accounts and read as households, under the Flow `GOV_DEBT`, which has no row of the transactions-flow matrix; P5b turns that balance into bond holdings by holder class (ADR 0869). No revenue is taken by population: tariffs are the tariff and export-tax receipts (GFSM 1151 and 1152; ADR 0908), which with the fiscal system on move from the rebate account to the government account at E4 before the rebate pays out; excises other than the energy wedges come from pops by spending; resource royalties are ad valorem on the tick's sales of mining enterprises (ISIC section B), taken at E4 before their payout; state-enterprise profits arrive only as state-cell dividends; seigniorage is zero until the central bank has income (ADR 0870). Interest is charged on minus the balance at the start of the tick, and the account moves at E3 (one-offs), E4 (state-cell dividends, royalties, tariffs, corporate tax), system 232 (taxes, transfers, interest) and system 233 (wedges), each in ID order (ADR 0871). Nothing limits the overdraft before the sovereign-debt system of 9.4 (ADR 0872). At every tick the account's change equals its fiscal receipts less its payments, its taxes equal the fiscal kernel's revenue, and only `GOV_DEBT` moves a holders' account, all exact (ADR 0873); the payments include `FINAL_DEMAND` purchases (ADR 0910), and a `money_scale` edit's `MONEY_SCALE` posting is the one other term on either account (ADR 0909). `GOV_DEBT` and the holders' accounts change every world's ledger layout once (ADR 0874).

The pack's fiscal tables hold data only, amounts as shares of GDP and rates annual: `econ_revenue` by country and instrument (2000 revenue, the published statutory rate, informality), `econ_fiscal` by country (gross debt at the end of 1999, the 2000 primary balance, revenue outside the eight instruments, the interest rate) and `econ_spending` by country and category; section load converts them with the run's own GDP (ADR 0883). tau is the statutory rate where one is published, the VAT standard rate and the corporate rate, and kappa starts as the collection efficiency that meets the 2000 revenue of each instrument it is inverted for exactly on the run's tick-0 base; instruments without a published rate take the country's own VAT efficiency, else its own corporate one, else a donor's own, with an effective tau; the VAT-and-sales instrument holds the general taxes on goods and services (VAT, single-stage sales taxes and turnover taxes), its kappa inverted on the VAT part at the VAT rate and the sales and turnover taxes added to tau as an effective rate on the same base (ADRs 0904, 0905); tariffs and royalties start at full capacity and no informality; the excise instrument's revenue is net of the energy wedges' (ADR 0884). Two instruments are not met exactly: tariffs collect the run's tariff receipts, which the table's tariff revenue checks with the gap logged, and seigniorage is zero (ADR 0870). `econ_energy_wedges` gives each country's fuel taxes less fuel subsidies in 2000: pump prices less VAT less the untaxed price, times the litres used (ADR 0999). The energy wedges start from it, at most the excise revenue (ADR 1003), and are part of the base prices, so only a change from them moves choices (ADR 1001); fuel sold below its untaxed price starts at a wedge of zero, since no account of 2000 shows the gap (ADR 1000). An instrument with no 2000 receipts starts at tau 0, and receipts on a zero formal base refuse the section, naming the term (ADR 0894). Informality is the 2000 shadow economy's share of official GDP from Schneider, Buehn and Montenegro (2010), a donor's where missing (ADR 0902). Revenue comes from OECD Global Revenue Statistics, else from WDI's government finance series split by the pack's donor rule (same World Bank region, closest log GDP per person), else from the donor; royalties outside the regional editions' non-tax tables from general government rent revenue (D.45) in Eurostat's and the OECD's government accounts before the donor (ADR 0903); the corporate rate from OECD Corporate Tax Statistics and the VAT rate in force on 1 January 2000 from the OECD's and the European Commission's lists (ADRs 0886, 0981); total revenue is general government's (ADR 0982). Each series is read for the origin year, else the latest of the five years before it, never a later one (ADRs 0812, 0892); a fiscal-year reporter's values are put on calendar years first, the fiscal years overlapping a calendar year weighted by their months in it and a dated stock such as the end-1999 debt interpolated between the fiscal-year-end stocks either side, from a table of each source's fiscal years and labels, as weighted ratios to GDP (ADRs 0907, 0980). Spending has eight categories mapped from COFOG; energy subsidies are system 233's wedges and take no share, and interest is paid on the debt, not from a share (ADR 0887). Primary spending is total revenue less the 2000 primary balance, split by COFOG where published and otherwise by health and education series and the Global Military Spending Dataset's defence burden (ADR 0984) with the rest in a donor's proportions; each country's spending share is the category over total revenue (ADR 0888). Each country holds its own interest rate, gross interest, general government's own where COFOG gives it (ADR 0985), over the end-1999 gross debt, compounded to the tick (ADR 0889), a donor's where that debt is zero or missing (ADR 0894). With monetary policy on, new debt pays that rate plus the change of the country's policy rate since the start, and the rate on the whole debt closes P236 of its gap to it a year (ADRs 1065 and 1066); a premium for default risk (9.4) waits for its estimate. Compliance is 1, a normalisation (P216), and capacity holds its 2000 value until P22 is fitted (ADR 0890).

### 9.7 Financial markets: design stance

Asset prices are set once a month by clearing the portfolio demands of heterogeneous, constrained investor classes against the stock of every instrument in the balance sheets of 9.1; there are no order books, named firms or daily markets (consistent with 15.7). Fidelity comes from three sources: an exact who-to-whom map of claims, demand curves estimated from holdings data, and balance-sheet constraints that turn price falls into forced sales. Sections 9.8 to 9.14 refine 9.3 to 9.5.

Within a tick, clearing and constraints iterate to a fixed point: prices clear demands, losses hit capital and margins, constrained holders sell, and prices clear again. The loop runs a fixed number of rounds in a fixed order, so it obeys the determinism rules of 4.5. This inner loop, not a daily time step, carries fire sales, runs and sudden stops.

&#91;embedded content: one month of financial clearing · 6 steps, 1 feedback loop\]

Prices clear, losses hit balance sheets, and binding constraints force sales that re-enter the demand system; only when no constraint binds does policy act and the month close.

### 9.8 Instruments and holders

Each state carries about ten instrument classes, each split by currency of denomination, held by about ten investor classes at home and abroad. Every asset is someone's liability, so the who-to-whom matrix sums to zero each tick (a V0 invariant).

| Instrument | Issuer | Main holders | Initial stocks from |
| --- | --- | --- | --- |
| Currency, bank reserves | Central bank | Households, banks | Central bank balance sheets, IMF IFS |
| Deposits | Banks | Households, enterprises, government | National financial accounts (OECD, ECB, Fed Z.1) |
| Loans, mortgages | Households, enterprises | Banks, nonbank lenders | BIS credit to the non-financial sector |
| Sovereign bills and bonds (local and foreign currency, by maturity bucket) | Governments | Domestic banks, central banks, pensions and insurers, funds, foreign reserve managers | BIS debt securities; IMF sovereign investor base (Arslanalp and Tsuda) |
| Corporate and bank bonds | Enterprises, banks | Insurers, pensions, funds, foreign investors | BIS debt securities |
| Equity (listed and unlisted) | Enterprises, banks | Households, funds, pensions, foreign investors | Financial accounts, market capitalization series |
| Official FX reserves | Reserve-currency sovereigns and banks | Central banks | IMF IFS, currency shares from IMF COFER |
| Cross-border claims by currency | All sectors | Banks, portfolio investors, direct investors | BIS locational and consolidated banking statistics, IMF CPIS and CDIS, Lane and Milesi-Ferretti (2018) |
| Housing (real asset) | Not a claim | Owner-occupiers, landlords | Residential property price series, WID wealth shares |

Investor classes per state: households (by pop wealth bracket, portfolio shares from household finance surveys), enterprises, banks (archetypes in 9.11), insurers and pension funds, investment funds, leveraged funds, central bank and reserve manager, government and sovereign wealth fund. Foreign investors are the same classes of other states. Derivatives are not instruments; FX swaps enter only as short-term dollar funding of non-US banks, and credit derivatives are omitted.

### 9.9 Price formation: a global demand system

Prices clear a characteristics-based demand system (Koijen and Yogo 2019), extended to many currencies as in Koijen and Yogo (2020), so exchange rates and asset prices clear jointly. Investor class i with assets A puts portfolio weight w on asset a:

```latex
w_{i,a,t} = \frac{\exp(\delta_{i,a,t})}{1 + \sum_{b \in \mathcal{A}_i} \exp(\delta_{i,b,t})}, \qquad \delta_{i,a,t} = \gamma_i \, \mathbb{E}_{i,t}\left[ r_{a,t+1} \right] + \beta_i' x_{a,t} + \eta_{i,a}
```

The 1 in the denominator is the outside asset (deposits or cash). Characteristics x are currency, home or foreign issuer, default probability, duration, liquidity and mandate eligibility; an ineligible asset (a junk bond for a constrained insurer) gets zero weight. Expected returns come from the asset blocks of 9.10 and the expectations of 9.13. Each month, prices P solve:

```latex
P_{a,t} \, Q_{a,t} = \sum_i A_{i,t} \, w_{i,a,t}(P_t) \quad \text{for every asset } a
```

- **Inelastic markets.** Demand elasticities follow the inelastic markets hypothesis (Gabaix and Koijen 2021): a dollar of flow into equity moves market value by several dollars. Flows from QE, reserve managers, pension rebalancing or fire sales therefore move prices realistically.
- **Exact initialization.** The latent demand term eta is backed out so that 2000 holdings are reproduced exactly, as in Koijen and Yogo; it is data-determined, not a free parameter.
- **QE and reserve demand for free.** Central-bank purchases and reserve accumulation are just another investor's demand, so their price effects need no special mechanism; euro-area QE estimates (Koijen, Koulischer, Nguyen and Yogo 2021) are a validation target.
- **Solver.** Damped Newton on log prices with a block-sparse Jacobian (home bias keeps most weights within a state), a fixed iteration count and fixed reduction order. Each investor class's demand is restricted to slope downward in the asset's own price, as Koijen and Yogo impose, since extrapolative expectations (9.13) could otherwise make it slope upward and leave clearing without a unique solution. A residual counter per market, like the clip-binding counters, records every tick where the fixed iteration count leaves clearing error above tolerance. Cost scales with roughly 2,000 assets and 2,000 investor classes worldwide, small next to trade clearing (8.3).

### 9.10 Asset-class blocks

Each asset class supplies the demand system with a fundamental anchor and a premium driver, so prices stay tied to the simulated real economy while flows and constraints move them around that anchor.

| Asset | Fundamental anchor | Premium or spread driver | References |
| --- | --- | --- | --- |
| Sovereign yields, local currency | Expected policy-rate path from the rules of 9.2 | Term premium from duration supply against price-insensitive holders | Vayanos and Vila (2021) |
| Sovereign spreads | Default probability from 9.4 (debt to revenue, r minus g, foreign-currency share, reserves) | Liquidity; redenomination risk in unions; self-fulfilling rollover runs when refinancing needs are high | Calvo (1988); De Grauwe and Ji (2013); Lorenzoni and Werning (2019) |
| Equity, per state and sector group | Dividends from simulated operating surplus by sector (Section 7) | Discount rate that rises as intermediary capital falls | He, Kelly and Manela (2017) |
| Corporate and bank credit | Merton default probability from sector leverage and earnings volatility | Excess bond premium tied to intermediary capital | Merton (1974); Gilchrist and Zakrajsek (2012) |
| Housing, per province | Rents from province income and population; user cost | Credit limits (LTV, DTI), mortgage rates; supply elasticity from land and terrain (5.1) | Mian and Sufi (2009); Saiz (2010) |
| Exchange rates | Cleared jointly in 9.9; pegs and bands defended per 9.2 | Limited risk-bearing capacity of financiers; dollar convenience yield | Gabaix and Maggiori (2015); Jiang, Krishnamurthy and Lustig (2021) |
| Commodities | Physical balance and competitive storage (15.7) | Small financial-investor demand | Deaton and Laroque (1992) |

Housing is the one market priced outside the demand system, and mortgages link it back to bank balance sheets.

With `section.housing` on, over the order rule of 7.4, each province has a house price relative to consumer prices and to the base. What its people would pay rises with real income a head at P237, falls with homes a head at P238 and by P239 per unit of the real mortgage rate (ADR 1069). The price carries P241 of a month's change into the next and closes P242 of the gap to what people would pay, so it overshoots as prices do in the data (ADR 1070). Building relative to the base is the price to the power P171, and the homes follow at P240 a year (ADR 1071). Of the structures that the enterprises of the good Services order, the part that is homes, P243 of GDP at the base, follows the building of homes in place of the order rule (ADR 1072). With `section.banks` on too, households owe their country's mortgages of 2000, which its banks hold at a weight of 50% (ADR 1073). A province's households close P244 a year of the gap between what they owe and what its homes carry at their value now (ADR 1074). The country's households fund what the mortgages grow by, borrowers spend a loan as they spend income, and interest comes out of the province's income (ADR 1075). Banks lose P245 a year of the mortgages per unit that homes are worth less than when the loans were made, and P246 of the loans are made anew each year; the losses join the bad loans of 9.11 (ADR 1076). A scenario can take points off what may be lent on a home with `mortgage_limit.<country>` (ADR 1077): a new mortgage is then P247 smaller a point (ADR 1078), and people would pay P248 less a point (ADR 1079).

### 9.11 Banks, contagion and the safety net

Each state has up to five bank archetypes rather than named banks: a global systemic bank (holding the cross-border book), a domestic universal bank, regional savings and cooperative banks (weighted by province), a state-owned bank, and nonbank lenders. Balance sheets come from financial accounts and BIS banking statistics.

The first build (P5 Branch F, F1) creates all five archetypes per state, off by default (ADR 0367). Initial balance sheets come from national financial accounts and BIS banking statistics only; a state without them has banks off and no zombie share (ADR 0369). The bank capital gap `z_b` of 7.4 is the share of loans to insolvent borrowers that a bank rolls over because recognizing the loss would breach its capital minimum (ADR 0368).

With `section.banks` on, inside E4, enterprises first pay a month's interest on their term loans and overdrafts at the archetypes' 2000 loan rates, moved one for one with the policy rate since the opening (ADR 1020). Once they have paid out, each bank writes off the overdrafts beyond their loss cap (P148) as far as its capital allows, `R = min(X, (E - m W) / (1 - m))`, and rolls the rest over, so `z_b = 1 - R / X`; `m` is the 8% of the 1988 Basel Accord and `W` the loans at a 100% weight (ADR 1021), mortgages at 50% (ADR 1073). The firms that a write-off closes held the same part of the enterprise's term loan; the bank loses P228 of that part with it, inside `X` and `R`, and the buyers of their assets take over the rest (ADR 1047). In ordinary times it loses P230 of its term loans a year (ADR 1051), scaled with `section.entry_exit` on by the firms that closed in the last quarter over those that close at the base (ADR 1052), inside `X` and `R` too. It then pays its owners what leaves its capital closing P218 of the yearly gap to its 2000 ratio (ADR 1022). A bank below its target adds P222 times the gap to its loan rate the next month (ADR 1028); a buffer that a scenario sets raises the target and keeps that premium up at P222 times the buffer (ADRs 1067 and 1068), and the premium enters the cost of capital of 7.4 (ADR 1029). Funding and running costs reach households through the profit pool. Books open from the pack's `econ_banks` (ADR 1023) and move no money (ADR 1019). With `section.capital` on too, term loans follow the value of the enterprises' capital: each closes P225 of the yearly gap between its loan and its leverage of the first month times that value (ADR 1040). The country's households deposit what the loans grow by, so lending moves money and makes none (ADR 1041), and banks pay deposits back with money they hold beyond their loans, such as dividends kept back after a loss (ADR 1053). New loans stop where a bank's capital would fall below `m` (ADR 1042). An enterprise still overdrawn after its month has not paid for its investment, and its next quarter's orders fall by the part it did not pay for (ADR 1043). With `section.fiscal` on too, a bank that has rolled loans over for P227 months in a row gets from its government the least capital that lets it write them all off and stay at `m` (ADR 1045), a capital transfer that adds to the government's debt (ADR 1046). Depositors may run on banks whose capital ratio, net of the bad loans they have rolled over, is P232 below its target (ADR 1061): with chance P233 a year they run on all of a country's weak banks at once (ADR 1062), take out P234 of the deposits and hold the central bank's money instead, which the central bank lends to the banks (ADR 1063). Until its loans have shrunk by as much, a bank makes no new loan and renews none that matures, one part in P235 a month (ADR 1064). Sound banks are not run.

- **Constraints.** Risk-weighted capital, leverage and liquidity coverage ratios. As buffers shrink, lending tightens and the bank's eligibility terms in 9.9 push it to sell risky assets.
- **Funding.** Insured and uninsured deposits, wholesale funding, and short-term dollar funding of non-US banks through FX swaps (McGuire and von Peter 2009; Ivashina, Scharfstein and Stein 2015), the channel of the 2008 dollar shortage.

Contagion runs through four channels, all resolved inside the monthly fixed-point loop of 9.7:

1. Direct exposures on the interbank and cross-border network (Gai and Kapadia 2010, as in 9.3).
2. Fire sales on common holdings (Greenwood, Landier and Thesmar 2015).
3. Funding runs: depositors and wholesale funders withdraw past a threshold on the bank's capital (Baron, Verner and Xiong 2021; ADR 1061), with seeded noise keyed by the rules of 14.4 so ensembles show run probabilities, not certainties.
4. The sovereign-bank loop: home-biased holdings of own-government debt tie bank capital to sovereign spreads and bailouts to public debt (Brunnermeier et al. 2016; Farhi and Tirole 2018).

Safety-net levers in the state and central-bank action space: lender-of-last-resort lending against haircut collateral, deposit insurance limits, guarantees, recapitalization, bail-in or resolution, asset purchases, swap lines, and macroprudential tools (countercyclical capital buffer, LTV and DTI caps). Their costs feed the fiscal state (9.6) and spreads (9.4). These levers make the scenarios 'Lehman rescued' and 'the euro without a lender of last resort' plain decision overrides (14.2). Levers without a 0210 rule hold their t0 values and move through tightening and loosening hazards driven by simulated crises and the credit gap (ADR 0242).

### 9.12 Global financial cycle, the dollar and capital controls

One global risk-appetite state, an analogue of the VIX, correlates every market, so stress spreads across borders the way the global financial cycle does (Rey 2013; Miranda-Agrippino and Rey 2020).

- **Risk appetite.** Its innovations follow a stochastic-volatility process with fat tails, drawn from the run's random streams like weather and written to its event log (ADR 0241). Its level responds endogenously to US monetary policy and to intermediary losses, and it scales the return sensitivity of every investor class in 9.9. Crises themselves stay endogenous (13.6).
- **Dollar centrality.** Dollar invoicing, dollar debt of emerging-market sovereigns and firms, and reserve-manager demand for Treasuries give the dollar a convenience yield, so it appreciates in stress. Fed swap lines are a lever that relieves dollar funding of foreign banks.
- **Capital flows.** Gross flows emerge from portfolio rebalancing in 9.9; nothing is scripted. Sudden stops (Calvo 1998) and flow surges and retrenchments (Forbes and Warnock 2012) are validation targets, not mechanisms.
- **Capital controls and sanctions.** Controls are taxes or caps on foreign classes' weights in a state's assets, initialized from the capital-control measures of Fernandez et al. (2016). Sanctions, reserve freezes and payment-system exclusion (11.8) set eligibility to zero.
- **Pegs under attack.** A peg is defended with reserves (9.2). As reserves fall relative to short-term external debt, investor demand for the currency weakens and the state AI weighs abandoning the peg; the Argentine and Turkish crises of 2001 are test cases.

### 9.13 Expectations and endogenous crises

Financial expectations reuse the heuristic switching of 12.2, with one addition: a diagnostic rule that over-weights recent good news (Bordalo, Gennaioli and Shleifer 2018), which lets credit booms build and reverse without scripted shocks. Weights are disciplined by survey data: return expectations that extrapolate past returns (Greenwood and Shleifer 2014), plus SPF and Michigan inflation expectations.

No crisis is scripted. Each type below emerges from the mechanisms above and is scored as a frequency across ensembles, never as a date.

| Crisis type | Built-in trigger | Propagation | Validation cases, 2000-2022 |
| --- | --- | --- | --- |
| Banking | Capital depletion after rapid credit growth (Schularick and Taylor 2012) | Runs, fire sales, credit crunch | United States, United Kingdom, Ireland, Iceland 2008; Cyprus 2013 |
| Sovereign debt | Spread spiral when rollover needs are high and no lender of last resort stands behind the debt | Bank losses through the sovereign-bank loop; austerity through 9.6 | Argentina 2001; Greece 2010-2012; Lebanon 2020; Sri Lanka 2022 |
| Currency | Reserves low against short-term external debt; dollar-debt mismatch | Depreciation raises the burden of dollar debt | Turkey 2001 and 2018; Russia 2014; Argentina 2018 |
| Sudden stop | Drop in global risk appetite; foreign investor classes exit | Credit crunch, current-account reversal | Emerging markets 2008-09; taper tantrum 2013 |
| Housing bust | Leveraged price boom with extrapolative expectations | Mortgage defaults; consumption falls through household balance sheets | United States 2006-2009; Spain and Ireland 2008 |

Crisis frequencies and types by region are scored against the systemic banking crisis database of Laeven and Valencia (2018, 2026), counted by its own marks (ADR 1080) over twenty years without a scenario (ADR 1081).

### 9.14 Calibration, validation and build order

Finance gets at most 12 of the 60 free behavioural parameters (Section 17): run thresholds, fire-sale impact, the diagnostic weight and the risk-appetite process. Demand elasticities are literature-anchored, and latent demand and initial balance sheets are data-determined.

**Targets**

- Yield-curve levels and term premia (Adrian, Crump and Moench 2013), sovereign spread distributions.
- Equity and FX volatility, cross-country return correlations, exchange-rate pass-through.
- Credit-to-GDP and house-price paths; gross capital flows and net international investment positions.
- Price effects of QE and reserve accumulation; crisis frequencies (9.13).

**Holdings data.** Commercial fund-flow and holdings data is not free, so investor holdings come from IMF CPIS, ECB securities holdings statistics and US Treasury TIC data. The Jorda-Schularick-Taylor Macrohistory database is likely non-commercial; use it for priors only and never bundle it. BIS, IMF and ECB terms for a commercial build are to be confirmed (Steam release plan).

**Build order.** Each stage passes the ablation test of 15.7 before the next starts.

1. Balance sheets and who-to-whom matrices, international investment positions, policy rates and exchange-rate regimes, sovereign yields from expected policy paths.
2. The demand system and investor classes; equity, credit and FX clearing; province housing markets.
3. Bank archetypes, the monthly fixed-point loop, the four contagion channels and safety-net levers.
4. Global risk appetite, capital controls and sanctions, then validation of endogenous crises.

