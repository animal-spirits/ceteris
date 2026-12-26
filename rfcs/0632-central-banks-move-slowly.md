# RFC 0632. Central banks move a fifth of the way to their rule in a quarter

Status: accepted
Date: 2026-12-26
Design sections: 9.2, 17.1 (P269); money SPEC (Policy rule, exchange rates)
Release: 1.0, P5b (#217)
Research: none of its own; the study of the rules of 2000 is [monetary initial conditions](../docs/research/monetary-initial-conditions-2000-2026-12-13.md)

## Summary

A central bank sets its rate each month to what its rule asks for that month. The rules it is given are long-run responses that their studies estimated together with a slow adjustment, rho = 0.79 in the study behind the rule of the United States, and the model kept the response and dropped the adjustment. So after a surprise rise of a point the bank reverses within months: nine months later its rate is 1.3 points below where it would have been, and lending grows when it should fall. This RFC adds the adjustment.

## Decisions

### D1. How fast does a bank's rate go to its rule's?

| Source | What | Part kept a quarter |
|---|---|---|
| Clarida, Gali and Gertler (2000), Table II | Federal funds rate, 1979 to 1996 | 0.79 (0.04) |
| Coibion and Gorodnichenko (2012) | Federal funds rate, 1987 to 2006, smoothing against shocks that last | 0.83 |

Options:

- A. The rate keeps P269 = 0.81 of its distance from the rule a quarter, the middle of the two, the cube root of it a month. One value for every bank that floats; whoever follows an anchor takes the anchor's rate as before.
- B. Each bank's own estimate. The curated table of rules has them, and the pack leaves them out. It needs a pack cut on the owner's machine (Known limits).
- C. No adjustment (status quo). The rules' own studies reject it.

A surprise (ADR 0619) comes on top at once and leaves nothing behind when it fades, so the shock of the rate-shock score is the same as before.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26; amends ADR 0176.
Row: ADR 1120

### D2. Which rate does a currency answer?

RFC 0624 has a currency answer how tight its bank is by what that is expected to earn over P265 months, read from estimates in which the rate goes on moving after the news.

Options:

- A. The rate the bank is heading for, its rule's, and the surprise as before. A currency then moves on the news and not again as the rate follows.
- B. The rate of the day. A move that everyone expects would then come as news for years.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-26; amends ADR 1101.
Row: ADR 1120

## Results

RFC 0635, Results, with the changes that land around it.

## Known limits

- One value for every bank. The studies behind the rules of 2000 have their own, which the pack should carry (#949).
- The lower bound is on the rule and not on the slow rate, which stays above it by itself.

## Tests

1. After the rule's rate rises for good, the rate has closed 1 - 0.81^(m/3) of the gap after m months, a peg's with its anchor's, and a surprise adds its own term and nothing after it.
2. The stance is the rule's less inflation less the neutral rate, whatever the rate of the day.

## Spec changes

- 9.2; 17.1, P269; money SPEC (Policy rule; exchange rates). `section.monetary` is off by default, so no golden moves.

## References

- Clarida, R., J. Gali and M. Gertler (2000). Monetary policy rules and macroeconomic stability: evidence and some theory. Quarterly Journal of Economics 115(1).
- Coibion, O. and Y. Gorodnichenko (2012). Why are target interest rate changes so persistent? American Economic Journal: Macroeconomics 4(4).
