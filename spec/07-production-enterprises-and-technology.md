## 7. Production, Enterprises and Technology

Production follows the OECD input-output structure at province level, and technology is sector productivity that grows at the frontier and diffuses to followers; there are no named technologies.

### 7.1 Goods and sectors

The 45 industries of the OECD Inter-Country Input-Output tables define the goods, with a few splits where physical quantities matter for prices, food security or emissions.

| Group | Sectors (examples) | Splits |
| --- | --- | --- |
| Primary | Agriculture, forestry, fishing; energy mining; non-energy mining | Grains, other crops, livestock; crude oil, natural gas, coal |
| Manufacturing | Food, textiles, chemicals, pharmaceuticals, basic metals, electronics, machinery, motor vehicles, other transport | None initially |
| Energy and utilities | Electricity, gas, water | Fossil, nuclear and renewable generation |
| Construction | Construction | None |
| Services | Trade, transport, IT and telecom, finance, real estate, professional, public administration, education, health | Traded through frictions, not shipments |

Each good has weight per unit of value, perishability and a consumption category; services are mostly local, with cross-border service trade handled as frictions on demand rather than physical shipments.

### 7.2 Production function

Each (province, sector) enterprise combines a CES value-added core with intermediate inputs. Intermediates are Leontief in a non-energy bundle, initialized from the country's ICIO coefficients, plus a CES energy nest so firms can substitute between fuels and electricity:

```latex
Y = \min\left( \frac{VA}{a_{VA}}, \; \frac{M}{a_{M}}, \; \frac{E}{a_{E}} \right), \qquad VA = A_{s,i,t} \left[ \alpha_K K^{\rho} + \alpha_L L^{\rho} + \alpha_T T^{\rho} \right]^{1/\rho}
```

L is effective labour by education level; T is land (agriculture) or resource deposits (mining). A combines sector productivity, province agglomeration (rising with local employment density) and climate damages. Until capital and land enter (P4), each (country, good) has its own labour share: the WIOD SEA 2000 relative share of the sector rescaled so that the VA-weighted mean is the PWT national share, each share within [0.05, 0.95] with the others rescaled to hold the mean, and economies outside SEA taking the mean of the five SEA economies nearest in GDP per person (ADR 0307).

**Putty-clay intermediates (ADR 0020).** The coefficients a belong to installed capacity, not to the sector. Each capacity vintage fixes its input coefficients when it is built, by cost minimization over a CES with a long-run elasticity (register P38) at expected prices; once installed it runs Leontief. Short-run complementarity matches the near-zero elasticities measured for intermediates (Atalay 2017; Boehm, Flaaen and Pandalai-Nayar 2019) and keeps rationing along supply chains. Long-run substitution lets the input-output structure drift from its 2000 values over decades instead of staying frozen to 2150, and gives large shocks the non-linear propagation studied by Baqaee and Farhi (2019). Vintages are aggregated per enterprise into a capacity-weighted coefficient vector, so per-tick cost is unchanged; the choice happens at the quarterly investment step (7.4). Initial capacity is one vintage with the 2000 ICIO coefficients.

**Critical inputs (ADRs 0576 to 0580, switch S24, off by default).** Not every input stops production when it runs out. Pichler, Pangallo, del Rio-Chanona, Lafond and Farmer (2022) bind output only on inputs that industry analysts rate critical, by half on important ones and not on the rest. Each ICIO industry pair is rated from its cost share: critical at or above P193, important from P194 to P193, not critical below, the thresholds matching the survey's shares of rated pairs (14.8% and 11.3%), and electricity, gas and steam critical wherever used. A good pair's binding weight phi is the flow-weighted mean rating of the industry pairs it holds, per country, and each input caps output at cap - phi max(cap - M / coef, 0), in the traded step and the local chain alike; a partly binding input is used down to its stock, then not used. When no input is short the outputs are the Leontief ones exactly. The switch becomes the default when the criteria of ADR 0580 pass.

**Firms within a cell (ADR 0026).** Each (province, sector, ownership) enterprise is a mass of firms with Pareto-distributed productivity, shape k\_g, above a cell-specific lower bound, selling CES varieties with elasticity sigma\_g (k\_g > sigma\_g - 1), as in Melitz (2003) and Chaney (2008). The firm count, size distribution and exporter share of each cell are closed form, so the extensive margin of trade and a firm-size target come at no per-tick cost. The quarterly investment step (7.4) becomes free entry and exit in the mass of firms.

### 7.3 Enterprise behaviour (monthly)

1. Forecast demand with the heuristic expectation rules of Section 12.
2. Set an output target from forecast demand and an inventory-coverage rule (as in data-driven ABMs such as Assenza-Delli Gatti-Grazzini 2015 and Poledna et al. 2023). With `section.output_target` on (off by default, ADR 1093) an enterprise hires for the lesser of the output that pays best at the posted price and `o + n (S* - S)`, at least 0: `o` the orders it expects at its market, closing P226 of the news in a quarter, `S*` its stock target at them and `n` the monthly rate that closes P261 = 35% of a gap in a quarter. Off, the price alone sets the target. With it on, an enterprise of a local good, which keeps no stock, is also paid for what its market sells and not for what it made (ADRs 1151 to 1153): an unsold service is no output, and its loss is the enterprise's.
3. Post vacancies or lay off; a province matching function pairs vacancies with job seekers by education.
4. Buy inputs at province prices; shortfalls cap output, so rationing propagates through the input-output network (the supply-chain mechanism behind 2021-22 shortages).
5. Sell output at the province market price; profits go to owners.

### 7.4 Investment, entry and exit (quarterly)

Owners (households via wealth, states, banks, foreign investors) allocate new capital across (province, sector) options by a logit over expected return net of risk, compared to the cost of capital (a Tobin-q style rule), financed from retained earnings, bank credit, bonds and equity. Persistent losses with negative equity trigger exit. With `section.banks` on, losses beyond the cap P148 fall on the country's banks, not its owners, and the part they roll over is the zombie share `z_b` (9.11, ADR 1021). Foreign ownership is simply foreign-owned capital, so FDI and profit repatriation are ordinary flows.

An enterprise pays its owners all it has each month. With `section.payouts` on (off by default, needs `section.banks`) what it pays follows what it earns after costs, investment and lending, and closes P274 = 30% of the gap in a year (ADR 1137); what is left repays its term loan, as far as it has one, and it borrows again as its leverage calls for (ADR 1138). It never pays more than it has, and learns what it earns in its first year.

With `section.entry_exit` on, every enterprise's firms have a count and a size `J`, the sum of `phi^(sigma-1)` over them, relative to the base (ADR 1024). Each quarter a share P219 dies; those below the zero-profit cutoff, which rises with `J` over the expected surplus-to-wage ratio `r`, close; and the firms whose debt was written off close (ADR 1027). Entrants are `P220 v0 J ln v`, `v = v0 r D / J` (ADR 1026), where `D` is what a year's surplus is worth to a firm that dies at P219, at the real cost of capital, over its worth in the first quarter (ADR 1055); that rate closes P231 of its gap to the current one each quarter, as long yields do (ADR 1056). Entrants are not charged the cost of starting: their capital is in the cell's orders, and the rest is under a fifth of a worker-year of output each (ADR 1057). A manufacturing enterprise's productivity is multiplied by `J^(P221 / theta_g)` (ADR 1025). Banks short of capital raise the cost of capital of the order rule (9.11, ADR 1029), and an enterprise orders less where neither its cash flow nor its loans cover its investment (ADR 1043). Banks that roll bad loans over keep firms open that would have closed: the zombies. Banks lose more on their loans the more firms close (9.11, ADR 1052). Entry costs are not yet paid (#535).

Enterprises buy a pipeline's goods from their own cash. They stock its traded goods as they do their inputs, and buy local goods (utilities, construction, services) only as the month's work uses them, since those cannot be stored (ADR 1048). They open with the stock of traded goods that their investment needs (ADR 1114).

The reference order O0 of each enterprise is set at switch-on: each country orders the sum of its GFCF shares of final demand times its pops' money plus the month's wages, split over its enterprises by base gross operating surplus, with each enterprise's goods mix the GFCF shares over the buyer prices at its province (ADR 0616, amending ADR 0366's order). With `section.fiscal` on, the part of the investment share the government's infrastructure spending buys leaves the enterprises: their orders, work in progress, capital and reference capital shrink by it, so the capital factor stays 1 (ADR 1018). With the order rule off (the default), O0 is the order every tick. With it on, the order is refreshed at calendar quarters (`tick % 3 == 0`) from the quarter's monthly means and held per tick until the next refresh: ticks 0 to 2 place O0, and the refresh at tick t uses the means of ticks t - 3 to t - 1, the first, at tick 3, setting the expectations and V0 and kbar0 to its means so the order keeps O0's bits (ADR 0694): `order_j = O0_j m_(c,a) z_j / A_(c,a)`, with `A_(c,a)` the O0-weighted mean of z over the country's pipelines of class a, and a class with no stand-in orders in a country keeps its zero orders (ADR 0688). The country total is a flexible accelerator, `m = (V_e / V0) (kbar / kbar0)^(-P211)`, V_e the country's expected real value added and kbar the O0-weighted mean user-cost rate `k = max(r - pi_e, 0) + delta_a` of the class, r ADR 0231's cost of capital at P212's P5a values (ADR 0697), pi_e the area's expected inflation over a year on top of the target its prices are measured against, and 0 without a central bank (ADRs 1058, 1059), and delta_a the class's P10 annual rate (ADRs 0689, 0690). On top of `m` comes what brings capital to the level firms want within years, not as it wears out (ADR 1088): `4 step_c / P255` of O0, `step_c = (1 - (1 - P253)^(1/4)) (P254 ln(V_e / V0) - s_c) + (1 - (1 - P271)^(1/4)) (-P211 ln(U / U0) - w_c)` each quarter, `s_c` and `w_c` the sums of its two terms so far, no order below 0. `kbar` in `m` and `U` here are those of P270 = 4 quarters before (ADR 1121). `U` is the country's user cost over both classes at the O0-weighted `delta`, at a real cost of capital that closes P231 of its gap to the current one each quarter, as long yields do, plus the premium that lenders ask at once (ADR 1089). The price of a class's capital goods over that of what the country makes has an elasticity of its own (ADR 1143): with `g_a` its log over the first quarter's, the capital wanted moves each quarter by `D_a = -P277 (g_a - g_a') + (1 - (1 - P278)^(1/4)) (-P276 g_a' - w_a)`, `g_a'` the quarter's before and `w_a` the sum of `D_a` so far; `exp(w_a)` multiplies the class's `m`, and `4 D_a / P279` of O0 comes on top (ADR 1144). The price of what a country makes is weighted by its enterprises' value added at the start (ADR 1145). Within it, `z_j = exp(beta_c (x_j - x0_j))` with `x_j` the cell's expected gross return less k; the return is `12 (profit + P.work) / (P.K)`, profit with the work put in place this tick added back, over capital, both at the province's buyer prices through the pipeline's mix (ADR 0691). Returns and output are expected adaptively at the gain P226 a quarter (ADRs 0692, 1044). z is 1 for the first four quarters, and x0 is locked at the refresh of tick 12 (ADR 0693). `beta_c = P11 eta_c / 0.429`, eta_c Wurgler's (2000) elasticity of industry investment to value added for the country, 0.429 where he has none and 0 where his estimate is negative (ADR 0695). In P5a funding stays enterprise cash: without banks an enterprise's orders for a quarter, from the fifth on, are cut by the share of the last quarter's investment that left its months overdrawn, as ADR 1043 has it with them (ADR 1141); the risk-free rate is the policy rate, the debt and equity weights are country-level, allocation stays within a country, there is no entry or exit, eta_c is 0.429 everywhere until the pack holds Wurgler's table (#1329) and P11 is 0 until its fit (#1328); each is a marked shortcut (ADR 0696). The tick-0 edit `section.investment_rule` switches the rule on and needs `section.capital`. Enterprises buy the pipeline's goods with their input orders and pay from their own cash, the pipeline fills from the goods delivered, and pops keep the investment share as saving (ADR 0615). Production reads the capital stock: A is scaled by `(K/K0)^(1-s_L)`, K0 the stock at switch-on (ADR 0366). Capital has two asset classes, structures (the Construction good) and equipment (every other good): each enterprise's order is split by the cost of each class's goods at switch-on buyer prices, each class's mix rescaled so a unit costs a unit, each class fills from its own goods, and K is the sum of the classes' stocks (ADR 0617). Structures take P204 stages over P205 months and equipment P206 stages over P207 months, after a permit lag of P208 months, and each depreciates at its P10 rate (ADR 0618). The switch is off by default; the tick-0 edit `section.capital` builds both classes.

### 7.5 Technology as sector productivity

Technology has three parts, all at the sector level:

- **Frontier growth.** Each sector's frontier productivity grows with world research effort, with diminishing returns as in Jones (1995):

```latex
g^{*}_{s,t} = \delta_s \, R_{t}^{\lambda} \, \left(A^{*}_{s,t}\right)^{\phi - 1}, \qquad \phi < 1
```

Because growth depends on research effort, a shrinking or aging world population slows frontier growth, the semi-endogenous mechanism studied by Jones (2022). This keeps open-ended runs from exploding or stalling arbitrarily.

- **Catch-up.** Provinces converge toward the frontier at a rate that rises with education, trade exposure to frontier producers (Buera and Oberfield 2020), foreign ownership and institutional quality:

```latex
\Delta \ln A_{i,s,t} = g^{*}_{s,t} + \lambda_{i,t} \left( \ln A^{*}_{s,t} - \ln A_{i,s,t} \right) + \varepsilon_{i,s,t}
```

- **Learning by doing in energy.** Renewable generation and storage-intensive sectors follow Wright's law: unit costs fall with cumulative global output, the pattern documented for solar, wind and batteries by Way et al. (2022). This captures the energy transition without naming technologies.

Initial productivity gaps are backed out from 2000 output, inputs and prices; frontier growth rates per sector are calibrated to productivity accounts. A share of frontier growth arrives as fat-tailed sector jumps with the same mean (ADR 0242).

### 7.6 Structural change

Non-homothetic demand (Section 8.6) and unequal sector productivity growth (Baumol cost disease in services) jointly drive sector shares. Targets: 2000-2024 sector employment and value-added shares by country.

### 7.7 Energy and emissions

Energy sectors produce physical energy; fossil inputs carry emission factors, so CO2 and other greenhouse-gas emissions are computed from the input-output flows every month and passed to the climate module (Section 13). Carbon prices and fuel taxes are policy wedges on those inputs. A fuel excise or subsidy acts on the destination basis: every buyer in a country, household or enterprise, chooses at the market price plus the wedge and pays it on the units it bought there, so imports pay and exports do not (ADRs 0640, 0641); labour's wage floor stays on market prices until the 2000 wedges enter the base (ADR 0643). Country energy production and use are calibrated to EIA International Energy Statistics; IEA World Energy Balances are held out for validation only (ADR 0357). Power generation and capacity by fuel are calibrated to the EIA International Energy Statistics electricity series, with Eurostat gross production by fuel as the European cross-check; power-sector emissions are an output checked against PRIMAP-hist fuel combustion (ADR 0358).

