# RFC 0582. Switching fuel taxes on: `econ_energy_wedges` and `section.energy_policy`

Status: accepted
Date: 2026-12-24
Design sections: 9.6, 16; money SPEC (Fiscal state, Fiscal start)
Release: 1.0, P5a (#629, #949 table 13, #1216)
Research: [The energy wedge on one destination basis](../docs/research/energy-wedge-destination-basis-2026-12-11.md); sources below

## Summary

System 233 charges a tax, or pays a subsidy, on each unit of fuel bought in a country. No run could
switch it on: the pack had no rates for 2000, and a rate added on top of the base prices would have
acted as a new tax on the first day. This RFC builds the table, decides what a rate means at the
start, and adds `section.energy_policy`.

## Decisions

### D1. What does the pack hold?

RFC 0494 (ADR 0746) named the prices: the World Bank's pump prices of gasoline and diesel, from GTZ's
survey of November 2000, 199 economies.

Options:

- A. `econ_energy_wedges`, one row a country: `fuels`, fuel taxes less fuel subsidies over GDP. The tax
  on a litre is the pump price, less the VAT in it at the rate of `vat_rates_2000.toml`, less the
  untaxed price of the same survey (Brent plus refining and distribution: 32 US cents for gasoline, 30
  for diesel). It is multiplied by the litres of each fuel used in 2000 (EIA, International Energy
  Statistics, motor gasoline and distillate) and divided by GDP. A country without both prices or
  without use takes its donor's ratio by P2's rule, flagged. The CI subset takes the mean by GDP.
- B. Rates per litre. The run's goods have no litres: its fuel good also holds crude oil and gas.
- C. Excise receipts by product. The OECD's cover its members, and WDI's have no split by product.

Recommendation: A, an amount over GDP like the other fiscal tables (ADR 0883), so the run turns it
into a rate on its own purchases.

Known limits: all distillate counts as road diesel, though part of it heats homes at a lower tax, and
the sales tax on fuel in countries without a VAT stays in the fuel tax. Crude oil, natural gas and
electricity get no wedge: no source prices them by country in 2000. With the ten goods, the tax on
refined fuels falls on purchases of the whole oil and gas good.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0999

### D2. What is a price below the untaxed one?

Oil exporters sold fuel at home far below its export value. A wedge below zero makes the government
pay buyers the gap every month.

Options:

- A. The country starts at a wedge of 0 and the table keeps the ratio. The gap is income that the
  producer went without. The IMF (2013, paragraph 26) finds that oil exporters' subsidies are "often
  implicit, i.e., not explicitly recorded in the budget". The base prices are already the low ones, and
  where a budget does record the subsidy (Indonesia, Jordan and Malaysia, paragraph 7), the spending
  table already holds it.
- B. The government pays the gap. Its account would then run a deficit the tables of 2000 do not have,
  and buyers would receive money on top of the low price.

Recommendation: A. An edit that ends the subsidy is a tax from that start: buyers pay more and the
government collects it.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1000

### D3. What do buyers answer?

The base purchases were made by people and firms who already paid the tax. ICIO records them at basic
prices, with taxes on products apart, and the pack counts the taxes on a firm's inputs as part of its
value added (econ SPEC, value added convention), so a firm's calibrated margin holds the tax it pays.

Options:

- A. Each wedge has a base `t0`, what buyers paid in 2000. The buyer price is
  `p0 (p + t) / (p0 + t0)`, `p0` the base price: the price with tax now over the price with tax then,
  on the scale of the price index. At the start it is the market price, so nothing moves on the
  switch; with `t0 = 0` it is `p + t`, as before. The tax is still paid in full on every unit.
- B. The buyer price `p + t` with base purchases as they are: a tax the size of 2000's lands in the
  first month and fuel demand falls for no reason in the data.
- C. New demand weights and input coefficients at taxed prices: the same start for the price of a
  second calibration.

Recommendation: A, what ADR 0643 left for the day the rates of 2000 entered the base. Labour's wage
floor then reads the buyer price too, because its base price level now holds the same tax (#1216).

A country that joins another's currency keeps `t0`, which is in the money of the base prices.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Rows: ADR 1001 (amends ADR 0640), ADR 1002 (supersedes ADR 0643)

### D4. How does the section start?

Options:

- A. `section.energy_policy` opens the fiscal system with it, so it takes the place of `section.fiscal`
  and goes on after every other section. The wedge of a country is its fuel tax over the units of
  fuel bought in the run's first tick, found by repeating that tick four times because purchases answer
  the wedge a little where the first prices are not the base's. The excises then meet what is left of their receipts, and the
  spending shares are over what the taxes other than fuel's collect. Fuel taxes above all the excises
  of the revenue table are held to them, logged.
- B. The section after `section.fiscal`, which would have to invert the excises a second time.
- C. As A, with the total above the revenue table where fuel taxes exceed the excises, as ADR 0894 says.
  The pump-price estimate would then overrule recorded receipts.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1003 (amends ADRs 0884 and 0894)

## Tests, fixed before the code

1. A tax and a subsidy worked by hand from prices, VAT and litres; a country without a price takes the
   donor's ratio.
2. Base wedges leave every buyer price at the market's; a later rise moves it by the rise over the
   base price with tax.
3. On the CI pack the first tick collects each country's fuel tax within 1%, and fuel taxes and other
   excises together the table's excises within 1%.

Changed after the first run: the test also compared government spending with and without the fuel
taxes at 0.1%. It differs by 1.1% where fuel takes all the excises, because the shares divide by
revenue that no instrument collects as well. The bound is 1.5%, with the reason in the test.

## Not covered

No edit changes a wedge yet (#1781). The two price files are fetched once on the Mac
(`scripts/fetch_table_sources.py`, #949).

## Spec changes

- Section 9.6, money SPEC (Fiscal state, Fiscal start), section 16's pump price row.
- `specs/SWITCHES.md`: `section.energy_policy`; `specs/COUPLINGS.md`: the energy rows.

## Sources read

- GTZ (2001), Fuel Prices and Vehicle Taxation: https://transformative-mobility.org/wp-content/uploads/2026/07/2001_giz_gtz_2001_fuel_prices_and_vehicle_taxation1.pdf
- EIA, International Energy Statistics bulk file: https://www.eia.gov/opendata/bulk/INTL.zip
- IMF (2013), Energy Subsidy Reform: Lessons and Implications: https://imf.org/~/media/external/np/pp/eng/2013/012813.ashx
