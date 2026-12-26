# RFC 0640. What the P5b gate asks of households against the reference of unequal households

Status: accepted
Date: 2026-12-26
Design sections: 15.3 (V1), 21.1 (P5b gate, item 3); money SPEC (HANK reference, test plan)
Release: 1.0, P5b (#736)
Research: none of its own; the sources are read below

## Summary

Item 3 of the P5b gate asks that responses lie "within tolerance of the sequence-space HANK reference given matched intertemporal MPCs" (ADR 0025). The reference is built and passes its published checks (#218). What is compared, against which households and how near counts as near was left open until the consumption rule had its numbers, which it has since RFCs 0480 and 0634. This RFC fixes them. D1 to D3 were written before the model was run against the reference; only the reference itself had been run. D4 and D5 came after.

ADR 0025 asks for two things: with expectations that foresee, the sizes; with the model's own expectations, the signs and the timing of the peak.

## Decisions

### D1. Which reference households?

They must spend a windfall as the consumption rule is calibrated to: 52, 18, 11, 7 and 5% of it in the year it arrives and the four after (ADR 0707), and hold what the model's households hold, 10.5 months of income (RFC 0634). One kind of household with one liquid asset cannot do both: patient enough to hold that much, it spends 19% in the first year.

- A. Two kinds that differ in patience, on the grid of the reference (seven income states, persistence 0.966 a quarter, no borrowing, money that earns nothing). Their two discount factors and shares are fitted to the first two yearly shares and the money held. The later three years are not fitted. Since nothing pins the risk of income and the willingness to wait, the reference is the set over a spread of log income of 0.5 and 0.92 and an elasticity of intertemporal substitution of 0.5 and 1, each kept if its five shares miss by at most 0.07 (the root of the summed squares).
- B. The two-asset household of Auclert, Rognlie and Straub (2024). The model's households hold one kind of money, so its illiquid wealth has no counterpart.

Recommendation: A. Auclert, Rognlie and Straub show that the first years alone do not pin the answer of the whole economy, since models that match them still differ by their later spending. The set carries that.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26.
Row: ADR 1128

### D2. What is asked after a one-off transfer?

Every household in the world receives 1% of a month's income once, in new money that is never taken back. No central bank acts, and nothing is invested. How prices and wages are set is D4. In the reference the extra income `dY` solves `A_z (dY + dT) = dT`, summed over time on the right: households hold the new money at every date. The measure is the extra income of all households in money, over the transfer, added up over the first 1, 2, 3 and 5 years.

- A. **Sizes, with foresight.** Expected income is what the household will in fact receive, weighted forward at `g` as the rule weights the past, `ye(t) = sum_s g (1 - g)^s y(t + s)`, solved by repeated runs until it changes nothing. Each of the four sums lies between the smallest and the largest of the reference set, widened by a tenth of itself on both sides. **Signs and peak, with the rule's own expectations:** the extra income is positive in each of the five years, and largest in the same year as in the reference, one year either way.
- B. A fixed share around one reference. It hides that references with nearly equal yearly shares differ: the three of the set give 2.2 to 2.8 of extra income in the first year and 6.0 to 8.5 over five.

The tenth covers what the set does not span: other spreads, other elasticities and a period of a month in place of a quarter.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-26.
Row: ADR 1129

### D3. What is asked after a rise of the policy rate?

ADR 0025 asks for sizes here as well. In the reference a dearer rate works on what households save. In the model it works on investment, on homes and on the currency, and the consumption rule reads income and not the rate. The sizes then measure different channels.

- A. Signs and timing alone, in the P5b configuration of RFC 0635 and with the shock of ADR 0619. Against the reference with sticky expectations: output and household purchases lower on average over months 6 to 24, prices lower over months 24 to 48, and the lowest month of household purchases within a year of the reference's. The reference keeps 93.5% of its households uninformed a quarter (Auclert, Rognlie and Straub 2020, Table 2), prices answer output at 0.0067 a quarter (their Calvo share of 0.926), and the rule is the United States' own with P269. Without sticky expectations consumption is lowest at once, which no estimate shows; with them output turns after six quarters and consumption after nearly eight in their model.
- B. As ADR 0025, sizes too. The model would need a consumption rule that reads the rate.

Measured on 26 December 2026, after this option was written, with the rate a point above its rule and fading by half in three months. The reference is the set of D1 with sticky expectations, the model is 32 members of the CI pack in the P5b configuration with RFC 0641, and then with RFCs 0642 and 0643 too.

| | Reference | With RFC 0641 | A | With RFCs 0642 and 0643 | A |
|---|---|---|---|---|---|
| Output, months 6 to 24 | lower, -2.1% at its lowest | -0.11%, -0.14% at its lowest | met | -0.11%, -0.21% at its lowest | met |
| Prices, months 24 to 48 | lower | -0.11% | met | -0.14% | met |
| Lowest month of household purchases | quarter 3 | month 2, -0.59% | met | month 2, -0.12% | met |
| Household purchases, months 6 to 24 | -1.4% on average | +0.07% on average, +0.22% in month 21 | **not met** | -0.03% on average, lower in 21 of 32 members | met, by the 90% interval of the score |

With RFC 0641 alone purchases fall for nine months, while households repay mortgages and pay more interest, and then rise above where they would have been. In month 21 the wages of United States households are lower by 0.25% of what they buy. Their dividends are higher by 0.17% and their interest by 0.13%, so their income holds while prices are 0.18% lower. The dividends come from enterprises that invest less and pay out what they save in the same month (#1838). DESIGN 7.4 has investment paid out of kept earnings. RFC 0642 has enterprises change what they pay out slowly, and RFC 0643 has households no longer spend loans to buy homes. The fall is still small and early beside the reference.

The sizes differ fifteenfold. In 170 published estimates a rise of a point lowers output by 0.77% at its lowest on average, with a standard deviation of 0.64 (Ridhwan, de Groot, Nijkamp and Rietveld 2010, Appendix A). The model stands at the weak end of them, and the reference beyond their mean by two standard deviations.

Recommendation: A, and the item stays open until #1838 mends household purchases. A takes away part of what ADR 0025 asks, so it is the owner's to decide.

Decision: A, by Antonio, 2026-12-26. The item stayed open until household purchases had the right sign too, which they have since RFC 0643.
Row: ADR 1134

### D4. How are prices set in the runs?

Written after the results, and again after RFC 0641 changed what sellers ask. ADR 0025 asks for the sizes "with frictions off". This RFC first said that prices and wages "move as they do in the model", which departs from it. Four settings were run, and none meets all four sums.

- A. The settings of the rate-shock score (RFC 0635): the price rule with `section.local_refill` and `section.full_cost`. They meet none.
- B. The frictionless setting of V1. It meets none. It takes away what slows prices and trade, but goods still run short for months, since enterprises make what paid best last month.
- C. Clearing prices (RFC 0465): each month every order is filled at the price that is paid. They meet the sum after 5 years.

Recommendation: C. In the reference every order is made and paid at once, and C is the one setting in which that holds, so it is what "frictions off" means for this comparison. An earlier text recommended A, because it met three of the four sums. That was wrong: they were met by the price jump that RFC 0641 takes out, and only at the size of payment used (Results, Correction).

Decision: C, by Antonio, 2026-12-26.
Row: ADR 1135

### D5. What does the comparison read?

With foresight and clearing prices the extra income of the first year is 1.5, where 2.0 is asked. Two things could make it small: the economy may not pass spending on, or the households may spend less of it than the reference's. The households' rule alone tells them apart: a world in which what is spent this month is income next month, and nothing else happens.

| Extra income, clearing prices | Year 1 | 2 | 3 | 4 | 5 |
|---|---|---|---|---|---|
| The households' rule alone, foresight | 1.50 | 1.04 | 1.04 | 1.04 | 1.04 |
| The model, foresight | 1.53 | 1.13 | 1.13 | 1.14 | 1.14 |
| The households' rule alone, own expectations | 1.23 | 0.83 | 0.87 | 0.91 | 0.94 |
| The model, own expectations | 1.21 | 0.87 | 0.92 | 0.97 | 1.01 |

So the economy adds up its households as it should, and the whole gap is between the two kinds of household. The reference's are fitted to windfalls, and spend 90 to 93% of a rise of income that lasts in the year it starts. The model's spend 70% with foresight and 54% with their own expectations, since they put money aside until they hold 10.5 months of the new income. In the United States 64% (standard error 9) of a lasting change of income reached spending within the year (Blundell, Pistaferri and Preston 2008, as in Kaplan and Violante 2010), and in models of careful savers 75 to 92% (Carroll 2009). ADR 0025 asks for the reference "given matched intertemporal MPCs". The windfall's are matched and the lasting rise's are not.

- A. Item 3 reads the economy against its own households: at clearing prices, with foresight, the sums after 1, 2, 3 and 5 years lie within a tenth of what the rule alone gives, the tolerance of D2. The reference stays in the report, and its first year is a known difference. The model is at +2, +5, +6 and +7%.
- B. Keep the comparison of D2, and count the first years as a known difference.
- C. Change the rule so that households build the larger reserve over many years. The first year then comes nearer the reference and moves away from the survey.
- D. Keep item 3 open until a reference that also spends 64% of a lasting rise is built.

Recommendation: A, with C of D4. It holds the economy to matched households in full, which is what ADR 0025 asks, and the rule itself is held to the surveys (ADR 0707, RFC 0634). It changes what the gate asks after a result was seen, so it is the owner's to decide.

Decision: A, by Antonio, 2026-12-26. The survey's 64% stays in the check: the households' rule has to spend within two standard errors of it, 46 to 82%, in the year a lasting rise starts, both with foresight and with its own expectations.
Row: ADR 1136

## Results

The small test world, 26 December 2026: the extra income of all over the transfer, by year and added up.

| | Year 1 | 2 | 3 | 4 | 5 | After 1 year | 2 | 3 | 5 |
|---|---|---|---|---|---|---|---|---|---|
| Reference, smallest | 2.19 | 1.21 | 0.98 | 0.84 | 0.74 | 2.19 | 3.40 | 4.38 | 5.96 |
| Reference, largest | 2.77 | 1.79 | 1.50 | 1.31 | 1.17 | 2.77 | 4.56 | 6.06 | 8.54 |
| Asked | | | | | | 1.97 to 3.05 | 3.06 to 5.02 | 3.94 to 6.67 | 5.36 to 9.40 |
| **The gate's prices**, foresight | 0.84 | 0.88 | 1.05 | 1.10 | 1.10 | 0.84, not met | 1.72, not met | 2.77, not met | 4.97, not met |
| own expectations | 0.63 | 0.63 | 0.80 | 0.89 | 0.93 | | | | |
| The price rule alone, foresight | 0.68 | 0.72 | 0.82 | 0.91 | 0.98 | 0.68, not met | 1.40, not met | 2.23, not met | 4.11, not met |
| own expectations | 0.57 | 0.56 | 0.64 | 0.72 | 0.79 | | | | |
| Frictionless, foresight | 0.62 | 0.69 | 0.81 | 0.91 | 0.99 | 0.62, not met | 1.31, not met | 2.13, not met | 4.03, not met |
| own expectations | 0.53 | 0.54 | 0.63 | 0.72 | 0.79 | | | | |
| Clearing prices, foresight | 1.53 | 1.13 | 1.13 | 1.14 | 1.14 | 1.53, not met | 2.66, not met | 3.79, not met | 6.07 |
| own expectations | 1.21 | 0.87 | 0.92 | 0.97 | 1.01 | | | | |

- The extra income is positive in every year. With clearing prices it is largest in the first year, as in the reference. At the gate's prices it is largest in the fifth: orders are not all filled at first, and the money is spent later.
- With the price rule alone, the default today, less than a third of the extra orders of the first month are filled: local goods have no stock and enterprises make what pays best at last month's price. `section.local_refill` and `section.full_cost`, which wait for the next approval of stored results, mend that.

### Correction, 2026-12-26

The first version of this table had the gate's prices at 1.46, 1.92, 2.25, 1.63 and 1.43 with foresight, and called the sums after 2, 3 and 5 years met. They came from the payment's size and from a fault. At 1% of a month's income the random swings of the small world are as large as what the payment does. At 5 to 10% the same runs gave 0.92, 1.0 to 1.06, 1.24 to 1.36, 1.18 to 1.24 and 1.16 to 1.19, and missed the first three sums. `section.full_cost` also lifted the price level by 4.5% after 0.95% more money (#1881). With RFC 0641 the extra income is the same to 0.01 for payments of 0.5 to 10%, and the table has it.

## Spec changes

- 15.3 (V1); money SPEC (HANK reference, test plan).

## Tests

1. `the_economy_answers_a_payment_as_its_own_households_do`: D2 for sign and peak, D4 and D5. It is run by hand and prints the reference beside. `households_spend_of_a_lasting_rise_what_the_survey_found`: the survey.
2. `with_clearing_prices_the_world_adds_up_its_households`: the table of D5, own expectations. Test 1 prints it with foresight.
3. `slow_news_puts_the_trough_of_the_reference_later`: the reference of D3. `policy_shock_ci` prints what households buy.

## References

- Blundell, R., L. Pistaferri and I. Preston (2008). Consumption inequality and partial insurance. American Economic Review 98(5). Its estimates as Kaplan and Violante (2010, Table 1) give them.
- Carroll, C. (2009). Precautionary saving and the marginal propensity to consume out of permanent income. Journal of Monetary Economics 56(6).
- Kaplan, G. and G. Violante (2010). How much consumption insurance beyond self-insurance? American Economic Journal: Macroeconomics 2(4).
- Ridhwan, M., H. de Groot, P. Nijkamp and P. Rietveld (2010). The impact of monetary policy on economic activity: evidence from a meta-analysis. Tinbergen Institute Discussion Paper 2010-043/3.
- Auclert, A., M. Rognlie and L. Straub (2020). Micro jumps, macro humps: monetary policy and business cycles in an estimated HANK model. Working paper.
- Auclert, A., M. Rognlie and L. Straub (2024). The intertemporal Keynesian cross. Journal of Political Economy 132(12). Read in the working paper.
