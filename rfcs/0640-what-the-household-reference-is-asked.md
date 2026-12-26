# RFC 0640. What the P5b gate asks of households against the reference of unequal households

Status: proposed
Date: 2026-12-26
Design sections: 15.3 (V1), 21.1 (P5b gate, item 3); money SPEC (HANK reference, test plan)
Release: 1.0, P5b (#736)
Research: none of its own; the sources are read below

## Summary

Item 3 of the P5b gate asks that responses lie "within tolerance of the sequence-space HANK reference given matched intertemporal MPCs" (ADR 0025). The reference is built and passes its published checks (#218). What is compared, against which households and how near counts as near was left open until the consumption rule had its numbers, which it has since RFCs 0480 and 0634. This RFC fixes them. It was written and committed before the model was run against the reference; only the reference itself had been run.

ADR 0025 asks for two things: with expectations that foresee, the sizes; with the model's own expectations, the signs and the timing of the peak.

## Decisions

### D1. Which reference households?

They must spend a windfall as the consumption rule is calibrated to: 52, 18, 11, 7 and 5% of it in the year it arrives and the four after (ADR 0707), and hold what the model's households hold, 10.5 months of income (RFC 0634). One kind of household with one liquid asset cannot do both: patient enough to hold that much, it spends 19% in the first year.

- A. Two kinds that differ in patience, on the grid of the reference (seven income states, persistence 0.966 a quarter, no borrowing, money that earns nothing). Their two discount factors and shares are fitted to the first two yearly shares and the money held. The later three years are not fitted. Since nothing pins the risk of income and the willingness to wait, the reference is the set over a spread of log income of 0.5 and 0.92 and an elasticity of intertemporal substitution of 0.5 and 1, each kept if its five shares miss by at most 0.07 (the root of the summed squares).
- B. The two-asset household of Auclert, Rognlie and Straub (2024). The model's households hold one kind of money, so its illiquid wealth has no counterpart.

Recommendation: A. Auclert, Rognlie and Straub show that the first years alone do not pin the answer of the whole economy, since models that match them still differ by their later spending. The set carries that.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26.
Row: to be taken when accepted

### D2. What is asked after a one-off transfer?

Every household in the world receives 1% of a month's income once, in new money that is never taken back. Prices and wages move as they do in the model, no central bank acts, and nothing is invested. In the reference the extra income `dY` solves `A_z (dY + dT) = dT`, summed over time on the right: households hold the new money at every date. The measure is the extra income of all households in money, over the transfer, added up over the first 1, 2, 3 and 5 years.

- A. **Sizes, with foresight.** Expected income is what the household will in fact receive, weighted forward at `g` as the rule weights the past, `ye(t) = sum_s g (1 - g)^s y(t + s)`, solved by repeated runs until it changes nothing. Each of the four sums lies between the smallest and the largest of the reference set, widened by a tenth of itself on both sides. **Signs and peak, with the rule's own expectations:** the extra income is positive in each of the five years, and largest in the same year as in the reference, one year either way.
- B. A fixed share around one reference. It hides that references with nearly equal yearly shares differ: the three of the set give 2.2 to 2.8 of extra income in the first year and 6.0 to 8.5 over five.

The tenth covers what the set does not span: other spreads, other elasticities and a period of a month in place of a quarter.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-26.
Row: to be taken when accepted

### D3. What is asked after a rise of the policy rate?

ADR 0025 asks for sizes here as well. In the reference a dearer rate works on what households save. In the model it works on investment, on homes and on the currency, and the consumption rule reads income and not the rate. The sizes then measure different channels.

- A. Signs and timing alone, in the P5b configuration of RFC 0635 and with the shock of ADR 0619. Against the reference with sticky expectations: output and household purchases lower on average over months 6 to 24, prices lower over months 24 to 48, and the lowest month of household purchases within a year of the reference's. The reference keeps 93.5% of its households uninformed a quarter (Auclert, Rognlie and Straub 2020, Table 2), prices answer output at 0.0067 a quarter (their Calvo share of 0.926), and the rule is the United States' own with P269. Without sticky expectations consumption is lowest at once, which no estimate shows; with them output turns after six quarters and consumption after nearly eight in their model.
- B. As ADR 0025, sizes too. The model would need a consumption rule that reads the rate.

Recommendation: A. It takes away part of what ADR 0025 asks, so it is the owner's to decide.

Decision: OPEN, the owner's.
Row:

## Tests

1. `responses_match_hank_given_matched_intertemporal_mpcs`: D2.
2. The rate shock of D3, once decided, from the runs of `policy_shock_ci`.

## References

- Auclert, A., M. Rognlie and L. Straub (2020). Micro jumps, macro humps: monetary policy and business cycles in an estimated HANK model. Working paper.
- Auclert, A., M. Rognlie and L. Straub (2024). The intertemporal Keynesian cross. Journal of Political Economy 132(12). Read in the working paper.
