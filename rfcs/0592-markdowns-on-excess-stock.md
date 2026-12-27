# RFC 0592. Sellers mark down stock they cannot sell

Status: accepted
Date: 2026-12-24
Design sections: 8.2, 17.1; trade SPEC (Origin market, traded good)
Release: 1.0, P5b (#985)
Research: [Border x10: small industries that keep producing for full warehouses](../docs/research/x10-overproduction-2026-12-24.md)

## Summary

After a large rise in border costs a few small industries grow hundreds of times over and go on producing goods that nobody buys. Their price hardly falls, because its speed is capped by the
stability of the small market they had in 2000. Their owners' debt grows without limit and the world price level with it (#985).
This RFC lets sellers with far too much stock cut its price until it clears.

## Decisions

### D1. What stops production for full warehouses?

Options:

- A. Markdowns. While stock is far above target, the price falls by up to P223 a month below expected inflation, whatever the flow of excess demand. P223 = 0.0275: firms cut off from
  credit in 2008 ran down their stock and priced 15 to 18 points below the others within two quarters (Kim 2021).
- B. A credit limit on unsold output, the remedy that #985 proposed. With payment on sales, a credit line of three months and write-offs, world output collapses, at border costs times 2 as well as 10:
  producers of inputs stop for want of cash, and their customers after them.
- C. A faster price gain, or the inventory term kappa2 of 8.2, in the cells in question. Neither ends the runaway: the first reads the flow, which turns positive when production
  stops, and the second is capped by the same limit.
- D. A cap on output while stock is high. The ledger overflows: what is produced still sells at the old price.

Recommendation: A. It is the only one of the eleven variants in the study that ended the runaway.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1030

### D2. From how much stock?

Options:

- A. From P224 = 2 times the target, rising to the whole of P223 at 4 times. The US stock-to-sales ratio has peaked at 1.25 times its median since 1992, so an ordinary recession does not
  reach it and a run without a large shock keeps its bits.
- B. From the target. The rule would then replace kappa2, whose fit is #1138's and the price study's business, and move every run.

Recommendation: A. The threshold is a modelling choice: no source measures it.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1031

The rule is a switch, `section.markdowns`, off by default. It becomes the default after a run on the full pack, since the border cases of the reports change with it.

## Results

CI pack, default price rule, border costs raised in month 0; commit of this PR, 2026-12-24.

| Border, month | Price index off | on | Household debt over the starting money off | on |
| --- | --- | --- | --- | --- |
| x2, 200 | 1.32 | 1.09 | 0.27 | 0.02 |
| x10, 200 | 7.1 | 3.5 | 4.2 | 1.3 |
| x10, 600 | 39 | 2.1 | 36 | 1.0 |
| x10, 1,200 | not run | 2.9 | | 1.8 |

Border x10 completes 1,200 months, #985's criterion, with the index between 2.1 and 3.6 from month 100 on. World output differs by at most 3%. Results hold for P223 from 0.0077 to 0.055 and P224 from
1.5 to 4 (study). Households that are in debt still never repay it, and the full pack has not been run.

## Tests

1. A market at up to P224 times its target takes the same step with the rule on or off; at 1.5 and 2 times P224 it falls by half and all of P223, also with no production.
2. On the CI pack with doubled border costs, the price index after five years is lower with the rule on, and household debt less than half.
3. The switch survives a snapshot.

## Spec changes

- 8.2, 14, 17.1 (P223, P224); trade SPEC, Origin market; SWITCHES.

## References

- Copeland, A., Dunn, W. and Hall, G. (2005). Prices, production and inventories over the automotive model year. FEDS 2005-25.
- Kim, R. (2021). The effect of the credit crunch on output price dynamics: the corporate inventory and liquidity management channel. Quarterly Journal of Economics 136.
- US Census Bureau. Total business: inventories to sales ratio, via FRED (ISRATIO), 1992 to 2026.
