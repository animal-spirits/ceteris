# RFC 0620. One price of risk for the world

Status: accepted
Date: 2026-12-25
Design sections: 9.12, 17.1 (P256 to P260); money SPEC (Risk appetite)
Release: 1.0, P5b Branch G3 (#217)
Research: none of its own; the sources are read below

## Summary

Section 9.12 has one state for the world's risk appetite, with fat-tailed surprises, that answers policy in the United States and the losses of banks. Nothing in a run plays that part, and the model starts a seventh of the banking crises and an eighth of the house price busts of the record (RFCs 0614 and 0616): nothing makes credit dear everywhere at once. This RFC adds the premium that
lenders ask on top of the losses they expect, one number for the world. It moves the cost of capital, mortgage rates and how much enterprises borrow in every country.

## Decisions

### D1. How do its surprises move?

The excess bond premium of Gilchrist and Zakrajsek, kept up to date by the Federal Reserve Board, is what United States companies pay on bonds over the losses their lenders expect. In its 647 months from January 1973 to November 2026 its spread is 0.53 points; a month carries 0.90 of it into the next, and after 6 and 12 months 0.55 and 0.22 are left, near the 0.52 and 0.28 of a constant 0.90. The month's
surprises have a spread of 0.23 points and a kurtosis of 11.4, and wild months follow wild months: the squares of the surprises, in logs, covary by 1.37 a month apart and 0.61 a year apart.

Options:

- A. A premium that keeps P256 = 0.90 of itself a month, with normal surprises whose size itself moves: the log of the size keeps P258 = 0.93 a month, with a surprise of its own of P259 = 0.21. With P257 = 0.17 points in an ordinary month this gives the spread, the kurtosis and the memory above.
- B. The same with surprises of one size. A 1.6-point year such as 2008 would then come once in thousands of years.
- C. The months before 2000 only: 0.80 kept, a spread of 0.20 points, a kurtosis of 6.2. The sample is half as long and has no crisis like 2008, which the process has to be able to make.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1090

### D2. What moves it from inside?

Options:

- A. P260 = 0.52 of a surprise rise of the policy rate at the centre, the country with the largest value added, for as long as the surprise lasts: 13 basis points per 25 (Gertler and Karadi 2015, as cited in IMF WP/20/267, which finds 25). And in every other country, the premium that the centre's banks ask when they are short of capital (RFC 0591); at the centre those banks ask it themselves.
- B. Nothing. Section 9.12 asks for both.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-25.
Row: ADR 1091

### D3. Whom does it reach?

Options:

- A. Every country one for one: the cost of capital, mortgage rates and, by P249, the debt that enterprises aim for. Corporate spreads abroad rise nearly in step with those of the United States (Akinci, Kalemli-Ozcan and Queralto 2022).
- B. Each country by its own share of foreign debt. It needs the holdings that wait for a source (#575).

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-25.
Row: ADR 1092

The switch is `section.risk_appetite`, off by default, over the order rule of 7.4. The month's surprise goes to the event log.

## Results

On the CI pack, 2026-12-25, with the rate-shock gate's sections, the household rule, banks, entry and exit, housing and governments on, and United States bank terms everywhere.

A point on the premium, from month 36 of a calm run, falling back by P256 a month:

| Months after | Loans to enterprises | World output | United States output | Mortgages |
|---|---|---|---|---|
| 6 | -1.38% | 0.00% | +0.02% | 0.00% |
| 12 | -1.94% | -0.06% | -0.05% | -0.01% |
| 18 | -2.08% | -0.08% | -0.07% | -0.03% |
| 24 | -2.03% | -0.04% | -0.05% | -0.06% |
| 36 | -1.72% | +0.02% | -0.01% | -0.11% |

Three points take some three times as much. Lending answers; output answers little. Investment work falls by 1.2% at its lowest, and part of the money that enterprises then do not spend goes to their owners at once, who spend it (#1838).

Twenty years of members 0 to 3 (`crisis_report`), without and with the section. Counts add up the four runs, and the data column is what 32 countries would have in 80 years at the rates of the record (RFC 0614):

| | Without | With | Data |
|---|---|---|---|
| Banking crises started | 1 | 1 | 58 |
| Currency crises started | 1 | 1 | 0 |
| Housing crises started | 6 | 8 | 112 |
| Credit, median fall | 2.1%, 2.6%, 0.9%, 7.7% | 1.2%, 2.5%, 0.8%, 8.0% | 4.0% |
| House prices, median fall | 2.9%, 3.2%, 3.5%, 3.7% | 1.6%, 4.8%, 6.3%, 4.0% | 6.0% |

House prices fall further in three of four runs, and two more housing crises start. Banking crises stay as rare as before, so the price of risk alone does not make up the missing ones. The section stays off by default.

## Tests

1. A long run has the spread, the memory and the fat tails that the parameters imply.
2. The month's surprise is in the event log, and the state survives a snapshot.
3. The premium raises the cost of capital of every country alike; what the centre's banks ask reaches the others once.
4. A surprise rise of the policy rate at the centre raises the premium while it lasts; one elsewhere does not.
5. Enterprises owe less after a rise of the premium.
6. The section is refused by name without the order rule.

## Spec changes

- 9.12, 17.1 (P256 to P260); money SPEC, Risk appetite; SWITCHES; COUPLINGS; p5 PLAN G3; the ODD's list of random draws.

## References

- Akinci, O., S. Kalemli-Ozcan and A. Queralto (2022). Uncertainty shocks, capital flows, and international risk spillovers. NBER working paper 30026.
- Federal Reserve Board. The excess bond premium, monthly, file `ebp_csv.csv`, read 2026-12-25.
- Gertler, M. and P. Karadi (2015). Monetary policy surprises, credit costs, and economic activity. American Economic Journal: Macroeconomics 7(1). As cited in IMF WP/20/267.
- Gilchrist, S. and E. Zakrajsek (2012). Credit spreads and business cycle fluctuations. American Economic Review 102(4). For the measure.
