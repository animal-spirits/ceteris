# RFC 0622. The debt of 2000, and what a debt costs

Status: accepted
Date: 2026-12-25
Design sections: 9.4, 9.6, 16; money SPEC (Fiscal state, Fiscal start, Invariants)
Release: 1.0, P5b Branch G1 (#1657, #217)
Research: none of its own; the sources are read below

## Summary

A government starts a run with no debt, because the accounts that would hold the debt of 2000 (ADR 0869) were to open in every world and move every golden. Gate item 4 needs spreads that respond to debt, so the debt has to be there. Opened as it stands, it shows an error that its absence hid: a government pays its whole nominal rate, while the growth of prices and output that shrinks a debt in the data is left out of a run at rest. With a debt of 60% of GDP and a near-balanced budget, prices double in ten years. This RFC opens the debt with the fiscal section and charges interest net of the growth that the run leaves out.

## Decisions

### D1. When do the holders' accounts open?

Options:

- A. With the fiscal section, after every account there is, as the banks' accounts open with theirs (RFC 0589). A world without the section keeps its ledger, so no golden moves. This changes ADRs 0869 and 0874 in the time of opening alone.
- B. In every world (ADR 0869). Its reason was a layout that does not hang on switches, for a branch that switches the section on mid-run; the section is refused after the first tick (RFC 0576), and later sections open accounts of their own.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1095

### D2. What does the debt cost?

A run at rest has constant prices, read as prices on target (ADR 1058), and no growth of productivity until P8. In the data debt over GDP falls each year by the growth of prices and output, and nominal rates make up for the first (Hall and Sargent 2011 account for the United States' ratio with the two and the returns on the debt). With the debt over GDP `b`, rate `r` and nominal growth `n`, the ratio moves by `(r - n) b` less the primary balance.

Options:

- A. Interest at `r - n`: savers put `n b` of what they are paid back into new debt to keep it at its size in the economy, and only the rest reaches them. `n` is the inflation of consumer prices in the year before the run plus the trend growth of the currency's neutral-rate filter, less the growth of the workforce, which a run with population makes itself (ADR 1011). Where the rate is below `n`, savers pay the government.
- B. Interest at `r` less the central bank's inflation target. High nominal rates where prices rose by a third in 1999 would then be read as real.
- C. Interest at `r`, as now. A government whose debt is steady in the data then runs into a spiral.

Recommendation: A. The inflation of the year before comes from the series that already sets each currency's regime (ADR 0677), as the new column `inflation` of `econ_monetary`; a currency without it takes its target, and so does a pack from before this RFC.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1096

## Results

On the CI pack, 2026-12-25, with the rate-shock gate's sections, the household rule, banks, entry and exit, housing and governments on. Every country has the made-up government of the fixture, with spending of 30% of GDP against revenue of 30%, and United States bank terms.

| After ten years | Prices | Debt over GDP | Interest rate on the debt |
|---|---|---|---|
| No debt | 1.06 | -0.03 | 4.2% |
| Debt of 60%, before this RFC | 2.17 | 0.86 | 21.9% |
| Debt of 60%, this RFC | 1.31 | 0.57 | 10.4% |

With spending of 35% of GDP, a primary deficit of 5% for ten years, prices end at 2.70 (5.13 before) and debt at 0.95 of GDP (1.33). The rest of that rise is new money: a deficit is still paid by an overdraft at the central bank (ADR 0872), and a surplus destroys money.

The multiplier test (RFC 0617) keeps its order: 1% of GDP more purchases in the United States add 0.17 of their cost to output where everyone has work, 0.20 in the steady economy and 1.34 in the slump. Without the debt the steady one had 0.55, at 95% of the workforce in work; with it 96% are, probably because the interest that rising rates add is spent.

A first answer to the new money was measured and set aside: every month each country's pops buy what their government borrowed, out of the money they hold. Prices then end at 1.24 with the debt of 60%, and at 1.41 with the deficit of 5%. But the spending multiplier falls to 0.15 whatever the state of the economy, against 0.7 to 1 in the record of the United States. Pops hold about one month's money (`w*` is 0 until #1346), so a purchase takes away what they were about to spend. The sale needs households that cut back slowly, and gets an RFC of its own.

## Known limits

- Holders are the country's own pops. Debt held abroad waits for capital flows (Branch G3), and foreign-currency debt with it.
- Deficits are paid with new money, above.
- Nobody spends more because they hold more debt. Bonds as wealth wait for the demand system of 9.9.
- The rate that a government pays does not answer its debt yet: that is the default premium of ADR 0490, which this RFC makes room for.
- The CI pack has no fiscal tables, so the debts of 2000 themselves are first in a run on the full pack.

## Tests

1. The debt opens against its holders with the section, at the table's share of GDP.
2. The holders keep it to the minor unit through a run, a snapshot and a money scale, and no other flow may touch their accounts once a tick has opened.
3. Interest is the rate less the growth left out, and negative below it.

## Spec changes

- 9.6: when the debt's holders open, and what the debt costs (ADRs 1095 and 1096).
- money SPEC: Fiscal state, Fiscal start, the invariants, the table `econ_monetary`.
