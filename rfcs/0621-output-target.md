# RFC 0621. Enterprises that produce what they expect to sell

Status: accepted
Date: 2026-12-25
Design sections: 7.3, 8.2, 17.1 (P261); econ SPEC (Labour), trade SPEC (Price rule)
Release: 1.0, P5b (#1839)
Research: none of its own; the sources are read below

## Summary

Section 7.3 has an enterprise forecast its demand and set an output target from the forecast and the stock it wants. Neither is built: an enterprise hires for the output that pays best at the posted price, and demand reaches output only as that price moves. When demand falls by half a percent, output falls by a sixth of that and unsold goods pile up for a year and a half. In the record it is the other way round: firms run down
their stocks in recessions, and that accounts for 76% to 87% of the fall of United States output from peak to trough (Worthington 1998; Blinder and Maccini 1990). This RFC builds the target.

## Decisions

### D1. For what output does an enterprise hire?

Options:

- A. The lesser of what pays best at the price, as now, and what it expects to sell: the orders it expects at its market, and part of the gap between the market's stock and its target. Expected orders take in P226 = 60% of the news in a quarter, the forecast gain of the order rule (RFC 0598). P261 = 35% of a gap of stock closes in a quarter. A good without a stock is made to order. This is the output of a firm that cannot sell all it wants
  at the going price (Barro and Grossman 1971), the case that section 7.3 describes, and it adds one number.
- B. Expected sales alone, as in the models that 7.3 cites. An enterprise would then make goods at a loss.
- C. A stock term in the price rule (kappa2, off by default). Output would still follow the price alone, and the term lies outside the stable region for most goods (trade SPEC).

P261: in 1981 to 1991 United States factories closed 37% of a gap of finished goods in a quarter, shops 47% and wholesalers 20%, up from 9%, 28% and 14% before (Becker and Stanley 1992, Tables 1 and 2). 35% is the mean of the later three.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1093

### D2. What lowers prices when output stops at sales?

The price rule moves a price by the gap between orders and output. With D1 output follows orders, the gap closes, and prices stop falling while workers stand idle. In a small world without this decision, output was still falling by 1% a quarter after three years, with a central bank whose rate was at zero.

Options:

- A. The rule reads, for output, what the enterprises would make in the month if they could sell it. A firm that would gladly sell more at its price has a reason to lower it. Of Austrian firms asked how they answer a fall in demand, 43% make less, 51% take a smaller margin and 24% lower prices (Kwapil 2009, Table 1), so both answers belong.
- B. Leave the rule. Slumps then do not end by themselves.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-25.
Row: ADR 1094

The switch is `section.output_target`, off by default.

## Results

On the CI pack, 2026-12-25, without and with the section, on the build with RFCs 0619 and 0620.

A point on the premium of every lender from month 36 of a calm run: world output is 0.12% lower at its lowest, after 18 months, and 0.08% without the section. It then overshoots by 0.13% after three years as stocks are filled again (0.02% without). Markets still pile up stock, 2.5% more after 18 months: most of them hold less than their target at the start, so the limit binds in some markets only.

A purchase of 1% of the largest country's GDP for a year (`spending_multiplier`), and the end of one that had lasted a year, over its cost:

| Share of labour at work | More, without | More, with | Less, without | Less, with |
|---|---|---|---|---|
| 0.98 | 0.18 | 0.18 | 0.17 | 0.17 |
| 0.95 | 0.55 | 0.37 | 0.21 | 0.20 |
| 0.80 without, 0.74 with | 1.49 | 1.06 | 1.47 | 2.48 |

With the section a cut in a slump costs more than twice what a rise adds. Barnichon, Debortoli and Matthes (2021) find the same signs in the United States: cuts cost more than their size, most of all with slack, and rises add less than theirs. In the steady economy both stay below what they find.

Twenty years of members 0 to 3 (`crisis_report`) all finish:

| | Without | With | Data |
|---|---|---|---|
| Banking crises started | 1 | 5 | 58 |
| Currency crises started | 1 | 0 | 0 |
| Housing crises started | 8 | 31 | 112 |
| Credit, median fall | 1.2%, 2.5%, 0.8%, 8.0% | 0.8%, 3.6%, 0.9%, 14.5% | 4.0% |
| House prices, median fall | 1.6%, 4.8%, 6.3%, 4.0% | 1.4%, 7.7%, 6.4%, 14.0% | 6.0% |

Counts add up the four runs; the data column is what 32 countries would have in 80 years at the rates of the record. Nearly all the new crises are in member 3, whose falls are now more than twice those of the data. The other three stay too calm.

The rate-shock score (P5a, 32 members, a surprise rise of 1 point in the United States) meets every criterion with the section on, with nearly twice the depth: output is 0.40% lower at the trough, in month 14 (0.23% and month 11 without), and prices are 0.17% lower after four years (0.12%), 0.25% at their lowest.

Not taken up: enterprises that keep part of their cash and smooth what they pay their owners (#1838). Alone it moves the response to dearer risk from 0.08% to 0.10%. With this section the steady economy above loses a third of its jobs in three years, since the money that enterprises keep is neither spent nor lent.

## Tests

1. A quarter closes P226 of a lasting change of orders and P261 of a gap of stock.
2. A stock of unsold goods costs jobs the next month; without the section it does not.
3. A slump in a world with a central bank ends.
4. The state survives a snapshot.
5. The response to dearer risk, the spending multiplier, the rate-shock score and the crisis report.

## Spec changes

- 7.3, 17.1 (P261); econ SPEC, trade SPEC, SWITCHES.

## References

- Barnichon, R., D. Debortoli and C. Matthes (2021). Understanding the size of the government spending multiplier: it's in the sign. Federal Reserve Bank of San Francisco working paper 2021-01. The abstract.
- Barro, R. J. and H. I. Grossman (1971). A general disequilibrium model of income and employment. American Economic Review 61(1).
- Becker, D. M. and S. Stanley (1992). Evidence of improved inventory control. Federal Reserve Bank of Richmond, Economic Review, January/February.
- Blinder, A. S. and L. J. Maccini (1990). The resurgence of inventory research: what have we learned? NBER working paper 3408.
- Kwapil, C. (2009). Responses of Austrian firms to a decline in demand: results of a company survey. Oesterreichische Nationalbank, Monetary Policy and the Economy Q2/09.
- Worthington, P. R. (1998). The increasing importance of retailers' inventories. Federal Reserve Bank of Chicago, Economic Perspectives. Third quarter.
