# RFC 0639. The transfers between countries scale with income before tax

Status: accepted
Date: 2026-12-26
Design sections: 9.5; econ SPEC (Income, Transfers)
Release: 1.0, P9 (#1860)
Research: none of its own

## Summary

A country's transfer is its current-account deficit over its GDP in 2000 times its national income (ADRs 0100, 0315). The code reads its pops' income. With the fiscal system on, the government takes royalties, duties and the tax on profits before the pops are paid, so that income is smaller though GDP is the same, and the transfers with it. RFC 0629 closed the same gap for what enterprises keep for investment. This RFC closes it for the government.

## Decisions

### D1. What income do the transfers scale with when a government takes its part first?

National income is what a country's residents earn, the government's receipts from taxes on production, imports and corporate income among them, whoever ends up with it.

- A. The pops' income of the month plus what the government received that month before they were paid: royalties, duties, the tax on profits, and the dividends of enterprises it owns. The taxes on wages and spending come out of income that is already counted.
- B. The pops' income alone (status quo). In the small test world the transfers are then 5% too small as soon as taxes are on.
- C. Value added. It moves the world without a government as well (RFC 0629 D2, option B).

With a government the income is this month's, as it is with investment, so that what it took and what was left are of the same month.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26; amends ADRs 0315 and 1115.
Row: ADR 1127

## Known limits

- The calibration pays foreign owners their share of the whole operating surplus, wear of capital included, where the balance of payments counts earnings after it (BPM6 11.45). That needs a new calibration and goes with the next cut of the pack (#1860).

## Tests

1. In the first month of the small test world every country's transfer is the same with taxes and without, within 0.2% of the largest. Before, the largest differed by 5%.

## Spec changes

- 9.5; econ SPEC (Income, Transfers). The fiscal system and state-owned enterprises are off by default, so no golden moves.
