# RFC 0600. What a bank loses on a borrower that fails

Status: accepted
Date: 2026-12-24
Design sections: 9.11, 17.1 (P228); money SPEC (Banks)
Release: 1.0, P5b (#535, #575)
Research: none of its own; the source is read below

## Summary

When a bank writes an enterprise's bad overdraft off, part of the enterprise's firms close (RFC 0590). They held part of its term loan too, and today the bank goes on counting that part as good: its borrowers are gone and it has lost nothing on
them (#535, shortcut 3). This RFC gives the loan a loss.

## Decisions

### D1. What happens to the term loans of the firms that close?

An overdraft of which `X` is written off closes the share `f = X / (O + L)` of the firms, `O` the overdraft and `L` the term loan.

Options:

- A. The bank loses P228 = 24% of `f L`, out of the same capital and under the same minimum as the overdraft (ADR 1021), and those who buy the firms' assets take over the rest of the debt with them. Global Credit Data (2019) finds a mean loss of
  24% over 10,737 defaults of large companies in almost 140 countries between 2000 and 2015: 22% on secured loans and 26% on senior unsecured ones.
- B. All of `f L`. Banks would lose four times what the data show.
- C. Nothing, as now.

Recommendation: A. The range is 22% to 38%, the last the loss on subordinated debt. Smaller companies have no mean of their own here.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1047

Firms that close for want of profit or at the ordinary rate (P219) repay their loans in full, as before. A loss that a creditor takes on its own is not a transaction in national accounts but a change in the volume of the claim, so no money moves and
the loan row of the sector matrices records it as revalued.

## Results

CI pack, the United States' bank ratios in every country, `section.capital`, the order rule, `section.entry_exit` and a government account on; losses over all term loans of 2000; commit of this PR, 2026-12-24:

| Border costs | Month | Overdrafts written off | Lost on term loans |
| --- | --- | --- | --- |
| times 2 | 120 | 0.75% | 0.005% |
| times 10 | 36 | 24% | 0.7% |

The loss is small because the enterprises in trouble are the ones that were small in 2000 and got few of its loans. Prices and output stay within 0.1% of the run without the rule at border costs times 2.

Known limit: an enterprise stands for all of its firms, so a good year has no failures at all, where banks in the data lose something every year. That needs a rate of ordinary defaults (#575).

Off by default, so no golden moves.

## Tests

1. The loan falls by 24% of the part of the debt that was written off, the banks' capital by that and the overdraft, and their deposits and the ledger do not move; the matrices close and show the loss as a revaluation.
2. A bank near its minimum writes off less of both, in the same proportion, and stays at the minimum.

## Spec changes

- 9.11, 17.1 (P228); money SPEC, Banks; econ SPEC, Firm entry and exit.

## References

- Global Credit Data (2019). LGD report 2019: large corporate borrowers.
