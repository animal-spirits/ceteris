# RFC 0656. Banks lose when their government defaults

Status: accepted
Date: 2026-12-27
Design sections: 9.4, 9.11, 17.1 (P287 to P289); money SPEC (Banks)
Release: 1.0, P5b (#575, #217)
Research: none of its own; the sources are read below

## Summary

When a government defaults, the holders of its debt lose 37% of it (RFC 0654), and all of them are households. In the data banks hold about as much public debt as they have capital, so a default takes a good part of that capital, and lending falls. This RFC gives banks their part of the loss, and has banks that lost capital lend less, as they do in the data.

## Decisions

### D1. How much of its government's debt does a bank hold?

Gennaioli, Martin and Rossi (2018, Table 2), 20,337 banks in 191 countries from 1998 to 2012: public bonds are 8.4% of assets in the OECD, 12.4% outside it, and 13.5% in countries that default at some time; capital is 9.0% of assets. Their data hold bonds of all governments. The bonds of the bank's own government are 63% of them in the EU's stress test of 2010 (5.12% of assets against 8.16%) and 80% in Argentina (11.34% against 14.23%).

- A. A bank holds bonds of its own government worth P287 = 1.1 times its capital in an emerging country (12.4 / 9.0 x 0.80), and P288 = 0.6 times in a rich one (8.4 / 9.0 x 0.63). They are not on its book until a default, because they earn about what the deposits behind them cost.
- B. Bonds on the book, bought and sold each month. It needs a portfolio rule and the bonds' prices, which come with the portfolio block of 9.9.
- C. The table of each country's banks in 2000. No pack has one (#949).

Recommendation: A. Bonds over capital, not over assets, because the model's banks hold loans only.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27.
Row: ADR 1172

### D2. What does a bank lose in a default?

- A. The holders' 37% of its bonds (P175), out of its capital, in the month of the default, and at most the loss of all holders. The households lose that much less. What follows is what already follows a loss: no new loans below the minimum of 8%, dearer loans, runs on weak banks, and after a year new capital from the government.
- B. Banks spared, as in some restructurings of bonds held at home. Their losses then fall on the government, which has just defaulted. I have no share of defaults in which it happened.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-27; extends ADR 1169.
Row: ADR 1173

### D3. How much less does a bank lend that has lost capital?

With D1 and D2 alone the first criterion below failed: a year after a default lending was 1.5% lower (47 first defaults, from -13% to +4%), and the banks lacked about four points of capital. The model's banks then charge more, `P222`, and enterprises answer slowly (P225, P249), which makes 0.6% a year for each point. That premium is the median of models of a slow rise of the requirement (RFC 0591), not of a loss. For losses, Maurin and Toivanen (2012, Tables 5 and 6) find that euro area banks from 2005 to 2011 lent 2.0% to 2.3% less in a year for each point that they lacked.

- A. A bank renews fewer of the loans that mature: P289 = 1.5% of its loans a year for each point that its capital ratio is below its own of 2000, which with the 0.6% above makes 2.1%. The path is that of a bank after a run (RFC 0608). A buffer that the regulator adds does not count, since RFC 0610 fits what that does.
- B. A larger premium. The premium's size is fitted to other evidence.
- C. No renewal at all below the minimum of 8%. Lending would then fall by a tenth in two months.

Recommendation: A. In calm times no bank lacks capital, and nothing changes.

Decision: A, recommended, taken under the same rule, 2026-12-27; extends ADR 1020.
Row: ADR 1174

## Pass criteria

Fixed before the first run with the code. `debt_report` with banks, members 0 to 3 for fifty years on the CI pack, governments that owe 60% of GDP at first with a balanced budget before interest.

1. Gennaioli, Martin and Rossi find that in a default year a bank with the average bonds lends 7% less than one without. In the model, a year after the first default of each country its business loans are 3.5% to 14% below those of the same run with P287 and P288 at 0, on average.
2. Every run finishes, and the default rates stay within the limits of RFC 0654.
3. No stored result moves.
4. Added with D3, before its first run: the rate-shock score with banks still meets all its criteria.

Nothing is fitted to the first.

## Results

CI pack, members 0 to 3 for fifty years, 27 December 2026. 59 defaults, in the same countries and years in all three runs.

| | Loans a year after a country's first default, against banks without bonds (47) | Emerging (32) | Rich, with a shared bank (15) |
|---|---|---|---|
| D1 and D2 | -1.5% | -1.8% | -0.9% |
| D1 to D3 | -4.6% | -5.5% | -2.8% |

1. **Missed with D1 and D2, met with D3.** The largest fall is 15%, in Romania in 2008 (member 2).
2. **Met.** Every run finishes. Emerging countries default 1.9% of the time a year, those with a shared bank 0.7%.
3. **Met.** No stored result moves.
4. **Met.** All criteria of the rate-shock score with banks, 32 members. Household purchases fall by 0.18% and credit by 0.21%, as before D3: a rate rise costs banks little capital.

In the test's own world banks that lose 40% of their capital lend 1.8% less in the first year for each point that they lack. The price part of the 2.1% comes more slowly.

## Known limits

- Bonds do not lose value before a default, when the premium on them rises, though their prices fall for months before one in the data.
- Banks hold no bonds of other governments, so a default does not spread through them.
- A bank that lacks capital goes on making new mortgages down to the minimum. The estimates of D3 count loans to households too.
- Banks buy more bonds of their government as it comes closer to default. The model's share is constant.

## Spec changes

- 9.11 and money SPEC, Banks: the loss. 17.1: P287 to P289.

## Tests

`world/tests/rfc0656.rs`: a default takes the banks' part from their capital and the households lose that much less; rich countries' banks lose less of theirs; the books stay closed; banks that lost 40% of their capital lend about 2.1% less a year for each point that they lack.

## References

- Gennaioli, N., A. Martin and S. Rossi (2018). Banks, government bonds, and default: what do the data say? Journal of Monetary Economics 98. Read in the authors' copy, Tables 1 to 3.
- Maurin, L. and M. Toivanen (2012). Risk, capital buffer and bank lending: a granular approach to the adjustment of euro area banks. ECB working paper 1499, Tables 5 and 6.
