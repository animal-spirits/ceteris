# RFC 0653. Households buy less while money is dear

Status: accepted
Date: 2026-12-27
Design sections: 8.6, 14, 17.1 (P281, P282); econ SPEC (consumption rule)
Release: 1.0, P5b (#1906)
Research: none of its own; the sources are read below

## Summary

The consumption rule (RFC 0480) reads what a household receives and holds and never the interest rate. After a rise of the policy rate its purchases fall today mostly through the loss on unsold goods, which owners bear the same month (#1906). With `section.output_target` on, that loss is gone and purchases rise by 0.02% over months 6 to 24. This RFC has households spend less while their bank's rate is above its neutral one, by the published elasticity, and hear of the rate late.

## Decisions

### D1. What does spending answer?

A household that saves spends less by the elasticity of intertemporal substitution times the real return it expects above the usual one, added up over the time it lasts (the Euler equation). The model has that sum already: what the bank's stance is expected to earn, which moves the currency (RFC 0624).

- A. Spending of the month times exp(-sigma s), s what a household has heard of that sum for its own country's bank. What is not spent stays in its balance, which the rule spends again at lambda a month. At rest s is 0, so nothing moves there.
- B. The target balance w* rises with the rate. No published estimate gives that slope.
- C. Durables with a user cost (RFC 0173): the larger part of the answer in the data, but it needs stocks of durables per country, which the pack lacks. It can come on top later.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27.
Row: ADR 1161

### D2. How strongly?

Havranek (2015), 2,735 estimates of 169 studies: corrected for selective reporting, about 0.2 on average in micro data, 0.3 to 0.4 for households that hold assets, and 0 in macro data. Best, Cloyne, Ilzetzki and Kleven (2020), jumps of the British mortgage rate at loan-to-value thresholds: 0.1, much the same in all groups. Slacalek, Tristani and Violante (2020) use 0.5 and get a quarter of a percent of consumption from this channel for a cut that averages 0.8 points over a year.

- A. sigma = 0.2 for every household, the corrected mean of micro data: the rule does not tell apart those who hold assets.
- B. 0.35 for those who hold assets and 0 for the rest.
- C. 0.5, the usual value of models.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27.
Row: ADR 1162

### D3. When do they hear of it?

With no delay purchases are lowest in the first two months. No estimate shows that (RFC 0640 D3).

- A. Each month a part 1 - 0.75^(1/3) = 9.1% of the gap between what households have heard and what the bank does closes: a quarter of them learn in each quarter (Carroll, Crawley, Slacalek, Tokuoka and White 2020, Section 5.2; 0.27 a quarter for inflation and 0.32 for unemployment in Carroll 2003).
- B. 6.5% a quarter, the estimate for the reference (Auclert, Rognlie and Straub 2020). It comes from the shape of the whole economy's answer to a rate shock, which is what the gate asks.
- C. At once.

Recommendation: A. It comes from surveys of what people expect, not from the answer that is tested.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27.
Row: ADR 1163

### D4. Where is it on?

- A. A switch, `section.dear_money`, off by default, in the P5b configuration of the rate-shock score beside `section.banks`, `section.housing` and `section.payouts`. The gate of P5a has been scored on the full pack without it.
- B. Part of `section.consumption`, and so in both gates.

Recommendation: A until the P5a gate has its verdict, if it passes the criteria below. Then B, since a consumption rule that reads no rate has no use of its own.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27.
Row: ADR 1164

## Pass criteria

Fixed before the code below was built. A local change with D1 to D3 had been run before, to see whether it can work at all: 32 members with banks and `section.output_target` gave household purchases of -0.050% and real credit of -0.10%, four runs of a hundred years finished and were calm, and eight members with news heard at once missed the credit criterion (#1906). Nothing was chosen by those runs but D3's A over C, which the shape of the answer in the data asks for too.

CI pack, members of `register_priors`:

1. The rate-shock score at the P5b gate meets every criterion with 32 members, with `section.output_target` and without.
2. Household purchases of the shocked country are lower on average over months 6 to 24 (RFC 0640 D3), with `section.output_target` and without.
3. Members 0 to 3 run for a hundred years with banks and without a shock. None stops, and no country of the swings report has inflation that swings more than without the change by more than a tenth of the record's.
4. The sector matrices close every month, and with the switch off no stored result moves.

## Results

CI pack, 32 members, 27 December 2026, on a35fa227 with this change.

| | As it stands, without | With | `section.output_target`, without | With |
|---|---|---|---|---|
| Household purchases, months 6 to 24 | -0.109% | -0.182%, lower in 32 of 32 | +0.024% | -0.050%, lower in 23 of 32 |
| Output, months 6 to 24 | | -0.15% | | -0.27% |
| Output lowest | | -0.25%, month 22 | | -0.47%, month 23 |
| Prices, months 24 to 48 | | -0.19% | | -0.28% |
| Real credit, months 12 to 36 | | -0.21% | | -0.10% |

1. **Met.** Every criterion of the P5b gate, with `section.output_target` and without.
2. **Met**, with it and without.
3. **Met.** All four runs of a hundred years finish. Yearly inflation has a standard deviation of 0.09 points in the United States, 0.03 in Germany, 0.16 in Japan, 0.10 in Britain and 0.18 in Sweden (the middle of the four), as without the change to the digit.
4. **Met.** `sfc_ci` now runs the P5b sections too: 32 states close every month. No stored result moves.

## Known limits

- Every household answers alike. In the data those who hold assets answer more, and those who live from pay to pay hardly (Havranek 2015; Slacalek, Tristani and Violante 2020).
- Durables answer the most and are not told apart (RFC 0173).
- What households owe and earn in interest is in their income already (RFCs 0612 and 0631) and is not counted again here.

## Spec changes

- 8.6: spending answers the bank's stance. 14: the switch. 17.1: P281 and P282. econ SPEC, consumption rule.

## Tests

`world/tests/rfc0653.rs`: the switch needs the consumption rule and monetary policy; a rise of the policy rate makes the country's households buy less and hold more, and leaves those of other countries within a ten-thousandth in that month; the state survives a snapshot. `dear_money.rs`: the part of a stance that is heard after a quarter and a year, and the spending it takes.

## References

- Best, M., J. Cloyne, E. Ilzetzki and H. Kleven (2020). Estimating the elasticity of intertemporal substitution using mortgage notches. Review of Economic Studies 87(2). Read in the abstract.
- Carroll, C. (2003). Macroeconomic expectations of households and professional forecasters. Quarterly Journal of Economics 118(1). As the next one gives it.
- Carroll, C., E. Crawley, J. Slacalek, K. Tokuoka and M. White (2020). Sticky expectations and consumption dynamics. American Economic Journal: Macroeconomics 12(3). Read in ECB working paper 2152.
- Havranek, T. (2015). Measuring intertemporal substitution: the importance of method choices and selective reporting. Journal of the European Economic Association 13(6).
- Slacalek, J., O. Tristani and G. Violante (2020). Household balance sheet channels of monetary policy: a back of the envelope calculation for the euro area. Journal of Economic Dynamics and Control 115. Read in the working paper.
