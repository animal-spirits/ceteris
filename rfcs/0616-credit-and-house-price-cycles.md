# RFC 0616. Cycles of credit and house prices, against the data

Status: accepted
Date: 2026-12-25
Design sections: 9.14; money SPEC (Validation); P5b gate
Release: 1.0, P5b (#217, Branch F3)
Research: none of its own; the source is read below

## Summary

DESIGN 9.14 scores the paths of credit and house prices. The series of the Bank for International Settlements cannot ship with a paid build, so the model has nothing to stand beside. Published statistics of their cycles can. This RFC picks them and reports the first figures.

## Decision

### D1. What is compared?

Options:

- A. Downturns of real credit and of real house prices in 21 rich countries, 1960 to 2007 (Claessens, Kose and Terrones 2011): the part of the time spent in one, the mean quarters from peak to trough and the median fall. Turning points are dated in both as Harding and Pagan (2002) do: a peak is the highest of the two quarters on each side, a phase
  lasts at least two quarters and a cycle five.
- B. Paths country by country. A run draws its own shocks, so its 2008 need not be ours, and the series need a source that can ship.
- C. Variances and correlations of filtered series. They depend on the filter, and the sources that report them use different ones.

Recommendation: A. `crisis_report` prints it for the runs of RFC 0614, with no limit to pass, as the plan has it.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1084

Real credit is what banks have lent to enterprises and households over the consumer price level. Real house prices are the means over a country's provinces, as for its busts (ADR 1080).

## Results

Measured 2026-12-25 on the CI pack, 32 countries, twenty years, members 0 to 3 of RFC 0614, without RFC 0615.

| | Part of the time falling | Mean quarters of a fall | Median fall |
|---|---|---|---|
| Real credit, model | 28%, 35%, 31%, 49% | 11.9, 9.4, 7.5, 7.5 | 0.4%, 1.6%, 0.5%, 9.5% |
| Real credit, data | 30% | 5.5 | 4.0% |
| Real house prices, model | 29%, 25%, 27%, 28% | 21.0, 11.7, 21.4, 7.4 | 1.8%, 1.6%, 3.6%, 1.7% |
| Real house prices, data | 41% | 8.5 | 6.0% |

**The model falls about as often as the data and much less far.** In three members of four credit falls by a tenth to four tenths of what it does in the data, and house prices by a quarter to six tenths. This fits the report of RFC 0614: the shocks that move all markets are missing.

Member 1 stops in month 236 of 240, where a payment outgrows the ledger. RFC 0614 reported its crises without saying so.

## Known limits

- The model has no share prices, so the third target of the plan's item has no figures.
- The data are rich countries', and end before the crisis of 2008.

## Tests

1. Two cycles are dated at their peaks and troughs, and a dip of one quarter is none.
2. Of two peaks three quarters apart one counts.
3. The report runs on any calibrated pack; it asserts the engine's invariants only.
