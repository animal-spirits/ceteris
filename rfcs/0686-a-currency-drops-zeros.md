# RFC 0686. A currency drops zeros

Status: accepted
Date: 2026-12-29
Design sections: 9.2; money SPEC (Currencies, Currency crises)
Release: 1.0, P9 (#1904)
Research: none of its own; the sources are read below

## Summary

Where a shock ends in a hyperinflation, the run stops: a sum outgrows the 64 bits of the ledger's minor units. Runs with borders twice to ten times dearer stop this way in months 37 to 271 (RFC 0683). Money that worthless isn't kept for long. Countries replace the unit by one of a thousand or a million old ones, and nothing real changes. Brazil did so six times between 1942 and 1994. This RFC gives the model the same step.

The step doesn't hide a runaway. The hyperinflation goes on until its cause ends (RFC 0684 takes away two), and each currency that drops zeros is in the event log. A calm run in which one does so counts as a run that stopped.

## Decisions

### D1. How does money keep fitting the ledger?

- A. A currency drops zeros. Every amount in it is restated in the new unit between two months: balances, prices, wages, loans, books and the levels that its central bank reads. Its exchange rate and the rate that traders expect rise by the same factor.
- B. Payments of 128 bits (#1787). They carry a price level of 10^20 more, and still end. Every journal entry gets larger, every stored result moves and each month takes longer.
- C. A ledger in the numeraire. Then every fall of a currency books a gain or a loss on every balance (RFC 0366 rejected it).

Recommendation: A. It is what countries do, it has no end, and a run in which no prices run away doesn't change by a bit. B stays open for the numeraire, which A leaves out.

### D2. When, and how many zeros?

- A. Three zeros, at the start of the month after its prices pass a hundred times the opening's (P326).
- B. As many as bring prices back to the opening's. It asks a government for a forecast, and countries take round numbers.
- C. When inflation has ended, as Poland and Bulgaria did. It is the better policy, but the ledger can't wait for it: a large country's payments fill it at some two thousand times the opening's prices.

Recommendation: A. Five of Brazil's six changes of value took away three zeros, the sixth was 2,750 to one. Neither figure has an effect on anything real, so they need no better estimate. A thousand times was tried first. It is too late: single payments grow up to sixtyfold in a month, and a large country's then no longer fit.

### D3. Who else?

- A. Currencies pegged to it follow in the same month, since they share its unit. The numeraire never drops zeros, since every rate is in it, and nor does a currency pegged to it.
- B. The numeraire too, with every other rate restated.

Recommendation: A. The numeraire is the United States' dollar, and a hyperinflation there has not been seen in any run. If one comes, the run stops and says so.

Decision: A of D1, D2 and D3, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-29.
Row: ADR 1234

## Tests

Fixed before any of them ran, but for the first, whose fixture ADR 0715 already had.

1. Fixture: when a country changes its currency, it makes no difference whether that currency dropped zeros before.
2. CI pack, every section of the gate on, borders a tenth dearer: Sweden's currency drops three zeros after a year. Two years on, no country's output differs by more than a hundredth of a percent from the run in which it didn't, Sweden's prices are a thousandth and its rate a thousand times the other's, to the same precision.
3. CI pack: 40 years with borders 2, 3, 5 and 10 times dearer. None stops because a payment doesn't fit the ledger.
4. A calm run and every stored result are as before to the last bit.

## Results

CI pack, 2026-12-29.

**1.** Met.

**2.** Met: after 24 months Sweden's prices and rate are off by 2 parts in 10^10, and every country's output is within the bound.

**3.** Met at 2, 3 and 5 times. At ten times the run stops in month 407, in a hyperinflation of the dollar itself. The figures are in RFC 0684.

**4.** Met: no currency drops zeros in the calm runs and the rate-rise test of RFC 0684.

## Known limits

- The history tables hold each month's prices and wages in the unit of that month, as they do when a country joins a union. The event log says when the unit changed.
- A hyperinflation of the numeraire still stops the run.

## Spec changes

- money SPEC, Currencies; econ SPEC, the order of the systems and the events.
- Parameter P326.

## Sources

- Banco Central do Brasil. Dinheiro no Brasil, pages 33 to 35: 1942, 1967, 1986, 1989 and 1993, a thousand old units for one; 1994, 2,750.
- Kargbo, B. I. B., and Gbolonyo, E. Y. (2023). Dropping the zeroes: between hope and reality for Sierra Leone. Modern Economy 14(2), 163-177, doi:10.4236/me.2023.142011: some sixty countries have done it, inflation is the first reason for it, and Poland and Bulgaria did it once prices were steady.
