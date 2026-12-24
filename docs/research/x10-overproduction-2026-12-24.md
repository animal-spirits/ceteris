# Border x10: small industries that keep producing for full warehouses (#985)

Status: measured 2026-12-24 on main 8e2490b2 with the banks of RFC 0591, the calibrated CI pack, `benchmark::world`, border costs raised in month 0, default price rule.
Continues [the money of the excess demand](x10-anchor-off-money-2026-12-04.md) (#975). The spikes were env-switched edits, not committed. Decided in RFC 0592 (ADRs 1030, 1031).

## Question

#975 found that a border shock leaves pops with debts they never repay, and spendable money that grows as fast. #985 took missing credit limits to be the cause and waited for banks.
Banks (RFC 0589) and firm exit (RFC 0590) now run. Do they end the runaway, and if not, what does?

## Mechanism

1. Banks and firm entry and exit do not end it: the world price index at border x10 reaches 57 times its start after 600 months with them and 39 times without.
2. The debt sits in few places. At x2, Slovenia and Malta hold 99% of the world's household debt; at x10 Slovenia, 0.1 to 0.2% of world output, owes 1.2 to 1.95 times the world's
   starting money.
3. Both have an industry that was almost nothing in 2000 and has close to constant returns, its labour share at the 0.95 clip: Slovenia's refined fuels, Malta's good 6. Behind higher
   borders Slovenia's grows about 470 times over.
4. The price gain of a market is capped by its stability limit at the base (ADR 0263), here at 0.0027 a month. With 60 to 99% of output unsold the price falls by about 0.2% a month.
5. When production stops, orders exceed the month's supply and the gap (D - Q) / Q raises the price again, with months or years of sales still in stock. kappa2, which reads the stock, is 0 by default.
6. The province market pays for all output on delivery and passes its losses to the country's pops (ADR 0112), who go into debt. The producers' wages and purchases are spendable money
   elsewhere.

So the cause is a price that does not respond to a glut. Credit only carries it.

## What was tried

| Variant | Result |
| --- | --- |
| Banks, firm entry and exit | Same runaway |
| E3 package (pay on sales) | World output goes to 0 within 150 months |
| Pay on sales, a credit line of 3 months' sales, monthly write-offs | World output collapses, at x2 too |
| Households in debt go on buying from 50, 90 or 100% of income | No change |
| Cap on output in overstocked markets | Payments overflow the ledger |
| Producers paid for the share that sells | Payments overflow the ledger |
| Price gain of 0.05 or 0.2 in the overstocked cells | No better: the flow turns positive when production stops |
| kappa2 of 0.05 or 0.2 | No better: capped by the same stability limit |
| Currencies with floating rates | Lower index, the debt still grows without limit |
| Industries without a base left out | No effect: these have a small base, not none |
| **Markdown while stock is far above target** | **The debt stops growing** |

## Evidence for the markdown

- Speed. Kim (2021, QJE 136) compares US producers by their banks' exposure to Lehman's failure. The most constrained tenth sold off stock and priced 15 to 18 percentage points below the least constrained;
  prices fell in the first two quarters. The middle, 16.5 points over 6 months, is 0.0275 a month.
- Low end. New US cars lose 9.2% a year over the model year, about half of it to control stock (Copeland, Dunn and Hall 2005, FEDS 2005-25): 0.0077 a month.
- Ordinary variation of stock says little about gluts: one standard deviation more cars on a dealer's lot lowers prices by about 1% (Zettelmeyer, Scott Morton and Silva-Risso 2006, NBER 12177).
- Threshold. The ratio of stock to sales of US business had a median of about 1.39 months from 1992 to 2026 and peaked at 1.74 in April 2020, 1.25 times the median (Census, FRED ISRATIO).
  Twice the target is outside anything a whole economy has shown. No source measures where single sellers start to mark down, so P224 = 2 is a choice.

## Results

Index is the world price index over its start; output is at starting prices over month 1; debt is households' negative balances over the starting money stock.

| Border | Month | Index off | on | Output off | on | Debt off | on |
| --- | --- | --- | --- | --- | --- | --- | --- |
| x10 | 60 | 1.93 | 1.78 | 0.892 | 0.920 | 2.58 | 2.09 |
| x10 | 200 | 7.10 | 3.53 | 0.992 | 0.967 | 4.19 | 1.26 |
| x10 | 400 | 17.5 | 2.34 | 0.978 | 0.978 | 14.3 | 0.68 |
| x10 | 600 | 39.3 | 2.09 | 0.986 | 0.988 | 36.1 | 1.02 |
| x10 | 900 | not run | 2.47 | | 0.986 | | 1.45 |
| x10 | 1,200 | | 2.91 | | 0.985 | | 1.76 |
| x2 | 60 | 1.111 | 1.058 | 1.013 | 1.011 | 0.16 | 0.01 |
| x2 | 200 | 1.324 | 1.086 | 1.013 | 1.012 | 0.27 | 0.02 |
| x2 | 500 | 1.509 | 1.096 | 1.013 | 1.014 | 0.41 | 0.07 |

The x10 run completes 1,200 months. With banks and firm entry and exit on it does too, index 3.59, debt 1.75. Without the rule x10 was run to month 600; on earlier commits it stopped
in months 409 to 509 with a payment past the ledger (#975).

Sensitivity at x2, month 150 (off: index 1.256, debt 0.23):

| P223 | P224 | Index | Debt |
| --- | --- | --- | --- |
| 0.0275 | 2 | 1.082 | 0.03 |
| 0.0077 | 2 | 1.108 | 0.02 |
| 0.055 | 2 | 1.088 | 0.04 |
| 0.0275 | 1.5 | 1.076 | 0.04 |
| 0.0275 | 4 | 1.095 | 0.02 |

## What stays open

- At x10 the index and households' debt still swing between 2.1 and 3.6 and 0.7 and 1.8 over decades, and rise again after month 700. Spendable money and the index stay correlated (0.53 from month
  100 on), as they should where only prices clear markets; neither grows without limit in 100 years.
- Pops with negative balances still never repay. That is the debt that remains.
- The full 2000 pack has not been run with the rule. Its tiny industries are more numerous.
