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

Recommendation: A. It takes away part of what ADR 0025 asks, so it is the owner's to decide.

Decision: open, the owner's.

### D4. How are prices set in the runs?

Written after the results. ADR 0025 asks for the sizes "with frictions off". This RFC first said that prices and wages "move as they do in the model", which departs from it. Four settings were then run, and none meets all four sums.

- A. The settings of the rate-shock score (RFC 0635): the price rule with `section.local_refill` and `section.full_cost`. They meet the sums after 2, 3 and 5 years.
- B. The frictionless setting of V1, which is what ADR 0025 says. It meets none. Its path is close to that of the price rule alone, where goods run short at first.
- C. Clearing prices (RFC 0465). They meet the sum after 5 years.

Recommendation: A. In the reference output is whatever is ordered, and A is the setting in which sellers make what is ordered. It is also the world that the gate's other items are judged in. It replaces a part of ADR 0025 after its result was seen, and it is the setting that meets the most, so it is the owner's to decide.

Decision: open, the owner's.

### D5. What follows from the first year, which is too small?

With foresight the extra income of the first year is 1.5 at most, over the four ways to set prices, where 2.0 is asked. A cause is what households do with a rise of income that lasts. The reference households, fitted to windfalls, spend 90 to 93% of it in the year it starts. The model's spend 70% with foresight and 54% with their own expectations, by the rule's arithmetic, since they put money aside until they hold 10.5 months of the new income. In the United States 64% (standard error 9) of a lasting change of income reached spending within the year (Blundell, Pistaferri and Preston 2008, as in Kaplan and Violante 2010), and in models of careful savers 75 to 92% (Carroll 2009).

- A. Keep the consumption rule, and count the first year as a known difference from the reference: item 3 is met on what is added up after 2, 3 and 5 years and on the signs. The first year and the year of the peak are reported. The peak is late at the gate's prices and not at clearing prices, so it comes from how sellers answer; it is not traced further.
- B. Change the rule so that households build the larger reserve over many years. The first year then comes nearer the reference and moves away from the survey.
- C. Keep item 3 open until a reference that also spends 64% of a lasting rise is built.

Recommendation: A, with A of D4. The rule is near what the survey measures, and the reference is above it. It changes what the gate asks after a result was seen, so it is the owner's to decide.

Decision: open, the owner's.

## Results

The small test world, 26 December 2026: the extra income of all over the transfer, by year and added up.

| | Year 1 | 2 | 3 | 4 | 5 | After 1 year | 2 | 3 | 5 |
|---|---|---|---|---|---|---|---|---|---|
| Reference, smallest | 2.19 | 1.21 | 0.98 | 0.84 | 0.74 | 2.19 | 3.40 | 4.38 | 5.96 |
| Reference, largest | 2.77 | 1.79 | 1.50 | 1.31 | 1.17 | 2.77 | 4.56 | 6.06 | 8.54 |
| Asked | | | | | | 1.97 to 3.05 | 3.06 to 5.02 | 3.94 to 6.67 | 5.36 to 9.40 |
| **The gate's prices**, foresight | 1.46 | 1.92 | 2.25 | 1.63 | 1.43 | **1.46, not met** | 3.38 | 5.63 | 8.69 |
| own expectations | 0.69 | 0.81 | 1.33 | 1.00 | 1.03 | | | | |
| The price rule alone, foresight | 0.68 | 0.72 | 0.82 | 0.91 | 0.98 | 0.68, not met | 1.40, not met | 2.23, not met | 4.11, not met |
| own expectations | 0.57 | 0.56 | 0.64 | 0.72 | 0.79 | | | | |
| Frictionless, foresight | 0.62 | 0.69 | 0.81 | 0.91 | 0.99 | 0.62, not met | 1.31, not met | 2.13, not met | 4.03, not met |
| own expectations | 0.53 | 0.54 | 0.63 | 0.72 | 0.79 | | | | |
| Clearing prices, foresight | 1.53 | 1.13 | 1.13 | 1.14 | 1.14 | 1.53, not met | 2.66, not met | 3.79, not met | 6.07 |
| own expectations | 1.21 | 0.87 | 0.92 | 0.97 | 1.01 | | | | |

- The extra income is positive in every year. At the gate's prices and with the model's own expectations it is largest in the third year, where the reference has it in the first, so the peak is a year too late. With clearing prices it is in the first.
- With the price rule alone, the default today, less than a third of the extra orders of the first month are filled: local goods have no stock and enterprises make what pays best at last month's price. `section.local_refill` and `section.full_cost`, which wait for the next approval of stored results, mend that.

## Spec changes

- 15.3 (V1); money SPEC (HANK reference, test plan).

## Tests

1. `responses_match_hank_given_matched_intertemporal_mpcs`: D2. It is run by hand and fails on the first year and the peak until D4 and D5 are decided.
2. The rate shock of D3, once decided, from the runs of `policy_shock_ci`.

## References

- Blundell, R., L. Pistaferri and I. Preston (2008). Consumption inequality and partial insurance. American Economic Review 98(5). Its estimates as Kaplan and Violante (2010, Table 1) give them.
- Carroll, C. (2009). Precautionary saving and the marginal propensity to consume out of permanent income. Journal of Monetary Economics 56(6).
- Kaplan, G. and G. Violante (2010). How much consumption insurance beyond self-insurance? American Economic Journal: Macroeconomics 2(4).
- Auclert, A., M. Rognlie and L. Straub (2020). Micro jumps, macro humps: monetary policy and business cycles in an estimated HANK model. Working paper.
- Auclert, A., M. Rognlie and L. Straub (2024). The intertemporal Keynesian cross. Journal of Political Economy 132(12). Read in the working paper.
