# Edit targets for Z10, Z17 and Z19: an export tax, a money-stock scale, fixed-price final demand

Date: 2026-12-22. Issue #1650 (from #1225). Feeds RFC 0553.

## Question

Three batch-1 toys of the zoo cannot run because the edit log has no target for their shock
(`reports/toy-zoo-batch1-and-baseline-inventory-2026-11-11.md`, sections 1 and 3): Z10 Lerner
symmetry needs an export tax, Z17 quantity-theory neutrality a scale on the money stock, Z19 the
Leontief multiplier fixed prices and an exogenous final demand. For each, what exactly should the
target change so that the toy's known result tests the engine and the target is also a lever a
scenario can use? Pass criteria stay as in `reports/toy-models-and-literature-baseline-2026-11-11.md`.

## Criterion, fixed before the comparison

An option passes when all four hold:

1. Tests the mechanism. The toy's known result checks the engine's own adjustment (prices,
   wages, sourcing, production), not the arithmetic of the edit.
2. Theory's conditions. The edit meets the conditions under which the literature states the
   result, so a miss is a finding about the engine and not about the setup.
3. Stock-flow exact. Every money movement has a payer, a payee and a journal Flow, and the
   ledger identities stay exact (Godley and Lavoie 2007; ADRs 0360, 0627, 0873).
4. Default runs unchanged. With the target unused, no state, snapshot byte or hash moves.

## Evidence

### Z10: the export tax

**The engine.** `Wedges` (`crates/ceteris-trade/src/network.rs`) holds `tariff` and `ntb`, both
indexed `(importer * n + exporter) * 2 + group`. The kernel's crossing factor is
`k = m_a m_b (tau (1 + nu) ntb (1 + t))^-theta`, the tariff a routing wedge with
`inv_duty = 1 / (1 + t)` (`kernel.rs`); at dispatch each destination province pays the tariff
part of its gross to its country's rebate account under Flow TARIFF (`systems/trade.rs`,
`trade_legs`), and E4 pays the rebate to the country's pops by population; with fiscal on, E4
first moves the TARIFF receipts to the government account as the tariff instrument's revenue
(ADR 0870, GFSM 1151). No term taxes the exporter's side.

**Lerner (1936).** A uniform ad valorem import tax and a uniform export tax at the same rate have
the same real effects when trade is balanced, the revenue goes back lump sum, and every import or
every export is covered; only the nominal level moves, the taxing country's wages and prices by
the factor 1 + t against the partner's. Costinot and Werning (2019, AER: Insights) restate it for
dynamic economies and show it can fail through valuation effects on nominal foreign assets and
under nominal rigidities on the transition (unverified detail; the steady state is what Z10
reads). Barbiero, Farhi, Gopinath and Itskhoki (2019) make the same point for a border adjustment
tax with sticky prices. So the toy must compare settled states, with no transfer, no foreign
ownership and the revenue rebated as the tariff's is.

**Base and stacking.** Under the WTO Customs Valuation Agreement (Article 1) duty is levied on the
transaction value, the price the buyer pays, which includes an export tax the seller passes on;
the two wedges therefore stack multiplicatively, `(1 + t)(1 + x)`. GFSM 2014 puts both under
taxes on international trade (115: 1151 import duties, 1152 export taxes); OECD Revenue
Statistics uses 5123 and 5124. An export subsidy is a negative export tax (GFSM records it as a
subsidy, 25, not as negative revenue; unverified for the classification only, the cash flow is
the same).

**Options read.** A pair wedge in `Wedges`, revenue to the exporter's rebate account, passes all
four. Building it from a negative import tariff of the partner fails 1 and 3: the partner, not
the taxing country, would collect. A single uniform rate per country covers Z10 but not a
scenario that taxes one partner or one good group (the 2022 food export restrictions, 8.5).

### Z17: the money stock

**The engine.** The money stock M is minus the mint's balance (`EconWorld::money_issued`), per
currency under the currency layer (`systems/reprice.rs`, `anchor_nominal`). Money is held by
pops, enterprises, province markets, gateways (zero between ticks), the rebate and dividend
accounts, the government account (negative by the debt, ADR 0627), the debt holders' account
(ADR 0869) and, with currencies, financier and reserve accounts. Off the ledger two integer
amounts stand for balances: the consumption rule's balance after the last spending
(`Consumption::after`, receipts being the balance less it) and a pending one-off transfer
(`Government::one_off`). The anchored rule (ADR 0338) steps every price by
`-kappa_m (ln(I / I0) - ln(M / M0))`; the trade SPEC takes I0 and M0 "at t0 or at the last money
edit", a convention written for currency-union entries, where the unit changes (ADR 0675;
`docs/research/currency-union-entries-2026-12-12.md`, item 4). ADR 0338's own nominal-shock test
(`crates/ceteris-econ/tests/p5_price_anchor.rs`) mints 5% of each positive pop balance and keeps
I0 and M0, and the index returns within 1% of `I0 M / M0` in 30 ticks.

**Theory.** Neutrality is a statement about a once-for-all proportional change in every nominal
stock (Hume 1752; Patinkin 1965, Money, Interest and Prices; Lucas 1996, JPE): with the
distribution of money across holders and the real value of nominal debt unchanged, the
equilibrium scales. A change that reaches only some holders, or leaves nominal debt as it was,
has wealth and distribution effects (Patinkin's real-balance effect; Metzler 1951, JPE, for a
change in the composition of wealth), which is a real shock by construction. Static nominal
references read in the model's unit (ADR 0713: today the enterprise loss cap) are constants of
the unit; if one binds after the scale, that is a nominal rigidity of the model and the toy should
report it, not the edit hide it.

**Options read.** Scaling every money balance of the currency, its debts included, with the mint
as counterpart, and not re-taking the anchor's base, passes all four: the anchor then targets
`lambda I0` and the toy tests whether prices and wages get there. Scaling pop balances only (the
ADR 0338 test) fails 2. Scaling prices and wages too is a change of unit (ADR 0712), neutral by
construction, and fails 1. Re-taking I0 and M0 at the scale fails 1 and 2: the anchor would hold
the index at I0 against `lambda M` and fight the excess demand.

### Z19: fixed prices and exogenous final demand

**Theory.** The open Leontief model (Leontief 1936; Miller and Blair 2009, ch. 2) takes prices
and technical coefficients as fixed and output as demand-determined with no capacity limit:
`x = A x + f`, so `dx = (I - A)^-1 df`. At a stationary state with stationary inventories this is
an accounting identity of fixed coefficients and demand-led output, with f all final demand; a
Type I multiplier on the exogenous part alone needs household spending held fixed, a Type II
one makes it endogenous (Miller and Blair 2009, households closed into the model). In fixed-price macroeconomics output is
demand-determined in the Keynesian regime (Malinvaud 1977); the dynamic input-output model of
Pichler et al. (2022) sets desired output to demand plus an inventory correction, capped by
capacity and inputs.

**The engine.** Prices move by `pi^e + clip(kappa1_cell gap - kappa2_cell stock term)`
(`ceteris-trade/src/market.rs`, `price_step_at`) and wages by `pi^e + clip(kappa_w (x + u*))`
(`labour.rs`); `trade.kappa1`, `trade.kappa2` and `econ.kappa_w` accept 0 (`params.rs`,
`in_domain`), and with them at 0 and pi^e at 0 every price and wage would hold. But E1's labour
targets are price-driven: `labour_target` of the value-added price against the wage
(`systems/e1_labour.rs`). At fixed prices and wages the targets do not move with demand, so
output does not either and the simulated multiplier would be zero (read from the code, not run).
Fixed prices need a demand-led production rule, which no switch or parameter gives today.

**Final demand.** All final demand is paid by pops: households by PIGL, and government and
investment as fixed shares of a pop's spending (ADR 0099, `PiglWeights::gov`, `inv`); the
government as a buyer waits for P6 budgets (ADR 0361). An exogenous demander needs an account.
The government account is the one the design gives (ADR 0359), borrowing when it runs short
(ADR 0363), as a one-off transfer already pays from it (ADR 0710). The mint as payer is monetary
financing, which ADR 0363 excludes until the central bank's balance sheet; pops as payers make it
a reallocation of their spending, not an exogenous demand. Budgets appropriate money (GFSM 2014,
government final consumption), and at fixed prices money and units are the same shock.

**Options read.** A tick-0 switch that holds prices and wages and makes output demand-led, plus a
government purchase target in money, passes all four: the identity then tests the production
network and the demand-led rule, graded on all measured final demand. Zero gains alone fail 1
(no output response). Units per month pass 1 to 3 but make the government's payment depend on
prices it does not set, which a budget does not do.

## Outcome

Recommendations taken in RFC 0553: an export tax pair wedge with the exporter's revenue (D1, ADR
0908), a money-stock scale over every balance of a currency without an anchor re-take (D2, ADR
0909), a government final-demand purchase in money (D3, ADR 0910) and a fixed-price, demand-led
switch ruled an instrument (D4, ADR 0911).
Literature from memory; the lines marked unverified need a check before they are cited as
figures, and none of them sets a pass number.
