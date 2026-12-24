# RFC 0591. Banks short of capital lend at a premium

Status: accepted
Date: 2026-12-24
Design sections: 7.4, 9.11, 17.1; money SPEC (Banks)
Release: 1.0, P5b (#575, second slice of F1)
Research: none; follows RFC 0589, ADRs 0172 and 0231

## Summary

DESIGN 9.11 has lending tighten as banks' buffers shrink. After RFC 0589 a bank that has lost half its capital still lends on the terms of 2000.
This RFC adds a premium to its loan rate for the capital it lacks, and enterprises' investment reads it.

## Decisions

### D1. How does lending tighten?

Options:

- A. By price. A bank adds P222 times its shortfall, target less actual capital ratio, to its loan rate the next month. P222 = 0.161: 16.1 basis points a percentage
  point, the median of the models that the Macroeconomic Assessment Group (2010, Table 1, 32 quarters) asked for the effect of a target raised by one point;
  they range from 5.1 to 27.6. A raised target and lost capital leave the same gap to close.
- B. By quantity. A bank below its target stops lending, so an enterprise without cash cannot pay for inputs. Overdrafts are the only new loans so far, and no source gives a limit
  on them. Estimates of the effect on volumes are small: a shortfall of one point slows loan growth by 0.25 points a year in Berrospide and Edge (2010).
- C. Both.

Recommendation: A. Quantity limits wait for loans that finance investment (ADR 0231's collateral cap).

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1028

### D2. What reads the premium?

Options:

- A. The interest enterprises pay, which rebuilds the bank's capital, and the credit spread in ADR 0231's cost of capital, as the mean over the country's banks by share of
  loans. The order rule of 7.4 then cuts investment.
- B. The cost of capital alone.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1029

## Results

- Test world: banks that lose 30% of their capital charge 0.32 points more a year later, and their country's investment orders are 0.33% below a twin's whose banks lost nothing.
- CI pack, `section.capital` and `section.investment_rule` on, border costs times 2 from month 0, with banks against without; commit of this PR, 2026-12-24: after a year the
  premium reaches 1.6 points in the worst country and its orders are 1.9% lower; five other countries pay about 0.7 points more. World orders move by 0.01% after one year and by 0.3% after four, upward,
  since enterprises' owners no longer pay for losses at once.

Without a loss no bank lacks capital and the premium is 0. The effect on investment is small, as the user-cost elasticity P211 is (0.25).

## Tests

1. A country whose banks lost capital invests less than its twin (ADR 0172's test); the premium equals P222 times what each bank lacks, and falls as they rebuild it.

## Spec changes

- 7.4, 9.11, 17.1 (P222); money SPEC, Banks.

## References

- Berrospide, J. M. and Edge, R. M. (2010). The effects of bank capital on lending: what do we know, and what does it mean? FEDS 2010-44.
- Macroeconomic Assessment Group (2010). Assessing the macroeconomic impact of the transition to stronger capital and liquidity requirements: interim report. FSB and BCBS.
