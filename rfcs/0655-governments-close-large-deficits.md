# RFC 0655. Governments close large deficits

Status: accepted
Date: 2026-12-27
Design sections: 9.6, 17.1 (P285, P286); money SPEC (Fiscal)
Release: 1.0, P5b (#1910)
Research: none of its own; the sources are read below

## Summary

The primary balance answers the output gap and debt (RFC 0617), at 0.02 to 0.036 of GDP a year per unit of debt. A government that spends 5% of GDP more than it takes would close that gap only once it owed 140% to 250% of GDP more. Long before, its central bank raises its rate with inflation, interest widens the deficit, and the deficit raises inflation: interest on public debt passes 50% a year after thirty years and the ledger overflows (#1910). This RFC has a government act on the deficit itself once it is large, as they do in the data.

## Decisions

### D1. What does a government do about a large deficit?

Alesina, Ardagna and Trebbi (2006, Table 3), rich and poor countries from 1960 to 2003: where the deficit is in the highest quarter, 4.75% of GDP or more, it falls by 1.5 points of GDP more in the next year than elsewhere (t = 6.5), 2.6 in two years, 3.2 in three and 4.0 in four. Fischer, Sahay and Vegh (2002) find deficits above 8% of GDP three years before a stabilisation from high inflation and near 2% three years after it.

- A. While the deficit of the last year, interest included, is above P285 = 4.75% of GDP, the government adds P286 = 1.5% of GDP a year to its primary balance, by spending as in RFC 0617. The effort lasts when the deficit is no longer large. In surplus it is given up at the same speed.
- B. A stronger answer to debt. The estimates that RFC 0617 uses are of ordinary years, and a deficit can run away before debt over GDP is high, since inflation holds that ratio down.
- C. A target for the deficit that all governments return to. Most countries of the sample live with a deficit of 2% to 4% for decades.
- D. A stop of the run when inflation passes some rate. The player would lose the run for a state that countries have come out of.

Recommendation: A. The speed at which the effort ends is my assumption: I found no estimate of it. It keeps the rule from holding a surplus for ever.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27; extends ADR 1085.
Row: ADR 1171

Both numbers come from one regression each and are not fitted in the simulation.

## Pass criteria

Fixed before the first run with the code. `debt_report`, members 0 to 3 on the CI pack, the same made-up government in every country.

1. With spending 5% of GDP above revenue before interest, all four runs last fifty years, and in the last ten no country pays more than 15% a year on its debt.
2. With a balanced budget before interest, the default rates stay within the limits of RFC 0654.
3. No stored result moves.

## Results

CI pack, members 0 to 3 for fifty years, 27 December 2026, every country with the same made-up government that owes 60% of GDP at first.

| Budget before interest | Rule | Largest debt | Defaults a year: emerging, shared bank, own bank | Dearest debt |
|---|---|---|---|---|
| Balanced | without | 105% | 1.9%, 0.7%, 0 | 10.6% |
| Balanced | with | 88% | 1.9%, 0.7%, 0 | 8.4% |
| 5% of GDP short | without | overflow after 28 years (member 0) | | above 50% |
| 5% of GDP short | with | 98% | 1.9%, 0.8%, 0 | 8.8% |

Debts and rates are the largest that the report prints: years 1, 5, 10, 20, 30 and 50.

1. **Met.** All four runs last. In the last ten years no country pays more than 7.9% a year on its debt.
2. **Met.** The same countries default in the same years as without the rule; the draws are the same. With the deficit one more does (Finland, member 0, 2009).
3. **Met.** No stored result moves.

## Known limits

- The rule does not know why a deficit is large. A government that a deep slump puts there starts to cut in the slump, more so than the answer to the output gap makes up. In the data such cuts are part of the average above.
- Tax rates are held (ADR 0972), so all of the effort falls on spending.
- Presidents and governments of one party cut twice as fast as others in the same data. Politics comes with P6.

## Spec changes

- 9.6 and money SPEC, Fiscal: the effort. 17.1: P285 and P286.

## Tests

`world/tests/rfc0655.rs`: a deficit of 8% of GDP falls by a point and a half a year until it is no longer large, and one of 4% stays; interest counts; the effort ends in surplus.

## References

- Alesina, A., S. Ardagna and F. Trebbi (2006). Who adjusts and when? The political economy of reforms. IMF Staff Papers 53. Read in the author's copy, Tables 2 to 4.
- Fischer, S., R. Sahay and C. Vegh (2002). Modern hyper- and high inflations. Journal of Economic Literature 40(3). Read in the author's copy.
