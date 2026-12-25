# RFC 0623. Households save part of what their government borrows

Status: accepted
Date: 2026-12-25
Design sections: 8.6, 9.6, 17; econ SPEC (Final demand), money SPEC (Fiscal state)
Release: 1.0, P5b Branch G1 (#1657, #217)
Research: none of its own; the sources are read below

## Summary

A government's deficit is paid by an overdraft at the central bank (ADR 0872). The new money lands with households, who hold no bonds and spend nearly all of it, so ten years of deficits of 5% of GDP raise prices 2.7 times. In the data the deficit is borrowed: households save more as the government borrows, though only part of it and only with time. RFC 0622 measured a sale of the whole debt to households every month and set it aside, because it takes the effect out of government spending. This RFC has households save the measured part at the measured speed.

## Evidence

Checherita-Westphal and Stechert (2021, ECB Working Paper 2633) estimate household saving on the government balance in the euro area. Household saving offsets 19% of a change in the balance in the short run and 41% in the long run (medians of their estimates). The studies they review have 11% to 50% in the short run and 30% to 90% in the long run. An offset of 100% would be Ricardian equivalence, which none of the medians supports.

Jácome and others (2012, IMF Working Paper 12/16) find that central banks in most advanced countries do not finance the government. The overdraft is a stand-in for borrowing, not a claim about how governments pay.

## Decisions

### D1. What do households do about a deficit?

Options:

- A. Each pop saves a part of what its government borrows. Its saving moves toward P262 = 0.41 of its share of the month's borrowing and closes P263 = 0.11 of the gap in a month. That gives 19% of a lasting deficit over the first year and 41% in the end. Of a surplus it spends that part instead, as long as it has money left to spend. A country's borrowing is shared over its pops by dividends, as the interest on it is (ADR 0363).
- B. Pops buy the whole deficit each month (measured in RFC 0622). The spending multiplier falls to 0.15 in every state of the economy, slump included.
- C. Nothing, as now.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1097

### D2. Where does the saved money go?

Under the consumption rule a pop spends down any balance above its target at 3.5% a month (P37), so saving that stayed in the balance would be spent within three years.

Options:

- A. It stays in the pop's account, and the rule leaves it out of the balance it spends from. It stands for the bonds the pop holds. The government's account does not change, so the overdraft, the debt and its interest keep their size, and nobody's spending is cut by more than the pop chose to save.
- B. It is paid to the government against the debt holders' account. Debt over the overdraft would then be right, but whatever is left of the overdraft is the same new money as before, and spending is the same as under A.

Recommendation: A. It has the same effect on demand and prices as B with one number a pop. Bonds as an instrument come with the demand system of 9.9.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1098

### D3. Does the SIM benchmark save for the debt?

Z19 (RFC 0560) runs Godley and Lavoie's SIM economy to rest and reads the output multipliers there, if every output is within 1e-6 of its value 50 ticks before. With the saving of this RFC the economy does not come to rest: taxes fall when output does, the government borrows, households save, and output falls further. A cycle of 28 months and 0.06% of output goes on for good, at tick 2,400 as at tick 1,200. The benchmark has fixed prices and no central bank, so nothing else calms it.

Options:

- A. The households of Z19 save nothing for the debt, as those of SIM, who hold it as money. The closed form that Z19 tests is SIM's.
- B. Read it later. Tried at tick 2,400: the cycle is the same size.
- C. Save only for the part of a deficit that is not the cycle's. The source finds the same offset for both, 0.19 and 0.44 with the balance adjusted for the cycle against 0.18 and 0.42 without, so it gives no reason to leave the cycle's part out.

Recommendation: A. The criterion of rest and the bounds of ADR 0927 stay.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1099

## Results

On the CI pack, 2026-12-25, with the worlds of RFC 0622.

| After ten years | Prices | Debt over GDP | Interest rate on the debt |
|---|---|---|---|
| Debt of 60%, balanced budget before interest: RFC 0622 | 1.31 | 0.57 | 10.4% |
| The same, this RFC | 1.26 | 0.57 | 8.9% |
| Debt of 60%, deficit of 5% before interest: RFC 0622 | 2.70 | 0.95 | |
| The same, this RFC | 1.87 | 0.98 | 18.5% |

With no debt at the start and the deficit of 5%, prices end at 1.58.

The effect of 1% of GDP more purchases in the United States after a year, as a part of their cost:

| | Everyone has work | Steady | Slump, rates at zero |
|---|---|---|---|
| RFC 0622 | 0.17 | 0.20 | 1.34 |
| Whole deficit sold each month | 0.15 | 0.15 | 0.15 |
| This RFC | 0.15 | 0.17 | 1.35 |

Deficits stay inflationary: the other 59% is still new money. In the data that part is bought by banks, firms and foreigners, who have no portfolio in the model before 9.9.

## Known limits

- Saving for a deficit that a slump opens deepens the slump a little. Without a central bank and with fixed prices that is enough to keep a cycle of 0.06% of output going (D3).
- Households cannot draw on the debt of 2000, which the holders of RFC 0622 keep. A surplus that repays more than was saved since the start is not offset, because pops hold little money until #1346.
- The estimates are for the euro area from 1999 to 2019. Poorer countries, where fewer households save, probably save less for the debt.
- The multiplier outside a slump stays below the United States record of 0.7 to 1. That was so before this RFC.
- The part is saved whether or not the rate rises, so a deficit does not raise the rate through the market for bonds.
- Without `section.consumption` a pop spends its whole balance and saves for nothing, this debt included.

## Tests

1. Of a deficit that starts and stays, a pop saves 19% within the year and 41% in the end; a surplus takes it back out.
2. After a month a country's pops together save the first month's part of what its government borrowed. The state survives a snapshot and a money scale.
3. Without the fiscal system nothing is saved for a debt.

## Spec changes

- 8.6: the saving for the debt (ADRs 1097 and 1098).
- econ SPEC, Z19: its households save nothing for the debt (ADR 1099).
- 9.6: who takes up the deficit.
- 17: P262 and P263.
- econ SPEC, Final demand; money SPEC, Fiscal state.
