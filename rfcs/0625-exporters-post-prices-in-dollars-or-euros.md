# RFC 0625. Exporters post prices in dollars or euros and seldom change them

Status: accepted
Date: 2026-12-25
Design sections: 8.8, 15.7, 17; trade SPEC and econ SPEC (Currencies)
Release: 1.0, P5a (#1847, #213)
Research: none of its own; the sources are read below

## Summary

DESIGN 8.8 decided a thin layer of posted export prices and it was never built: a buyer abroad pays the exporter's price at home at the day's exchange rate, so import prices follow currencies at once and in full. This RFC builds it. Each country posts an export price per traded good in dollars or in euros, a ninth of a year's worth of them, 9%, is brought back to the price at home every month, and the exporter keeps or bears the difference in between. The switch is `section.export_prices`, off by default.

## Evidence

How often export prices change:

| Source | What | Change |
|---|---|---|
| Gopinath and Rigobon (2008) | United States import prices, micro data of the BLS, 1994 to 2005 | 9% a month; median price lasts 10.6 months |
| The same | United States export prices | 7% a month; 12.8 months |

What they are priced in:

| Source | What | Share |
|---|---|---|
| Gopinath and Rigobon (2008) | United States imports, exports, in dollars | 90%, 97% |
| Boz et al. (2020), ECB WP 2456 | World exports in euros, against the share that goes to the euro area | 46% against 37% |
| The same | Non-commodity exports in dollars, against the share that goes to the United States | 23% against 10% |

What reaches the buyer:

| Source | What | Pass-through |
|---|---|---|
| Gopinath (2015) | United States imports priced in dollars, in the quarter and after two years | 0.3%, 20% |
| The same | Those priced in other currencies | close to all of it, at once and after two years |

## Decisions

### D1. What is posted, and how does it change?

Options:

- A. A mean posted price per exporting country and traded good. A share P266 = 0.09 of it moves to the price at home each month. That is what the mean of many exporters does when each draws its month of change by the hazard of 8.8 and all have the same price at home.
- B. A posted price per enterprise with its own draw. Enterprises here are one per province and good, so a draw would move a whole industry at once, and noise would replace the mean.
- C. A posted price per pair of countries. A country's exporters then price each market apart, which the sources above don't measure.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1103

### D2. What does a changed price go to?

Options:

- A. The price at home at the day's rate, in full.
- B. Part of the way: exporters that compete with others at the destination hold their markups down. In the data goods priced in dollars pass a quarter of the move even once they change. This is the Kimball markup of P59 (ADR 0030), which is 1.x, and 25 fixed unit pass-through for 1.0.

Recommendation: A. What stops short in the long run is then what the model's own markets do to prices at home.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1103

### D3. Who gets the difference?

Options:

- A. The exporter. The posted price over the price at home at the day's rate is a markup on what crosses the border: buyers abroad choose and pay with it, and the seller's market is paid it. It is an export tax that the exporter keeps, and at a markup of 1 every amount is bit for bit the old one.
- B. The importer's merchants. There are none.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1104

### D4. Which currency?

Options:

- A. The dollar or the euro, meaning the numeraire and the currency with the next largest output. A country that has one of them uses it. Any other uses the one whose countries buy more from it, by the trade kernel at the opening prices. An entrant to a currency that others price in prices in it too.
- B. The dollar for all. The euro's share above rules it out.
- C. Shares by country from the data of Boz et al. (2020). Better, and possible later: the table is not in the pack, and a mix of two currencies per country needs a second posted price.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1105

## Results

On the CI pack, 2026-12-25.

How much of a dollar 10% dearer reaches import prices, in the buyer's currency (`pass_through`, the configuration of the P5a gate):

| | Month 1 | 3 | 6 | 12 | 24 |
|---|---|---|---|---|---|
| Into the United States, priced in dollars | 0.10 | 0.27 | 0.48 | 0.70 | 0.87 |
| Into the United States, priced in euros | 1.06 | 1.01 | 0.94 | 0.81 | 0.73 |
| From the United States into the euro area | 1.00 | 0.99 | 0.95 | 0.82 | 0.52 |
| Without the layer: into the United States | 1.10 | 0.91 | 0.88 | 0.80 | 0.72 |
| Without the layer: from it into the euro area | 1.00 | 0.90 | 0.73 | 0.57 | 0.22 |

At first the gap between goods priced in dollars and in other currencies is that of the data. After two years it is gone where the data keep it, 20% against nearly all, for want of D2 B.

The rate-shock score of the P5a gate with the section on top (32 members) meets every criterion: the currency 2.31% dearer in month 0, output 0.80% lower at its trough in month 10 (0.85% without), 0.31% lower over months 6 to 24, prices 0.16% lower over months 24 to 48.

The effect of 1% of GDP more purchases in the United States after a year is 0.15 of the cost where everyone has work, 0.29 in the steady economy and 1.34 in the slump (0.15, 0.17 and 1.27 without).

**It makes swings larger that are already too large.** Over 20 years with banks, homes and firms that come and go, member 3 has inflation in the United States between -13% and 19% a year without the section and between -32% and 51% with it, and 23 housing crises against 5. The data have it between -0.4% and 3.8%. Trade steadies a price level that runs off, and with posted prices it takes a year longer. Members 0 to 2 stay as calm as before. The cause of the swings is older than this RFC (#1848), so the section stays out of the configuration of the gate until they are gone.

## Known limits

- Every good of a country is priced in one currency, and oil and other raw materials change price as seldom as the rest. In the data raw materials trade at prices that move daily, in dollars.
- Prices at the shop don't lag more than those at the border. In the data a tenth of a point or less reaches United States consumer prices.
- A posted price has no trend in it: where prices at home rise by a steady 1% a month, export prices trail by about 10%.
- D2 A passes a move on in full in the long run.

## Tests

1. A posted price closes 9% of its gap to the price at home each month, and moves with its currency at once.
2. A markup at the border equals an export tax of the same size that the exporter keeps; a markup of 1 changes no bit.
3. A currency that rises by a quarter cuts its country's exports by a tenth in the first month and about half in a year, where they fall by 70% at once without posted prices.
4. The first month is bit for bit the same with the section on.
5. A run resumes from its snapshot.
6. A country that enters a currency union converts its posted prices.

## Spec changes

- 8.8: the layer as built (ADRs 1103 to 1105).
- 15.7: the frequency of posted export prices is an input, P266; pass-through by invoicing currency is report-only on the CI pack.
- 17.1: P266.

## References

- Boz, E., C. Casas, G. Georgiadis, G. Gopinath, H. Le Mezo, A. Mehl and T. Nguyen (2020). Patterns in invoicing currency in global trade. ECB Working Paper 2456.
- Gopinath, G. (2015). The international price system. Jackson Hole Symposium, Federal Reserve Bank of Kansas City.
- Gopinath, G. and R. Rigobon (2008). Sticky borders. Quarterly Journal of Economics 123(2).
