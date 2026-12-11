# Capital that pays for its goods: who buys the pipeline's inputs, and how big is the order

Date: 2026-12-11. Issue #534 (first of the two steps decided on #1094). Feeds RFC 0449.

## Question

The capital switch (ADR 0204, RFC 0351, ADR 0366) has two stock-flow defects. Its pipelines are
"fully filled": system 234 advances every stage as if the goods it needs were there, while no one
buys them. And the goods that would build the capital are already bought, by the pops' fixed
investment shares (ADRs 0301 to 0306), and consumed on arrival. Capital therefore appears from
nothing while the economy spends the same money on goods that vanish. #1094 decided to fix both
before the switch is wired into a run: the pipeline's goods demand replaces the fixed investment
share, and the fill comes from goods delivered. Two questions follow. Who buys the goods and with
what money, so that every unit of capital is a unit of goods bought and paid? And how large is
each enterprise's order until the 7.4 logit exists, so that turning the switch on does not move
the economy's level?

## Literature

Stock-flow consistent models (Godley and Lavoie 2007, *Monetary Economics*, chapters 7 and 11)
close investment the same way at every scale: firms buy the capital goods, pay from retained
earnings first and credit second, and the households' saving is the other side of the firms'
retained earnings. The agent-based models built on that accounting do the same per firm: Dosi,
Fagiolo and Roventini (2010, JEDC 34(9)) finance each firm's investment from its net worth before
bank credit; Caiani, Godin, Caverzasi, Gallegati, Kinsella and Stiglitz (2016, JEDC 69) have
consumption-goods firms buy capital goods from capital-goods firms out of retained profits and
loans, with households saving the rest of their income; Assenza, Delli Gatti and Grazzini (2015,
JEDC 50) use the same order. Section 7.4 of the design says the same: investment is "financed
from retained earnings, bank credit, bonds and equity". Time to build (Kydland and Prescott 1982,
Econometrica 50(6); Koeva 2000, "The Facts about Time-to-Build", IMF Working Paper 00/138, for the lags) makes the goods demand of a project
spread over its stages, which is what the pipeline's goods demand (ADR 0204) already computes.

None of these keeps a household demand for investment goods beside the firms' purchases: a
household that bought investment goods and a firm that bought them too would pay for the same
capital twice.

## Evidence

All runs are on the econ crate's toy world with a three-demander split (`invest_world`: gov 15%,
investment 50% of goods 5 and 6 and 5% of the rest), capital k = 3 stages, mean time T = 6
months, depreciation 0.005 a month, permit lag 1, 240 ticks, switch on against off from the same
state. Real output is the sum of `output`, the price sum the sum of posted province prices.

**Rescaling the other demanders inflates prices.** The first design kept the investment share
out of pop spending and rescaled household and government demand by 1/(1 - s) so that pops still
spent their whole money. Pops then spend M and firms spend about sM on top: nominal demand rises
by 1/(1 - s), and the price level rose by about 10% within the first two years, with real output
unchanged. Rejected.

**Pops saving the share is the stock-flow answer.** With pops spending (1 - s)M and keeping sM,
and enterprises buying the pipeline goods from their own cash, nominal demand is the same as with
the switch off. Real output on/off stays within 0.9969 to 1.005 over 240 ticks; the posted price
sum on/off lies between 1.004 and 1.024 and is stable after about 48 ticks; the price level reads
1.076 on against 1.043 off at tick 216. The capital stock holds at K/K0 = 1.0001 and work in
progress at 5.0 times the monthly order, the pipeline's steady state for T = 6 with one month of
permits. Investment is 5.52e8 a month against pop spending of 5.5e9, about 10%. Enterprise cash
dips below zero in ticks 1 to 5 while the investment goods' stocks build up, then stays positive.

**The order's base must be income, not money alone.** Ordering s times the pops' money balance
gave half the investment the pops had bought, because pops hold one month's money while the
economy's income also includes the wages paid during the month; the economy deflated by about 10%.
Ordering s times last tick's income fails at tick 0, where the income accounts are zero. The base
that matches the pops' spending at switch-on is their money plus this tick's wages, sum over
provinces of wage times employment.

**Split by surplus, mix at prices.** Splitting a country's order over its enterprises by base
gross operating surplus, (1 - s_L) times base value added, puts the investment where the capital
income is, which is what ADR 0366's value-added rule approximated; dividing each good's share by
the buyer price index at the enterprise's province makes one unit of capital cost one unit of
money at switch-on, so the goods drawn are worth the work the pipeline pays.

## Recommendation

1. Enterprises buy their pipeline's goods through their E3 input orders, pay at dispatch from
   their own cash, and system 234 draws the goods it needs from their stocks, filling the stages
   by the scarcest good. Pops keep their investment share unspent: it is their saving, matching
   the enterprises' retained earnings. Neither demand is rescaled.
2. Each country orders the sum of its investment shares times its pops' money plus this tick's
   wages, at switch-on, split over its enterprises by base gross operating surplus, with each
   enterprise's goods mix the investment shares over the buyer prices at its province. The order
   is fixed per tick until the 7.4 logit replaces it.

The fixed order is a stand-in, as ADR 0366's was. Data-state drift of the full pack with the
switch on is measured when the switch is wired into a run, the next step of #534, and reported
there as a measurement.
