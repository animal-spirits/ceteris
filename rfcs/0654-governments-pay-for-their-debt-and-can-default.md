# RFC 0654. Governments pay for their debt and can default

Status: accepted
Date: 2026-12-27
Design sections: 9.4, 17.1 (P21, P175, P176, P283, P284); money SPEC (Fiscal, Sovereign debt); amends RFC 0399 D2 and RFC 0043
Release: 1.0, P5b (#217, Branches G1 and G2)
Research: none of its own; the sources are read below

## Summary

A government pays the interest rate of 2000 plus what the policy rate has moved since (RFC 0609), however much it borrows, and always pays. This RFC adds a premium for debt above that of 2000 and for the mood of lenders, so spreads answer debt and stress (gate item 4 of P5b), and lets a government default: its lenders lose part of the debt and stay away for some years.

## Decisions

### D1. Where do the coefficients come from?

RFC 0399 D2 chose a logit of default onsets, with the spread the expected loss. It has run (#859): of 612 to 1,276 country-years only past defaults have an effect that is measured; debt and the balance have none, and reserves enter with the wrong sign. And the expected loss is a small part of what lenders ask: in the same countries spreads average 4.5% where 2.2% default a year and two thirds of the money is recovered (Uribe and Schmitt-Grohe 2017, Table 13.5).

- A. Published regressions of the spread on debt.
- B. The logit, with a debt term that the sample does not measure.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27; amends ADR 0490.
Row: ADR 1165

### D2. What is the premium of debt?

Dell'Erba, Hausmann and Panizza (2013), half-years from 1993 to 2012 with country and period effects, in basis points per point of debt over GDP a year before:

| Countries | Slope |
|---|---|
| 26 emerging ones, spread of dollar bonds | 4.47 (0.71) |
| Advanced ones that issue their own currency | 0.31 (0.17) |
| Advanced ones in the euro | 0.31 + 2.27 (0.46) = 2.57 |

A second panel, 66 emerging countries from 1990 to 2017 with one year apart, has 2 (1) (Johri, Khan and Sosa-Padilla 2020).

- A. A slope a class, on debt over GDP less that of the first month: emerging where GDP a head is below the World Bank's high-income floor (ADR 0700), as for the budget rule (ADR 1085); of the rest, those whose bank serves other countries too, and those with a bank of their own. The rate of 2000 holds the premium of the debt of 2000.
- B. One slope times the share of debt in foreign currency. In emerging countries that share is what the slope comes from (the same paper, Table 6), but the pack has no currency of public debt in 2000.

Recommendation: A, until the pack has the shares of B.

Decision: A, recommended, taken under the same rule, 2026-12-27.
Row: ADR 1166

### D3. What does stress add?

In years with a VIX above its mean emerging spreads are 1.07 (0.19) points higher (the same second panel).

- A. The premium that lenders everywhere ask (RFC 0620), in full, for the first two classes, and nothing for advanced countries with their own bank, whose debt lenders flee to. Between years above and below its average that premium differs by about 0.8 points in the model.
- B. Nothing.
- C. A factor of 1.4 on it, to meet the estimate. The year dummy is too coarse for a second digit.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-27.
Row: ADR 1167

### D4. Where is it on?

- A. Wherever governments and monetary policy are both on (`section.fiscal`, `section.monetary`), as the renewal of debt is (RFC 0609).
- B. A switch of its own.

Recommendation: A. The rate on public debt has one rule, and no stored result has both sections on.

Decision: A, recommended, taken under the same rule, 2026-12-27.
Row: none; part of ADR 1166

### D5. When does a government default?

Uribe and Schmitt-Grohe (2017, Tables 13.4 and 13.5): lenders asked 4.5% more of emerging countries than of the United States in years without a default, and 2.2% of the same countries defaulted a year. With 37% lost in a default (D6) the expected loss is 0.8%; the rest is what lenders ask for bearing the risk.

- A. By chance, a month's probability of which adds up over a year to P284 = 0.49 of the spread. The spread is the premium of D2 on all the country's debt, the mood of D3, and P283 = 2.5% for emerging countries, what is left of their 4.5% at the 44% of GDP that they owe on average (the same book, Table 13.3). A country that owes that much defaults with the frequency of the data.
- B. As the choice of a government that weighs the haircut against the years without credit (9.4 as written). It needs the state's own preferences, which come with P6.
- C. Above a debt limit. In the data countries owe 58% of output on average in the year of a default and 44% in all years (the same book, Table 13.3), too close for a limit.

Recommendation: A. The default that prices debt and the default that happens are then one, as 9.4 asks. Rich countries with their own bank never default: it can always make the money that they owe (the lender of last resort of 9.4).

Decision: A, recommended, taken under the same rule, 2026-12-27; amends ADR 0043.
Row: ADR 1168

### D6. What do lenders lose?

- A. P175 = 37% of the debt, the mean of 180 restructurings from 1978 to 2010 (Cruces and Trebesch 2013; 30% without those paid for by donors).
- B. A bargain on what the country can pay (ADR 0043), with creditors of several classes. The pack has neither the classes nor their claims in 2000.

Recommendation: A until the pack has the creditors. The loss falls on the holders of the debt (RFC 0622), at most what they hold.

Decision: A, recommended, taken under the same rule, 2026-12-27; amends ADR 0043.
Row: ADR 1169

### D7. How long do lenders stay away?

- A. Each month they come back with the same chance, after P176 = 5.1 years on average (Cruces and Trebesch 2013, 67 restructurings). With such a chance the median is 3.5 years; theirs is 3. Until then the government spends what interest leaves of its revenue.
- B. Longer after a larger haircut (their estimate: 2.3 years below 30%, 6.1 above). With one haircut for all there is nothing to tell apart.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-27; amends ADR 0043.
Row: ADR 1170

## Pass criteria

Fixed before the first run with the code.

1. The premium meets the table of D2 and the stress of D3, and reaches the whole debt at the speed of ADR 1066 (`spreads_respond_to_debt_and_stress`).
2. `debt_report`, members 0 to 3 for fifty years on the CI pack, every government owing 60% of GDP at first and with a balanced budget before interest: every run finishes. If any country's debt more than doubles over GDP with the premium and not without it, default lands with the premium, since that is what ends such a path in the data. (Member 0 showed it before D5 to D7 were written: Bulgaria, from 58% to 138%, against 79% without the premium.)
3. In those runs with D5 to D7, emerging countries default 1% to 4% of the time a year, no rich country with its own bank does, and no debt exceeds 200% of GDP.
4. No stored result moves.

## Results

CI pack, members 0 to 3 for fifty years, 27 December 2026. Every country has the same made-up government: it owes 60% of GDP at first and takes as much as it spends before interest.

| Countries | Number | Defaults | A year for each country that can borrow | Data |
|---|---|---|---|---|
| Emerging | 12 | 42 | 1.9% | 2.2% |
| Rich, with a shared bank | 12 | 17 | 0.7% | |
| Rich, with their own bank | 8 | 0 | 0 | |

1. **Met.** All six tests pass.
2. **Met.** Every run finishes. Bulgaria, which owed 138% of GDP in year 50 of member 0 with the premium alone, now owes 42% to 84%, after one default in each run.
3. **Met.** The largest debt is 105% of GDP (Spain, member 0). Some countries default more than once, Hungary three times in member 1.
4. **Met.** No stored result moves.

A government that spends 5% of GDP more than it takes before interest, for ever, ends in runaway inflation with the premium and without: in member 0 the interest on public debt passes 50% a year by year 30, and the ledger overflows after 28 and 31 years. The budget rule of RFC 0617 is too weak to close such a gap. A player can bring such a budget about, so it has an issue of its own (#1910).

## Known limits

- The premium answers debt as last month had it, not the debt that lenders expect.
- It is paid to the holders of the debt, who are the country's own savers (RFC 0622). In the data 80% of emerging public debt in the sample was owed abroad.
- The slopes come from dollar bonds in emerging countries. Debt in their own money may answer less.
- A country's class is fixed at its income of 2000.
- A default brings no fall of output of its own. In the data growth is about 2.5 points lower in its year (Borensztein and Panizza 2009, in the same slides). Here only spending falls.
- Banks lose nothing on public debt, since they hold none (#575). A country's own past defaults, the one term that #859 measures, do not count: the pack lacks them.
- No IMF lending. It is the open part of Branch G1.

## Spec changes

- 9.4: the premium, that the logit of ADR 0490 no longer sets it, and default. 17.1: P21's source and values; P283 and P284; P175 and P176 are set from the data, not calibrated, so four free parameters leave the count. money SPEC, Fiscal and Sovereign debt. specs/COUPLINGS.md: risk appetite to governments.

## Tests

`world/tests/rfc0654.rs`: the premium by class, for debt and for stress; the debt of the first month asks nothing; the premium reaches the debt as it is renewed; defaults come with debt and stress, at the frequency of the data for the average country; lenders come back after five years on average; a government that is shut out balances its budget; a default takes the haircut off the debt and is logged.

## References

- Cruces, J. and C. Trebesch (2013). Sovereign defaults: the price of haircuts. American Economic Journal: Macroeconomics 5(3).
- Dell'Erba, S., R. Hausmann and U. Panizza (2013). Debt levels, debt composition, and sovereign spreads in emerging and advanced economies. Oxford Review of Economic Policy 29(3). Read in Harvard CID working paper 263, Tables 2, 3 and 6.
- Johri, A., S. Khan and C. Sosa-Padilla (2020). Interest rate uncertainty and sovereign default risk. McMaster University, Department of Economics, working paper 2020-13. Table 4.
- Uribe, M. and S. Schmitt-Grohe (2017). Open Economy Macroeconomics, chapter 13. Read in the authors' slides, Tables 13.4 and 13.5.
