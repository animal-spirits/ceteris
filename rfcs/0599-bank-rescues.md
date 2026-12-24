# RFC 0599. A government rescues its banks after a year

Status: accepted
Date: 2026-12-24
Design sections: 9.6, 9.11, 17.1 (P227); money SPEC (Banks)
Release: 1.0, P5b (#575)
Research: none of its own; the sources are read below

## Summary

A bank short of capital rolls over the loans it cannot afford to write off (ADR 0368). Today it can do so for ever: nothing in a run ends it, and the firms on those loans never close (RFC 0590). In 9.11 the safety net does, first of all by
recapitalization. This RFC builds that lever.

## Decisions

### D1. When is a bank rescued, and by how much?

Options:

- A. After P227 = 12 months in a row of rolling loans over, by the least capital that lets it write all of them off and stay at the Basel minimum. In the banking crises before 2007 a median of 12 months passed between extensive liquidity
  support and public recapitalization, and none in 2007 to 2009 (Laeven and Valencia 2010). A run starts in 2000, so the older figure is the one that its governments had lived by; the range is 0 to 12.
- B. At once. That is what the United States' law asks for below 2% of tangible capital, within 90 days, and what 2008 showed. Loans would hardly ever be rolled over, and `z_b` would lose its meaning.
- C. Never, as now.

Recommendation: A. Every government does it: capital was injected in 32 of the 42 crises from 1970 to 2007 for which the database holds the policy detail.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1045

### D2. Who pays?

Options:

- A. The country's government, from its account, as a capital transfer. National accounts book payments that cover a corporation's accumulated losses so. Its debt and next month's interest rise by it. A country without `section.fiscal` has nobody to pay, and
  its banks roll over as before.
- B. The government, for a share of the bank that pays it dividends. High-income countries got back about half of what they paid (6.7% of GDP gross, 3.3% net), the others almost nothing (10% and 9.6%; Laeven and Valencia 2018). A share would add an owner to every bank
  for a flow that is small in most countries.
- C. Depositors, by bail-in. Creditors bore losses in 40% of the crises (Laeven and Valencia 2013), but the runs that this can start are a later slice.

Recommendation: A. The part that high-income countries got back is a known limit.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1046

## Results

CI pack, the United States' bank ratios and one 20% income and corporate tax in every country, `section.capital` and the order rule on, border costs times 2 from month 0, 120 months; commit of this PR, 2026-12-24:

| Rescues | Longest that a bank rolls loans over | Rescues in ten years | Paid, over all term loans of 2000 | Price index |
| --- | --- | --- | --- | --- |
| off | 77 months | 0 | 0 | 1.238 |
| on | 12 months | 10 | 0.34% | 1.239 |

Output is the same to four digits: few banks are in trouble, and few firms hang on them. At border costs times 10 governments pay for 17 rescues in the first two years, and from the third year on the sums run away with the price
level (#985); the rule neither causes that nor ends it.

The banks section of a snapshot takes a new tag. Both sections are off by default, so no golden moves.

## Tests

1. Banks just above the minimum with a loss they cannot bear roll it over for twelve months; in the thirteenth the government pays once, everything is written off, and each bank is at its minimum. The sector matrices close every month.
2. Without a government account nothing is paid and the banks go on rolling over.
3. The payment is the least that suffices, to within three minor units.
4. The months waited survive a snapshot.

## Spec changes

- 9.11, 17.1 (P227); money SPEC, Banks.

## References

- Laeven, L. and Valencia, F. (2010). Resolution of banking crises: the good, the bad, and the ugly. IMF Working Paper 10/146; the medians as restated in the authors' chapter for the IMF's 2012 seminar on financial crises.
- Laeven, L. and Valencia, F. (2013). Systemic banking crises database. IMF Economic Review 61.
- Laeven, L. and Valencia, F. (2018). Systemic banking crises revisited. IMF Working Paper 18/206.
- Banking crises around the world: different governments, different responses. Federal Reserve Bank of St. Louis, Regional Economist, April 2011 (the 32 of 42).
