# RFC 0642. Enterprises change what they pay out slowly and repay debt with the rest

Status: accepted
Date: 2026-12-26
Design sections: 7.4, 9.5, 14, 17.1 (P274); econ SPEC (Income), money SPEC (Loans)
Release: 1.0, P5b (#1838, #736)
Research: none of its own; the sources are read below

## Summary

Section 7.4 has investment paid for out of retained earnings, bank credit and equity. In a run an enterprise pays its owners all the money it has every month, a shortcut of RFC 0477. When it invests less, what it saves is its owners' income in the same month, and households spend it. After a rise of the policy rate United States households therefore buy more in the second year than they would have, where they should buy less (RFC 0640 D3). This RFC has payouts follow earnings slowly, and enterprises repay their banks with what they keep.

The tests below were fixed before the change was run.

## Decisions

### D1. What does an enterprise pay out?

In the United States from 1948 to 1986 dividends closed 13% to 32% of the gap to what profits call for in a year, 30% with all of the study's corrections of profits (Poterba 1987, Table 5), the slow adjustment that Lintner found in the 1950s. Households spend what dividends bring, 0.75 of a dollar by survey, and nothing measurable of the gains on their shares (Baker, Nagel and Wurgler 2007, Table 2). So money that stays with the enterprise does not come back as spending.

- A. The payout follows what the enterprise earns after its costs, its investment and what it borrows or repays, and closes P274 = 30% of the gap in a year. It never pays more than it has. In its first year it pays all it has and learns what it earns.
- B. A fixed part of profits, some 45% in the United States of the 1970s (Poterba 1987, Table 4). There what firms keep pays for their investment. Here investment is already paid when the payout is made, so a fixed part would leave money without a use.
- C. As now.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26.
Row: ADR 1137

### D2. What happens to the money it does not pay out?

- A. It stays with the enterprise. Built and measured on 25 December (#1838): the money is neither spent nor lent, and with `section.output_target` the steady economy lost a third of its jobs.
- B. The enterprise repays its term loan with it, up to what it owes, and pays the rest out. Its banks return the deposits that funded the loan to the country's households, as with any repayment (RFC 0597). The loan then stands below what the enterprise aims for, and it borrows again at P225, 25% of the gap in a year, so its debt comes back to the leverage of 2000 and the money reaches its owners over the years. No money stands idle, and a steady enterprise pays out all it earns.

B needs banks. Without them nothing changes.

Recommendation: B.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26.
Row: ADR 1138

### D3. Where is it on?

- A. A switch, `section.payouts`, off by default, in the P5b configuration of the rate-shock score beside `section.banks` and `section.housing`.
- B. Part of `section.banks`.

Recommendation: A, if it passes the tests below.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26.
Row: ADR 1139

### D4. Do households count the deposits that fund loans as their money?

Written after a first run of 8 members with D1 to D3, which met the first criterion below and missed the second: purchases were 0.02% higher over months 6 to 24. The criteria stay as they were. When an enterprise repays a loan, its bank returns the deposit behind it to households as money in hand. The consumption rule counts only that money (RFC 0634, Limits), so households find themselves richer by a loan that is repaid, and spend 3.5% of it a month.

- A. They count the deposits that fund loans to enterprises, as far as those have changed since the start.
- B. They count them in full, and their target of the start counts them too.
- C. As A, for the deposits that fund mortgages too.
- D. As now.

All were built and measured (CI pack, P5b configuration):

| | Household purchases, months 6 to 24 | Rate-shock score | A hundred years |
|---|---|---|---|
| A | -0.02% (32 members) | met | United States prices fall by 25%, and yearly inflation in Estonia swings by 20 points at the end |
| B | -0.01%, lower in 4 of 8 members | met | United States prices fall by 21% |
| C | -0.13% (32 members) | credit not met | not run; spending answers a fall of home prices twice as strongly as the estimate of P244 |
| D | +0.02% (8 members) | met | United States prices fall by 13%, inflation steady |

A and B move purchases by less than the members differ, and the price level by more. What keeps purchases up is that households spend loans to buy homes, which RFC 0643 mends.

Recommendation: D. The deposits stay a known limit of RFC 0634.

Decision: D, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26. No row: nothing changes.

## Pass criteria

Fixed before the change was run. CI pack, members of `register_priors`, the P5b configuration.

1. The rate-shock score meets every criterion of the P5b gate with 32 members, as it does without (RFC 0641).
2. Household purchases of the shocked country are lower on average over months 6 to 24 (RFC 0640 D3). They are 0.07% higher without.
3. Without a shock, world output after twenty years is within 1% of what it is without the section, in members 0 to 3.
4. Members 0 to 3 run for a hundred years, and none stops.
5. The sector matrices close every month, and with the switch off no stored result moves.

## Results

CI pack, 26 December 2026.

1. **Met**, alone with 8 members and with RFC 0643 with 32.
2. **Not met alone**: +0.02% with 8 members. **Met with RFC 0643**: -0.03% with 32, by the 90% interval of the score. The two are switched on together in the score.
3. **Met.** With RFC 0643, members 0 to 3: world output after twenty years is 0.01 to 0.07% higher with the section than without.
4. **Met.** With RFC 0643, all four last a hundred years with everything of the gate on. The standard deviation of yearly inflation of the United States is at most 0.14 points in any decade, in the first, and 0.03 in the last, and prices there are 13% lower in the end, as before. The worst country has 2.6 points in the first decade.
5. **Met** (`repayments_keep_the_accounts_closed`, goldens).

In the flows of the United States in months 6 to 15 enterprises pay out less than without the rise although they invest less, and in months 18 to 24, when investment falls most, what they do not pay out repays loans of 0.3 to 0.4% of what households buy a month.

## Limits

- The estimate is of corporations. Firms whose owners run them pay out faster, and the rent that households earn on their own homes is theirs at once. Both are in the same enterprises here, so the rule holds back too much for them. No table of the split by country was found that may ship.
- Households do not count what firms own for them as wealth.
- In a growing or inflating economy what an enterprise pays out trails what it earns, so its debt settles a little below its target.
- Corporate tax falls on profits when they are paid out, not when they are made, as before.
- Without banks enterprises have no loans to repay, and still pay out all they have.

## Tests

1. `payouts_follow_earnings_slowly`, `payouts_stop_at_the_money_there_is`: D1.
2. `what_firms_do_not_pay_out_repays_their_loans`, `repayments_keep_the_accounts_closed`: D2.
3. `payouts_need_banks`, `payouts_survive_a_snapshot`: D3.
4. `policy_shock_ci` prints the mean of household purchases of the second criterion.

## Spec changes

- 7.4 and P274 in 17.1; econ SPEC (Income), money SPEC (Banks, step 6), SWITCHES.

## References

- Baker, M., S. Nagel and J. Wurgler (2007). The effect of dividends on consumption. Brookings Papers on Economic Activity 2007(1).
- Lintner, J. (1956). Distribution of incomes of corporations among dividends, retained earnings, and taxes. American Economic Review 46(2). As cited in Poterba (1987).
- Poterba, J. M. (1987). Tax policy and corporate saving. Brookings Papers on Economic Activity 1987(2).
