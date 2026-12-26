# RFC 0615. Less credit, less investment

Status: accepted
Date: 2026-12-25
Design sections: 7.4, 9.11, 17.1 (P249, P250); money SPEC (Banks)
Release: 1.0, P5b (#575)
Research: none of its own; the sources are read below

## Summary

Enterprises aim for a fixed debt per unit of capital, whatever a loan costs (ADR 1040), and one that loses credit pays from its cash and invests as before. So a point more capital asked of every bank took 0.06% off lending where the models of central banks have 1.4% (RFC 0610), and a run on every bank of a country left its investment where it was (RFC 0608).
This RFC makes debt answer the price of loans, and investment answer the credit that banks withhold.

## Decisions

### D1. What does a dearer loan do to debt?

The Macroeconomic Assessment Group (2010, Table 1) gives the medians of its models for a point more capital, phased in over four years: loan rates 15.4 basis points higher and loans 1.4% lower after 18 quarters, 16.1 and 1.9% after 32. Output is then 0.16% and 0.10% lower, which explains that much of the fall. Enterprises close 25% of the gap to
the debt they aim for in a year (P225), so 49% and 81% of the change in it has arrived by then. The debt they aim for falls by 16.6% and 13.8% per point on the loan rate.

Options:

- A. The debt that an enterprise aims for is its 2000 ratio to capital times `exp(-P249 q)`, `q` what its banks add to their loan rate for want of capital, P249 = 15.
- B. The same on the whole loan rate. The policy rate moves with expected inflation and with demand, so its effect on debt is a different estimate.
- C. The estimates from single banks or markets. In the United States loans fall by 10.9% where the banks of a market raise their rates by 0.1 points (Diamond, Jiang and Ma 2023), since borrowers go to other lenders. A country's enterprises cannot.

Recommendation: A. The rates and the loans come from the same models as P222.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25; extends ADR 1040.
Row: ADR 1082

### D2. What does an enterprise do without the credit?

Firms of the United States whose banks lost on their securities from 2021 to 2023 found no other lender. For each dollar of debt they lost they took 33 cents off investment in fixed assets and 33 cents off their cash (Greenwald, Krainer and Paul 2024). Bank supply explains about 40% of the variance of aggregate investment in Japan from 1990 to 2010 (Amiti and Weinstein 2013)
and 20% to 40% in Portugal from 2005 to 2013 (Amador and Nagengast 2016).

Options:

- A. Each month the model compares an enterprise's loan with the one it would have had at its banks' usual rates, all it asked for lent and nothing called. What the gap grew by in a quarter is credit withheld, and P250 = 0.33 of it comes off the next quarter's orders. As the gap closes, orders rise by the same rule, to twice the plan at most.
- B. Investment falls one for one with credit. That is three times the estimate.
- C. Only where the enterprise has no cash (ADR 1043, as now). In a run few are overdrawn, and orders do not fall.

An enterprise that ends a month overdrawn still cuts its orders by what it could not pay (ADR 1043). It makes the larger of the two cuts, since one lost dollar can cause both.

Recommendation: A. It covers the three ways that a bank withholds credit: a higher rate, no capital to lend against (ADR 1042), and loans called after a run (ADR 1064).

Decision: A, recommended, taken under the same rule, 2026-12-25.
Row: ADR 1083

## Results

Measured 2026-12-25 on the CI pack from month 13 of a calm run, with wages that adjust slowly and unemployment (`EconParams::default`), the household spending rule, monetary policy, currencies, exchange rates, capital, entry and exit, banks, housing and governments on, and US bank terms in every country. Each figure is against the same run without the shock. The columns "before" are the same code with P249 and P250 at 0.

A point of buffer in every country, set at once:

| Quarters after | Loans | Investment orders | Output | Loans before | Orders before | Output before | Loans, MAG |
|---|---|---|---|---|---|---|---|
| 4 | -0.61% | -0.15% | -0.022% | -0.00% | -0.04% | -0.014% | |
| 18 | -1.57% | -0.09% | -0.016% | -0.06% | -0.07% | -0.011% | -1.4% |
| 32 | -1.38% | -0.00% | -0.009% | -0.14% | -0.04% | -0.008% | -1.9% |

A run on every bank of every country, P234 of the deposits that fund loans to enterprises:

| Months after | Loans | Investment orders | Output | Orders before | Output before |
|---|---|---|---|---|---|
| 3 | -11.3% | -11.2% | +0.01% | -2.7% | +0.01% |
| 9 | -9.7% | +1.2% | -0.22% | +0.4% | -0.16% |
| 18 | -7.7% | +0.7% | -0.03% | +0.2% | -0.00% |
| 36 | -4.9% | +0.3% | +0.03% | +0.0% | +0.03% |

**Measured again with the budget rule of RFC 0617 (2026-12-25).** The runs above started from an economy that the made-up government had overheated: 98% of the labour force had work and prices rose 7% a year. From month 37 of a run with a balanced budget and the rule, where 95% has work and prices are flat:

| | Loans | Investment orders | Output |
|---|---|---|---|
| Buffer, 4 quarters after | -0.58% | -0.21% | -0.015% |
| Buffer, 18 quarters | -1.60% (MAG -1.4%) | -0.25% | -0.024% |
| Buffer, 32 quarters | -1.94% (MAG -1.9%) | -0.29% | -0.036% |
| Run, 3 months after | -11.3% | -11.4% | +0.05% |
| Run, 12 months | -9.1% | +1.9% | -0.23% |
| Run, 36 months | -5.5% | -0.1% | +0.11% |

A policy-rate rise of a point on the CI pack (`policy_shock_ci`, 32 pairs of runs, banks on) meets every target as before: output falls by 0.149% at its trough in month 10 (0.153% before; 0.1% asked), and lending is 0.012% lower over years 2 and 3 (0.011%). The policy rate is not a price of banks' capital, so D1 leaves this path alone.

## Known limits

- Output answers investment and spending too little. The models of the MAG lose 0.16% of output after 18 quarters where this one loses 0.024%. Government spending of 1% of GDP raises the output of the United States by 0.4% after a year (RFC 0617), below its record (Ramey and Zubairy 2018). A policy-rate rise of a point, scored at the P5a gate, is also near the low end of its range (0.149%, 0.1% to 3% asked).
- Large companies can issue bonds where banks withhold credit, and lose little; here every enterprise is like the small ones that cannot.
- Every country has the bank ratios of the United States, since the pack has no `econ_banks`.

## Tests

1. Where banks add a point to their loan rate for good, enterprises owe 3.6% less after a year and 13% less after ten, and what they do not owe is what the banks withhold. The neighbour's enterprises owe as before.
2. Lost credit takes P250 of it off the next quarter's orders, and credit that comes back adds as much.
3. A run on a bank lowers its country's orders in the next quarter.
4. The state survives a snapshot.

## Spec changes

DESIGN 9.11 and 17.1, money SPEC (Banks), rows 1082 and 1083, parameters P249 and P250. The banks section of a snapshot takes a new tag. Banks are off by default, so no golden moves.

## References

- Amador and Nagengast (2016), The effect of bank shocks on firm-level and aggregate investment, Bundesbank Discussion Paper 20/2016.
- Amiti and Weinstein (2013), How much do bank shocks affect investment?, NBER Working Paper 18890.
- Diamond, Jiang and Ma (2023), The reserve supply channel of unconventional monetary policy, NBER Working Paper 31693.
- Greenwald, Krainer and Paul (2024), Monetary transmission through bank securities portfolios, NBER Working Paper 32449.
- Macroeconomic Assessment Group (2010), Assessing the macroeconomic impact of the transition to stronger capital and liquidity requirements, final report, Bank for International Settlements.
- Ramey and Zubairy (2018), Government spending multipliers in good times and in bad, NBER Working Paper 20719.
