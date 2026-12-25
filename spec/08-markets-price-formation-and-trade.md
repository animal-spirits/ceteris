## 8. Markets, Price Formation and Trade

Every province prices every good, with inventories and adjustment lags, and goods move between provinces by structural gravity at posted prices, with origin markets clearing across ticks through inventories, so the equilibrium limit is entropic optimal transport (8.3).

### 8.1 Market topology

Each of about 4,000 provinces holds a price p(i,g) and a merchant inventory S(i,g) per good. Political borders do not partition markets: they act through tariffs, sanctions and frictions in the cost function. Services are priced locally and traded across provinces only through demand-side frictions.

### 8.2 Price formation (stock-flow rule)

Each month, supply (local output plus arrivals) meets demand at the posted price; inventories absorb the gap; the price then moves with excess demand and with deviation from target inventory coverage:

```latex
\Delta \ln p_{i,g,t+1} = \pi^{e}_{i,t} + \kappa_1 \frac{D_{i,g,t} - Q_{i,g,t}}{Q_{i,g,t}} - \kappa_2 \frac{S_{i,g,t} - S^{*}_{i,g,t}}{S^{*}_{i,g,t}}, \qquad S^{*} = \bar{s}_g \, D_{i,g}
```

pi^e is the merchants' expected inflation for the currency area (Section 12.2). It makes the rule homogeneous: after a permanent change in money growth, prices drift at the new rate with zero real excess demand, so the long-run Phillips curve is vertical and money is neutral in the long run (ADR 0019). The other two terms form a proportional-integral controller on the inventory gap: excess demand is the flow, the inventory deviation its integral. The P2 spec derives the stability region in (kappa1, kappa2) for the linearized market given local demand and supply elasticities; the step clip is a registered parameter, and every tick it binds is counted.

With `section.local_refill` on, an enterprise that has drawn on its stock of a local good orders P229 (40%) of the gap to its target each month, not all of it at once (ADR 1049). Refilled at once, swings in small countries grow until the ledger overflows, so the rate-shock gate has the switch on and it goes on by default when the goldens are next approved (ADRs 1086 and 1087).

With `section.markdowns` on, sellers whose stock passes P224 (2) times its target cut the price by up to P223 (2.75% a month) below expected inflation until it clears, whatever the flow of excess demand (ADRs 1030, 1031). kappa1 is capped by the stability of a market near its base, so a small industry that a border shock makes grow hundreds of times over would otherwise keep producing for full warehouses at a price that hardly falls, on a debt that its owners never repay (#985).

When inventory runs out, demand is rationed within the tick, which is how shortages propagate. The scheme follows the dynamic input-output model of Pichler et al. (2022), whose rationing rules were tested against 2020 data: priority by default (households' essential consumption, then intermediate users by contract, then the rest), with proportional and mixed rationing as switch S11. A Walrasian mode solves clearing prices by Newton iteration each tick, for equilibrium-nesting tests and as a robustness switch. A fixed-price mode, the opposite nesting, holds every price and wage and makes output demand-led: each enterprise hires for its share of its market's demand corrected by the stock term, D (1 - kappa2 (S - S\*) / S\*), so a final-demand shock moves gross output by the Leontief inverse (ADR 0911).

### 8.3 Inter-province trade: structural gravity cleared across ticks

Within each good, buyers in province d spread spending across origin provinces by a logit over delivered prices (A8). This is the structural gravity system of Eaton-Kortum and Anderson-van Wincoop with sector trade elasticity theta\_g (ADRs 0015, 0018). Flows are in value, and the kernel is built from iceberg factors, not from costs in currency:

```latex
X_{od,g} = \frac{K_{od,g} \, p_{o,g}^{-\theta_g}}{\sum_{k} K_{kd,g} \, p_{k,g}^{-\theta_g}} \, E_{d,g}, \qquad K_{od,g} = \tau_{od,g}^{-\theta_g}
```

E(d,g) is province d's expenditure on good g at posted prices (households, intermediate users, investment and government), and the denominator is the price-index term P(d,g)^(-theta). The kernel is dimensionless and prices enter only as ratios, so flows are homogeneous of degree zero in nominal prices and exchange rates: inflation or a currency move does not change trade dispersion. Quantities shipped are X / (p\_o tau); per-unit costs (5.4) are charged to the shipment. With firms heterogeneous within cells (ADR 0026), theta\_g is the Pareto shape of productivity and fixed export costs multiply the kernel on gateway links by f^(1 - theta/(sigma - 1)), so its form and factorization are unchanged.

**Idle capacity (ADR 1094).** With `section.output_target` on (7.3), Q in the rule is what the market's enterprises would make this month if they could sell it, not what they make: a producer with idle workers has a reason to lower its price although its stock does not grow.

**Clearing across ticks (ADR 0016).** Each tick applies the destination-side normalization above once, at posted prices. Origin sales are not forced to equal origin supply within the tick: the gap goes into the origin's merchant inventory and moves p\_o through the rule of 8.2 at the next tick. A destination normalization followed by an origin price adjustment is one Sinkhorn sweep, so the price dynamics are Sinkhorn spread over time. With adjustment speeds high and lags zero, the fixed point is the doubly constrained entropic transport solution, which is the structural-gravity equilibrium (Galichon 2016; Allen, Arkolakis and Takahashi 2020). The frictionless limit is therefore the GE reference model by construction, and the within-tick work is one kernel product per good class instead of 5 to 10 full Sinkhorn iterations.

Per-unit costs make tau depend on the origin price (tau = 1 + c / p\_o); the kernel uses last tick's prices, which adds no iteration. Supply that cannot be sold at the posted price stays in inventory, which replaces the unbalanced-transport relaxation. The full within-tick Sinkhorn solve (balanced, or unbalanced as in Chizat et al. 2018) stays available as structural switch S02 for nesting tests.

**Sourcing inertia (ADRs 0027, 0633).** Under S12, cross-border sourcing adjusts toward the kernel above at the monthly rate rho\_c (P53), and what it holds is the quantity weight of each source: the gateway weight per unit delivered, K\_ab / (tau (1 + nu) (1 + t)), and the origin price smoothed at power -(theta\_g + 1); the spending weight is each times its current cost. The buyer pays the current delivered price (origin price, transport and duty) at once, through the price index of the target kernel at posted prices, which no lag enters (ADR 0634); so a tariff moves the exporter's ex-tariff value by (theta\_g + 1)(1 - (1 - rho\_c)^n) after n months and the units ordered by rho\_c (theta\_g + 1) on impact. At rho\_c = 1 every weight is its target, and the steady state does not depend on rho\_c.

**Computation.** The kernel factorizes through about 600 gateways (ports, border crossings, airports), because every international route passes through a gateway pair. Under the least-cost legs P2 keeps (S05) the factorization approximates the path minimum; under route choice (5.4, deferred) it is exact, because route-choice costs sum over routes:

```latex
K_{od} = \mathbb{1}[o, d \text{ same country}] \, K^{\text{dom}}_{od} + \sum_{a,b} K^{\text{dom}}_{oa} \, K^{\text{int}}_{ab} \, K^{\text{dom}}_{bd}
```

Per tick and per (theta class, weight class) this is one sparse product with the province-to-gateway factor, one G x G product and one product back: O(P x k + G^2) with k gateways reachable per province, batched across goods in the class so the products are matrix-matrix (provinces x goods). Tariffs are constant within a country pair, so they scale blocks of the gateway product and are never materialized per good. The estimated cost is a few milliseconds per tick (19.2), to be replaced by the P2 benchmark.

### 8.4 Transit, shipping capacity and freight rates

Shipments arrive after the expected transit time over routes (5.4), so prices respond to news with realistic lags. Shipping capacity (container fleet, bulk carriers, tankers, rail and truck fleets) is capital owned by enterprises; freight rates rise with utilization and fuel prices and feed back into c. Chokepoint closures and port disruptions are shocks on specific edges. Validation: container and dry-bulk freight-rate indices, including the 2021 spike.

### 8.5 Trade policy

Policy wedges enter c(o,d,g): MFN and preferential tariffs (free trade agreements, customs unions such as the EU), anti-dumping and safeguard duties, quotas, export controls, export bans (as on food in 2008 and 2022), and sanctions (embargoes, secondary-sanction compliance costs). Tariff revenue accrues to the importing state. Optimal-tariff and retaliation logic, as quantified by Ossa (2014), is available to state AI. As built for 1.0, the wedges are tariffs, export taxes and subsidies, and non-tariff barriers (ad valorem equivalents); an export tax is levied on the origin price, its revenue accruing to the exporting state, and the importer's tariff on the price including it (ADR 0908); quotas, export controls and export bans move out of 1.0 with ADR 0045 (ADR 0207), and sanctions are P7 (RFC 0385 D1). The 2005 end of the textile quotas in the China-shock tape enters as a change in that NTB equivalent (ADR 0855).

### 8.6 Demand system

Households allocate spending across three consumption categories, agriculture A (goods 0 and 3), manufacturing M (goods 1, 2, 4, 5 and 6) and services S (goods 7, 8 and 9), the ones Alder, Boppart and Muller (2022) estimate, with PIGL preferences in their multi-sector form (ADR 0021). PIGL generates Engel's law and the rising services share and, unlike non-homothetic CES, aggregates exactly: a pop's category shares depend on its income distribution only through the moment E\[y^(1-epsilon)\], which for the lognormal income of A3 has a closed form:

```latex
\mathbb{E}\left[ y^{1-\varepsilon} \right] = \exp\left( (1-\varepsilon)\,\mu + \tfrac{1}{2}(1-\varepsilon)^2 \sigma^2 \right)
```

Category demand per pop is therefore closed form, with no root-finding or quadrature. Non-homothetic CES (Comin, Lashkari and Mestieri 2021) stays as switch S03; under it each pop needs a Newton solve for its utility index and a 5-node Gauss-Hermite quadrature over its income distribution, warm-started from the last tick. The sigma of a pop's lognormal income comes from its country's 2000 Gini, WDI's where it exists, else SWIID's (ADR 0021).

Within each category a CES at P06 aggregates goods and origins. A subsistence floor for food and energy enters through rationing priority, not preferences. Governments, armies and investment add their own demand. In P2 to P4 final demand has three demanders per country from the ICIO columns (ADR 0099): households (HFCE), government (GGFC and NPISH) and investment (GFCF), each good's inventory change shared over the three in proportion to their purchases (ADR 0302). Their shares are shares of absorption, income plus the transfer D_c (ADR 0303). Each pop spends its households' share by PIGL and the government and investment shares at fixed nominal shares by good, a good with no reachable origin passing its share to the demander's other goods (ADRs 0301, 0305); PIGL is inverted on the households' part only, after calibration's balance rescales all final demand with one factor per country and good (ADR 0304). The inversion takes each country's income-effect weight as the largest at which every category weight of B(P) is nonnegative: the pooled estimate's omega\_A = 0 wherever a country's shares allow it, else omega\_M or omega\_S = 0 and food in B(P) (ADR 0313). It meets the data on the shares the run spends: a pop far below its country's base whose raw share of a category is negative spends nothing on it and the rest rescaled, and the inversion counts it so (ADR 0316). The investment accelerator of ADR 0099 waits for capital accumulation in P4 (ADR 0306).

**Consumption and saving (ADRs 0021, 0705 to 0711).** Total spending follows a buffer-stock rule: pops spend a share of the news in this month's receipts, spend expected income, and correct last month's balance toward a target ratio of balance to expected income,

```latex
C_{p,t} = a_1 \left( y_{p,t} - \bar{y}^{e}_{p,t} \right) + \bar{y}^{e}_{p,t} + \lambda \left( A_{p,t-1} - w^{*}_{c} \, \bar{y}^{e}_{p,t} \right), \qquad 0 \le C_{p,t} \le A_{p,t-1} + y_{p,t}
```

with y the pop's receipts since its last spending, A its balance after that spending, and C floored at zero and capped at its balance (ADR 0705). The impact propensity a\_1 is apart from the wealth correction lambda; the form of ADR 0021, C = m ye + lambda (W - w\* ye), is the case a\_1 = lambda with w\* moved by (1 - lambda - m) / lambda, in which m and w\* are not separately identified and the impact response is lambda. Expected income adapts to regular receipts, ye\_t = ye\_{t-1} + g (y\_reg - ye\_{t-1}), at g = 0.033 a month (Friedman's weight of 0.4 a year as a continuous rate), starting at the first month's regular receipts; one-off transfers do not move it (ADR 0706). A one-off transfer is a receipt under the Flow `ONE_OFF` (9.6, ADR 0710); the rule leaves it out of y\_reg, y\_reg = y - o with o the pop's one-off receipts since its last spending, while C reads the whole y (ADR 0711). One rule per country: a\_1 and lambda are calibrated to annual intertemporal MPCs fixed in advance, the response of spending in every later year to a one-off transfer, 0.52, 0.18, 0.11, 0.07 and 0.05 for years 0 to 4 (Fagereng, Holm and Natvik 2021; Auclert, Rognlie and Straub 2024), from a literature fit of a\_1 = 0.40 and lambda = 0.035 a month; w\* is each country's household currency and deposits over monthly disposable income from the sector accounts, the series that also sets the pops' initial balances, so the 2000 world is a steady state of the rule (register P37, ADR 0707). This is the main channel through which fiscal and monetary policy reach demand. With the fiscal system on, a pop also saves for the debt its government takes on: C falls by s, which moves each month by P263 of its gap to P262 of the pop's share, by dividends, of what the government borrowed last month, so households offset 19% of a lasting deficit within the year and 41% in the end, and spend that much more of a surplus (Checherita-Westphal and Stechert 2021; ADR 1097). What a pop has saved so stays in its balance, stands for the debt it holds, and is left out of A and of the balance that C is read from (ADR 1098). The rule sets the pop's total spending, split over the households' PIGL share and the government and investment shares, until those demanders have budgets of their own; it then covers households alone; with capital on the pop keeps its investment share of what it is given, so C is grossed up by that share and spent in full (ADR 0708). The run default is a\_1 = 1, lambda = 1, w\* = 0, at which each pop spends its whole balance, as P2 does: the rule is the section `section.consumption`, off by default, which a tick-0 switch turns on at the literature start with w\* = 0 until a tick-0 edit sets it; the calibrated values become the default in a named golden move once w\* and the initial balances come from one series (ADR 0709). The stand-in does not nest S12: spending moves one for one with income, and V1's frictionless fixture cycles above a sourcing half-life of 2 to 4 months, while impact propensities of 0.5 to 0.7 nest it at 30.6 and 48 months (#1213); the calibrated rule's marginal response to a sustained change in regular income is a\_1 + g (1 - a\_1 - lambda w\*), about 0.41. S12's nesting is tested under the calibrated rule, not by changing P03 or P53 (ADR 0667).

### 8.7 Factor markets

- **Labour**: per province and education level, wage posting with a matching function; wages move with expected inflation plus a term in the vacancy-unemployment ratio (ADR 0019), with downward nominal rigidity and minimum wages where legislated. With frictions off (the GE reference, Section 19) employment is at the natural rate unless the wage would fall below the value of non-employment, a share P192 of the base wage in the province's consumer prices; at that floor the province takes unemployment instead (ADRs 0566 to 0568). With frictions on the same floor bounds the wage rule's step, after its clip and downward rigidity, and a rise to the floor is taken in the tick (ADRs 0569, 0570).
- **Land and housing**: rents clear demand by use; housing is a durable stock with construction lags, so house-price booms and busts are possible.
- **Capital**: allocated by investment and credit (Sections 7.4 and 9).

### 8.8 Currencies in trade

Merchants invoice in a currency chosen by a dominant-currency rule: most international trade is invoiced in dollars or euros regardless of origin, as documented by Gopinath and coauthors. Exchange-rate changes therefore pass through to prices according to the invoicing currency, not just bilateral rates.

Dominant-currency pass-through needs export prices that are sticky in the invoicing currency, and the market prices of 8.2 move every tick. `section.export_prices` therefore adds a thin layer of posted prices (ADRs 1103 to 1105; off by default). Each country posts a mean export price per traded good in its invoicing currency, and every month a share P266 of it is brought back to the price at home, the mean of its provinces' prices at the day's rate. That is the mean of exporters who each change their price with the same hazard. The posted price over the price at home is a markup on what crosses the border: buyers abroad choose and pay with it, tariffs are taken on it, and the exporter's market is paid it. The price at home does not see it.

The invoicing currencies are the numeraire and the currency with the next largest base output, in 2000 the dollar and the euro. A country that uses one of them prices in it. Any other prices in the one whose countries buy more from it, by the trade kernel at the opening prices, and an entrant to one of them prices in it from then on. Sourcing that adjusts slowly (S12) and this layer exclude each other.

