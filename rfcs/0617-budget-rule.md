# RFC 0617. Budgets that answer debt and the output gap

Status: accepted
Date: 2026-12-25
Design sections: 9.6, 17.1 (P251, P252); money SPEC (Fiscal); builds the primary-balance row of RFC 0210
Release: 1.0, P5a (#1829)
Research: none of its own; the sources are read below

## Summary

RFC 0210 decided that a government's primary balance follows a rule estimated on data. Until now a government spent a fixed share of the month's revenue (ADR 0361). When output fell, revenue and spending fell together, the deficit never grew, and spending made the slump worse. This RFC builds the rule.

## Decision

### D1. What does the primary balance answer?

Mendoza and Ostry (2008) estimate it on 22 industrial countries from 1970 to 2005 and 34 emerging ones from 1990 to 2005, with country effects:

| Per unit of | Industrial | Emerging |
|---|---|---|
| Output gap | 0.309 (0.055) | 0.090 (0.019) |
| Debt over GDP, last year's | 0.020 (0.012) | 0.036 (0.008) |

Options:

- A. `b = b_2000 + P251 gap + P252 (d - d_2000)`, `b` the primary balance and `d` the debt over GDP, with the industrial estimates for high-income countries and the emerging ones for the rest.
- B. One estimate for all 56 countries (0.155 and 0.036). It hides that rich countries let their deficits grow in a slump more than three times as much.
- C. Spending that keeps its level in real terms whatever output does. The primary balance would then move by revenue over GDP, 0.2 to 0.5, which emerging countries do not show.

Recommendation: A. A longer sample, 1951 to 2013, raises the answer to debt to 0.028 and 0.053 (D'Erasmo, Mendoza and Zhang 2016), inside two standard errors of those above. I found no output-gap estimates in what I could read of it, so both rows come from one source.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25; extends ADR 0361.
Row: ADR 1085

The month's GDP is its revenue at the reference rates over revenue's share of GDP in 2000, so the rule needs no measure of its own. Tax rates are held (ADR 0972), so spending makes the move, every category in proportion. The debt of the first month asks nothing. The output gap is the one that monetary policy reads (ADR 0686), for the country alone. A country is high-income where its GDP a head reaches the World Bank's floor of ADR 0700.

## Results

Measured 2026-12-25 on the CI pack with wages that adjust slowly, the household spending rule, monetary policy, currencies, exchange rates and capital on, and one made-up government in every country.

**A slump.** The made-up government takes 3% of GDP more than it spends and has no debt to pay interest on, so it drains the economy.

| Months | 12 | 24 | 36 | 48 | 60 | 84 |
|---|---|---|---|---|---|---|
| Employment over the labour force, spending by revenue | 0.95 | 0.85 | 0.74 | 0.67 | | |
| The same, this rule | 0.94 | 0.85 | 0.79 | 0.76 | 0.79 | 0.81 |

Without the rule employment is still falling after four years. With it the fall stops in the fourth and turns.

**A multiplier.** Government purchases of 1% of GDP more in the United States, output after twelve months over the money spent:

| State of the economy | Employment before | Multiplier |
|---|---|---|
| Busy: a deficit of 5% of GDP, inflation of 5% | 0.98 | 0.2 |
| Steady: a balanced budget | 0.95 | 0.4 |
| Slump: the policy rate at 0 | 0.79 | 1.6 |

In the record of the United States from 1889 the multiplier is 0.7 to 0.96, and Ramey and Zubairy (2018) find no difference by slack or with the policy rate at 0. Auerbach and Gorodnichenko (2012), as they report them, find 1.65 in recessions over two years and 0.1 in expansions. The order of the model is that of the second pair of estimates; its steady state is below the first.

## Known limits

- The slump multiplier keeps growing past a year, to 3.6 after two, above every estimate here. Households there spend what they earn, and enterprises keep staff whose output goes unsold.
- The rule holds the primary balance of 2000 for good where debt and output do not move, also for countries that had an unusual year.
- The debt of 2000 is not in the accounts yet (#1657), so `d` starts at 0.

## Tests

1. The first month asks nothing. A gap of -10% and 20% of GDP more debt move the balance as estimated for each group, and spending stops at 0.
2. In a run whose employment is cut by a fifth, each government spends more than its share of revenue by the rule.
3. The rule and the debt it started from survive a snapshot.
4. On the CI pack a dollar of purchases adds less to output in a busy economy than in a steady one, and less there than in a slump. P5 PLAN C2 asked for the order of Ramey and Zubairy, who find none.

## Spec changes

DESIGN 9.6 and 17.1, money SPEC (Fiscal), row 1085, parameters P251 and P252, P5 PLAN C2. The fiscal section of a snapshot takes a new tag. The fiscal system is off by default, so no golden moves. RFC 0615's output figures are measured again.

## References

- Auerbach and Gorodnichenko (2012), Measuring the output responses to fiscal policy, as reported in Ramey and Zubairy (2018), Section 4.4.
- D'Erasmo, Mendoza and Zhang (2016), What is a sustainable public debt?, NBER Working Paper 21574.
- Mendoza and Ostry (2008), International evidence on fiscal solvency: is fiscal policy "responsible"?, NBER Working Paper 12947.
- Ramey and Zubairy (2018), Government spending multipliers in good times and in bad, NBER Working Paper 20719.
