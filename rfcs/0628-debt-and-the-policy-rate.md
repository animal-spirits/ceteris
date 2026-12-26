# RFC 0628. Enterprises borrow less when the central bank's rate is higher

Status: accepted
Date: 2026-12-26
Design sections: 9.11, 17.1 (P267); money SPEC (Banks)
Release: 1.0, P5b (#217)
Research: none of its own; the sources are read below

## Summary

The debt that an enterprise aims for answers what its banks add to their loan rate (RFC 0615) and not the central bank's rate. RFC 0615 left that out for want of its own estimate. So after a surprise rise of a point lending falls only as the value of capital does, by less than prices, and the P5b gate misses its lending criterion. This RFC adds the estimate.

## Decisions

### D1. What does the central bank's rate do to debt?

What the euro area's data say:

| Source | What | Loans |
|---|---|---|
| Calza, Gartner and Sousa (2001), equation 2 | Real loans to the private sector, 1980 to 1999, at a given real GDP: a point on the real short rate; on the real long rate | -1.0%; -1.8% |
| Kok Sørensen, Marqués-Ibáñez and Rossi (2009), Table 8 | Loans to firms, 1991 to 2006, everything else answering: a quarter of a point for a year, after two years | -1.7% |
| The same | A quarter of a point for good, after ten years | -6.4% |
| Holm-Hadulla and Thürwächter (2021), Table 2 | Loans to firms, 2002 to 2019, surprise rises of the rate | No fall that can be told from zero for a year and a half; a fall after two years |

Options:

- A. The debt an enterprise aims for falls by P267 = 2.8, a log, per unit of the real policy rate over that of the first month: the two semi-elasticities of Calza, Gartner and Sousa together, since the model has one rate and a lasting change of it moves the short and the long alike. Output is held fixed in that estimate as the value of capital is in the rule.
- B. P249 = 15 on the whole loan rate. It is read from models in which banks alone charge more, and output and prices answer; on the policy rate it takes 1.7% off lending within half a year, sooner than the last row allows.
- C. The estimates of the second source. They hold neither output nor prices, which the model moves itself, so they would count twice.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26; extends ADR 1082.
Row: ADR 1113

### D2. Is what an enterprise no longer asks for credit withheld?

RFC 0615 takes a third of the credit that banks withhold off investment. An enterprise that wants less debt at a higher rate is refused nothing, and the rate already enters its cost of capital.

Options:

- A. No: what is withheld is counted from the debt it wants at the policy rate of the day.
- B. Yes: the rate then lowers investment twice.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-26.
Row: ADR 1113

## Results

CI pack, 32 members, 2026-12-26. In the rate-shock score with banks (P5b), enterprises' real credit over months 12 to 36 was +0.02% before this RFC, not met, and is -0.10% with it, met. Prices over months 24 to 48 stay at -0.005%, not met. Output and the currency meet their criteria as before.

At 5 and 15 in place of 2.8 (8 members) credit falls by 0.2% and 0.9%, and prices do no better: what enterprises repay goes back to households, who spend it.

These runs open with a boom and a bust that RFC 0629 removes. With both, prices meet their criterion and credit is +0.25%, not met (RFC 0629, Results). In calm runs this rule alone makes prices move a little more, the middle run of Japan 0.82 points against 0.65 and of the United States 0.53 against 0.52; with RFC 0629 they move less than before either.

## Known limits

- One rate stands for the short and the long. A surprise that lasts a few months moves long rates by less than the short one, so its effect on debt is an upper bound.
- Mortgages answer the real rate through the value of homes alone (P239, RFC 0612).

## Tests

1. A real rate a point higher for good takes 0.7% off debt after a year and nearly 2.8% after ten, hardly any of it withheld; the neighbour's enterprises owe as before.
2. A surprise rise of the policy rate lowers debt the next month by the rule's step.
3. The state survives a snapshot.
4. The rate-shock score at both gates and the swings of 32 calm runs.

## Spec changes

- 9.11 and 17.1; money SPEC (Banks): the debt an enterprise aims for (ADR 1113, P267). The banks section of a snapshot takes a new tag. Banks are off by default, so no golden moves.

## References

- Calza, A., C. Gartner and J. Sousa (2001). Modelling the demand for loans to the private sector in the euro area. ECB Working Paper 55.
- Holm-Hadulla, F. and C. Thürwächter (2021). Heterogeneity in corporate debt structures and the transmission of monetary policy. ECB Working Paper 2402.
- Kok Sørensen, C., D. Marqués-Ibáñez and C. Rossi (2009). Modelling loans to non-financial corporations in the euro area. ECB Working Paper 989.
