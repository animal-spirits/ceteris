# RFC 0631. Households borrow less when mortgages are dearer, and the rate-shock score counts what they owe

Status: accepted
Date: 2026-12-26
Design sections: 9.10, 17.1 (P268); money SPEC (Mortgages, test plan)
Release: 1.0, P5b (#217)
Research: none of its own; the source is read below

## Summary

The rate-shock score asks that real private credit is lower one to three years after a rise. RFC 0451 D2 defines it as the loans to private non-financial agents and expects an early rise in what companies draw and a later fall in the total. The code counts what enterprises owe and nothing else, since banks had no other loans when it was written. Mortgages came with RFC 0612, and in the United States they are four times what enterprises owe. This RFC counts them, and gives new mortgages the answer to the mortgage rate that the data show and the model lacks.

## Decisions

### D1. Which loans does the score count?

- A. Enterprises' loans and overdrafts and households' mortgages, with `section.housing` on in the P5b gate. The window, months 12 to 36, and the sign stay as they are.
- B. Enterprises' alone. In the United States their real loans rise after a tightening and stay higher for years, while mortgages and consumer loans fall (Den Haan, Sumner and Yamashiro 2007; Barraza, Civelli and Zaniboni 2018), so the criterion asks for what the data do not show.

Old value: enterprises' loans and overdrafts. New value: those and mortgages. Reason: the definition of ADR 0620.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26; amends ADR 0774.
Row: ADR 1118

### D2. What does the mortgage rate do to what households borrow?

House prices fall by P239 = 2.3% per point of the real mortgage rate and mortgages follow them at P244, 6.6% of the gap a year. At a given price of homes a dearer mortgage changes nothing. What the data say:

| Source | What | Mortgages |
|---|---|---|
| DeFusco and Paciorek (2017) | Buyers on either side of the limit above which mortgages cost more, a point on the rate: what each borrows in all | -1.5% to -2% of a new loan |
| Bhutta and Ringo (2021) | Half a point off the rate for buyers who rely on public insurance: how many buy | +14%, some 20% a point |
| Drechsler, Savov, Schnabl and Supera (2024) | A point off the mortgage rate, United States: new mortgages less repaid ones, over all mortgages, a year | +4.3% |
| Jordà, Schularick and Taylor (2015), Tables 5 and 6 | A point on the short rate for some four years, 14 rich countries, 1870 to 2010, instrumented by the currency pegs: mortgages over GDP after one to four years | -1.2, -1.9, -2.4 and -2.8 points of GDP |

The first is each buyer's loan, the second the number of buyers, the last two all of it.

- A. What is lent anew falls by P268 = 7, a log, per unit of the real mortgage rate over that of the first month, and the loans in place follow as they are made anew, P246 = 35% a year. This is how a limit on mortgages works already (RFC 0613). At 7, and mortgages of 40% of GDP, the rates of the last source give -1.8, -2.2, -2.2 and -1.8 points. The third source gives 0.043 / 0.35 = 12 per point of the mortgage rate, which moved by 0.55 of the short rate in the last one, so also 7 per point of the short rate, the only rate the model has. The range is 5.5 to 9.5, for mortgages of 50% to 30% of GDP.
- B. 1.75, each buyer's loan alone. It leaves out those who no longer buy, and gives a quarter of the fall that the last two sources measure.
- C. A faster P244. It is read from what households spend out of the value of their homes, which would then be too much.

Loans in place do not get safer because fewer are made, so what is pledged for them follows a limit and not the rate.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-26; extends ADR 1074.
Row: ADR 1119

On its own this moves the rate-shock score at P5b away from its criterion (CI pack, 32 members, 2026-12-26): real credit with mortgages is 0.54% above the baseline in months 12 to 36, and prices miss by a hair (-0.02%). The central bank has reversed by then, real rates are below the baseline, and mortgages now answer them. With a bank that moves as slowly as the data say and households that save (RFCs 0632 and 0635) real credit is lower, by 0.10%. RFC 0635 has the scores of the set, which lands together.

## Known limits

- Mortgages here follow the policy rate at once and in full, and P268 is read per point of the short rate over years. A rate fixed for thirty years moves by less when a rise is short.
- The share of mortgages in GDP over the sample is read off the ends the last source gives, about 20% and nearly 70%.
- Consumer loans are not in the model.

## Tests

1. A real mortgage rate a point higher for good takes P246 times P268, 2.4%, off mortgages in a year, and a little more as home prices fall; the neighbour's stay.
2. The rate-shock score at the P5b gate with mortgages counted.

## Spec changes

- 9.10, 17.1; money SPEC (Mortgages; the P5b row of the test plan). Banks and housing are off by default, so no golden moves.

## References

- Bhutta, N. and D. Ringo (2021). The effect of interest rates on home buying: evidence from a shock to mortgage insurance premiums. Journal of Monetary Economics 118. Read in its abstract and introduction.
- Barraza, S., A. Civelli and N. Zaniboni (2018). Business loans and the transmission of monetary policy. European Financial Management Association meeting, Milan.
- DeFusco, A. and A. Paciorek (2017). The interest rate elasticity of mortgage demand: evidence from bunching at the conforming loan limit. American Economic Journal: Economic Policy 9(1).
- Den Haan, W., S. Sumner and G. Yamashiro (2007). Bank loan portfolios and the monetary transmission mechanism. Journal of Monetary Economics 54(3). Read in its abstract.
- Drechsler, I., A. Savov, P. Schnabl and D. Supera (2024). Monetary policy and the mortgage market. Federal Reserve Bank of Kansas City, Jackson Hole symposium. Read in its introduction.
- Jordà, Ò., M. Schularick and A. M. Taylor (2015). Betting the house. Journal of International Economics 96(S1). Read in the working paper of 2014.
