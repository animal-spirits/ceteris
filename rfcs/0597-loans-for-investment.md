# RFC 0597. Enterprises borrow for their capital

Status: accepted
Date: 2026-12-24
Design sections: 7.4, 9.11, 17.1; money SPEC (Banks)
Release: 1.0, P5b (#575, third slice of F1)
Research: none; follows RFCs 0589 and 0591 and ADR 0231

## Summary

Term loans have kept their value of 2000, and enterprises have paid for investment out of an overdraft with no limit but P148's write-off. ADR 0231 has them use their own
earnings first, then loans up to a cap set by their capital. This RFC builds that: loans follow the value of capital, households' deposits fund them, banks stop at their minimum capital, and an
enterprise that cannot pay orders less.

## Decisions

### D1. How large is an enterprise's loan?

Options:

- A. It closes P225 = 25% a year of the gap to a target: its 2000 ratio of loan to capital, times the value of its capital now. Estimates of the speed run from 7% to 34% a year; 25% is Lemmon, Roberts and
  Zender's (2008).
- B. It borrows only what its cash flow does not cover, up to the target. Profitable enterprises would then pay their debts off and stay without, which firms in the data do not do: leverage is stable over decades.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1040

### D2. Who funds the loans?

Options:

- A. The country's households, out of the money they hold. What the loans grow by moves from their accounts into deposits; what the loans shrink by comes back.
- B. Nobody: the loan is new money. On the CI pack with doubled border costs the price level is then 2.11 times its start after ten years, against 1.24 under A, since loans follow the value of capital and raise it.
  Banks do create deposits when they lend, but here only the ledger's money is spent, and its stock is ADR 0338's anchor.

Recommendation: A. Deposits stay off the ledger as in RFC 0589, and the balance sheets close.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1041

### D3. When does a bank stop lending?

Options:

- A. Where its capital would fall below the Basel minimum of 8%, the limit that already binds its write-offs (ADR 1021). Above it, RFC 0591's premium is what tightens.
- B. Also between its target and the minimum, by a share of the gap. Berrospide and Edge (2010) find 0.25 points of yearly loan growth a point of capital, small, and part of it is the premium's effect.

Recommendation: A, which needs no parameter.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1042

### D4. What does an enterprise do that cannot pay?

Options:

- A. It cuts its next quarter's orders by the share of the last quarter's investment that left it overdrawn. This starts after the order rule's four warm-up quarters, since in the first months of a run 8,130
  enterprises of the CI pack are overdrawn while their first sales come in.
- B. Its owners pay in, as equity. ADR 0231's third source of funds; it waits for the equity block.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1043

## Results

CI pack, `section.capital` and `section.investment_rule` on, the United States' bank ratios in every country, month 120; commit of this PR, 2026-12-24.

| Border costs | Banks and loans | Price index | Investment orders | Loans over 2000's |
| --- | --- | --- | --- | --- |
| x1 | off | 1.047 | 1.003 | |
| x1 | on | 0.997 | 0.993 | 1.02 |
| x2 | off | 1.641 | 1.092 | |
| x2 | on | 1.236 | 0.993 | 1.23 |
| x2, markdowns | off | 1.545 | 1.092 | |
| x2, markdowns | on | 1.150 | 0.985 | 1.17 |

- Real output differs by at most 0.5%.
- The investment that nobody paid for was itself a source of inflation: overdrafts bought goods and never came back.
- At x2 about 4,000 enterprises of 11,366 end a quarter overdrawn, in the industries that the shock closes. No bank reaches its minimum, so D3 does not bind there; its test sets banks at the minimum by hand.

The bank ratios are the United States' everywhere until the pack has `econ_banks` (#575).

The banks section of a snapshot takes a new tag. Banks are off by default, so no golden moves.

## Tests

1. Loans close P225 of the gap in a year, up and down; every month the sector matrices close with loans and deposits in them, and the world's money does not change.
2. Banks at the minimum lend only what is repaid.
3. An enterprise pushed into overdraft orders less the next quarter, and its neighbour does not.
4. The state survives a snapshot.

## Spec changes

- 7.4, 9.11, 17.1 (P225); money SPEC, Banks; SWITCHES.

## References

- Berrospide, J. M. and Edge, R. M. (2010). The effects of bank capital on lending: what do we know, and what does it mean? FEDS 2010-44.
- Huang, R. and Ritter, J. R. (2009). Testing theories of capital structure and estimating the speed of adjustment. Journal of Financial and Quantitative Analysis 44. Read 2026-12-24 for the estimates of the other papers named here.
- Lemmon, M. L., Roberts, M. R. and Zender, J. F. (2008). Back to the beginning: persistence and the cross-section of corporate capital structure. Journal of Finance 63.
