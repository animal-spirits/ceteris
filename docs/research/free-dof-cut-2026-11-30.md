# Cutting 1.0 free parameters from 72 to the cap of 60: evidence for P02 and P21 (#805)

Date: 2026-11-30. Feeds RFC (#805). Desk study; no model run.

## Where the count stands

`cargo run -p ceteris-rows -- count` (main 40fa66e): 72 free dof in 1.0 against the cap of 60
(spec 15.1, ADR 0447). The two largest rows are P02, merchant inventory coverage (10, one per
good), and P21, the sovereign spread function (7). Removing both leaves 55. A row leaves the
count when its kind becomes data or literature (spec 17, Count): a parameter estimated outside
the simulation on its own estimating equation is data, as P05 is (direct structural estimation,
spec 15.2, ADR 0022).

## P02: inventory coverage has a direct measurement

P02 is s_g, the months of sales that merchants hold (`TradeParams::coverage`; trade SPEC,
order rule). Three of its ten elements are the local goods 7 to 9, which have no merchants and
are 0 by construction, so they were never free. The other seven are judgement starts (3, 1, 2,
2, 2, 2, 2 months).

Merchant inventories over monthly sales are a published statistic. The US Census Bureau's Monthly
Wholesale Trade Survey reports end-of-month inventories, sales and their ratio for merchant
wholesalers (manufacturers' sales branches excluded) by NAICS kind of business, adjusted and not
adjusted. As an example of the level, release CB07-100 (May 2007, seasonally adjusted) gives
groceries 0.63, farm product raw materials 0.99, chemicals 1.05, metals and minerals 1.75,
petroleum products 0.32, apparel 1.40, paper 0.82, machinery 2.23, electrical goods 1.30,
automotive 1.38. The Energy Information Administration publishes crude and product stocks and
coal stocks with their use, which cover goods 1 and 2 where the wholesale survey does not. Both
are US federal works (public domain; EIA asks for an acknowledgement). The starts sit above the
data for every good with a reading (agriculture 3 against about 1, food 2 against about 0.6), so
the change will move the goldens.

A perishability rule (#805's first idea) would keep one or two free parameters and still need a
perishability scale; the direct measurement needs none. The data are US only; the model uses one
s_g per good for every country now, so a single source changes nothing in the structure.

## P21: the spread function has two open estimating equations

Spec 9.4 makes the spread function the prior of the state's default rule: the price of the debt
is the hazard of that rule (Eaton-Gersovitz consistency). So the estimating equation is a default
hazard on the function's arguments, and the spread follows as the expected loss at the haircut
already registered for P175 (Cruces and Trebesch).

- Default events: the Bank of Canada and Bank of England Sovereign Default Database gives the
  stock of each government's obligations in default, by creditor class, for 214 sovereigns
  from 1960 (most countries from 1990). An onset is a year whose stock turns positive after a
  zero year. Terms: free use, copying and distribution with attribution to the Bank of Canada
  and a note of changes (bankofcanada.ca/terms); third-party content excepted.
- Monetary union without a lender of last resort: De Grauwe and Ji (2013, JIMF 34) regress
  10-year spreads over the Bund on debt to GDP with country fixed effects, 2000Q1 to 2011Q3:
  the debt coefficient is 0.0744 (s.e. 0.0133) in the eurozone and 0.0105 (0.0080) for 14
  stand-alone countries. Their data are OECD and national long-term rates, open (OECD CC BY 4.0).
  Default events cannot identify this term before 2012 (no euro member defaulted), so it takes
  the spread regression, re-run on 2000Q1 to 2010Q4.
- EMBI spreads, the usual emerging-market measure (Ferrucci 2003; Bellas, Papaioannou and
  Petrova 2010), are J.P. Morgan's and not open. Published EMBI regressions do not carry the
  spec's seven arguments (none has foreign-currency share or default history with the fiscal
  terms), so lifting their coefficients would mix specifications.

## Ablation route

#805's third route, moving a mechanism that fails the 15.7 ablation to the extended profile,
is not needed for the cap once P02 and P21 leave (55 is below 60) and stays available.

## References

- Bellas, D., Papaioannou, M. G. and Petrova, I. (2010). Determinants of emerging market
  sovereign bond spreads: fundamentals vs financial stress. IMF WP/10/281.
- Cruces, J. J. and Trebesch, C. (2013). Sovereign defaults: the price of haircuts. AEJ:
  Macroeconomics 5(3).
- De Grauwe, P. and Ji, Y. (2013). Self-fulfilling crises in the Eurozone: an empirical test.
  Journal of International Money and Finance 34.
- Eaton, J. and Gersovitz, M. (1981). Debt with potential repudiation. Review of Economic
  Studies 48(2).
- Ferrucci, G. (2003). Empirical determinants of emerging market economies' sovereign bond
  spreads. Bank of England WP 205.
