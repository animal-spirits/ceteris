# RFC 0643. A loan to buy a home is not income

Status: accepted
Date: 2026-12-26
Design sections: 9.10, 9.11, 17.1 (P275); money SPEC (Mortgages)
Release: 1.0, P5b (#736)
Research: none of its own; the sources are read below

## Summary

Households spend every mortgage they take as they spend income, and spend that much less when their mortgages shrink (RFC 0612 D3). That was set for borrowing against a home whose value rises, and fits it: P244 is read from what owners spend of such a rise. RFCs 0631 and 0638 then had mortgages fall when the rate rises, because fewer people buy and each borrows less. The money of a loan to buy a home goes to the household that sells it. It is no more income to the two together than the home is.

The model spends it all the same. After a rise of the policy rate mortgages fall at once, and household purchases are lowest in the second month, by 0.6%, where the reference of RFC 0640 has them lowest in the third quarter and estimates later still. When the rate comes down mortgages come back, and households spend them, from month 12 to month 30.

## Decisions

### D1. How much of what the rate moves of mortgages is spent?

Bhutta and Keys (2016) follow United States home owners who stay in their home from 1999 to 2011. When the short mortgage rate is a point lower they take out 1,716 dollars more a year on average, where the median owner owes 113,000 dollars: 1.5% of the debt. Drechsler, Savov, Schnabl and Supera (2024) measure 4.3% of mortgages a year for all net new mortgages per point (RFC 0638). So about a third, 0.35, is money taken out of a home that is kept. The rest is loans to buy one.

Of the money taken out, a quarter to a third pays for consumption at once and another quarter repays other debt that had paid for it (Greenspan 2005, on surveys), and 43% of borrowers put some of it into the home (a survey of 2002 that Bhutta and Keys cite), which the model counts as spending too.

- A. P275 = 0.35 of what the rate moves of net new mortgages is spent as income is. The rest passes from the buyer to the seller: it is neither income nor spending of households, and stays in their balance as the deposits that fund it leave it.
- B. All of it, as now.
- C. None.

What owners borrow as their home gains or loses value stays as it is (P244), and so do limits on what may be lent.

Recommendation: A. The range is 0.2, if only the half of it that surveys trace to consumption is spent, to 0.5.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26; amends ADR 1075.
Row: ADR 1140

## Pass criteria

Fixed before the change was run. CI pack, 32 members of `register_priors`, the P5b configuration with RFC 0642.

1. The rate-shock score meets every criterion of the P5b gate.
2. Household purchases of the shocked country are lower on average over months 6 to 24, by the 90% interval that the score reads the other signs with (RFC 0640 D3).
3. Household purchases are lowest within a year of the reference's lowest quarter, the third (RFC 0640 D3).
4. The fall of home prices by a third in the United States lowers spending as before: the change does not touch what owners borrow against value.
5. Members 0 to 3 run for a hundred years, and none stops.

## Results

CI pack, 32 members, P5b configuration, 26 December 2026.

| Mean response to a rise of the rate by a point | RFC 0641 | with RFC 0642 | and RFC 0643 |
|---|---|---|---|
| Household purchases, months 6 to 24 | +0.07% | +0.02% (8 members) | -0.03%, lower in 21 of 32 members |
| Household purchases, month 2 | -0.59% | -0.59% (8 members) | -0.12% |
| Output, months 6 to 24 | -0.11% | -0.14% (8 members) | -0.11% |
| Output, lowest | -0.14%, month 8 | -0.20%, month 22 (8 members) | -0.21%, month 22 |
| Prices, months 24 to 48 | -0.11% | -0.12% (8 members) | -0.14% |
| Real credit, months 12 to 36 | -0.17% | -0.23% (8 members) | -0.33% |

1. **Met**, every criterion.
2. **Met.** The 90% interval of the mean lies below zero. The fall is small: the reference has 1.4%, and output falls more than purchases, since investment does.
3. **Met.** Month 2. The early fall that came from mortgages is gone, and what is left is 0.12%.
4. **Met.** Members 0 and 1, a third off home prices in the United States: spending falls by 3.9 to 4.3 cents per dollar of lost value in the first year and by 3.5 to 4.8 in the second, against 3.8 to 4.2 and 2.2 to 3.8 before, and 3.3 in the estimate of P244.
5. **Met** (RFC 0642, Results).

## Limits

- P275 is of the short mortgage rate in one country in one decade. The median debt stands for the mean, which the source does not give.
- The seller keeps the money as a deposit. Sellers spend some of it (Greenspan 2005), and no survey of how much was found.
- Buying fewer homes also costs brokers and builders work. Building answers the rate through home prices alone (RFC 0611).

## Tests

1. `households_spend_only_the_cash_of_what_the_rate_moves`: D1.
2. The rate-shock score with `household purchases, mean of months 6 to 24` (`policy_shock_ci`).

## Spec changes

- 9.10, P275 in 17.1; money SPEC (Mortgages, step 5, parameters).

## References

- Bhutta, N. and B. Keys (2016). Interest rates and equity extraction during the housing boom. American Economic Review 106(7). Read in the conference version of 2015.
- Drechsler, I., A. Savov, P. Schnabl and D. Supera (2024). As in RFC 0638.
- Greenspan, A. (2005). Mortgage banking. Remarks to the American Bankers Association, 26 September 2005 (BIS central bankers' speeches).
