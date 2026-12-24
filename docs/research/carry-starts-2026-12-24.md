# Do zero carries keep people from small places? (#1759)

2026-12-24. Test: `crates/ceteris-econ-io/tests/pop_carry_starts.rs`.

Criterion, written before the first run. A carry start is good enough where every group below ends
each reading (months 12, 36 and 60) within the square root of its exact number of persons, or within
one person where that is more. The rule is RFC 0569 D3's. Groups:

1. arrivals in the smaller half of each country's provinces, and all of them pooled;
2. moves on origin-destination entries that expect under one person a month, per origin country and
   pooled;
3. the same two for admissions, with every country capped at half of its first-year applications;
4. moves between settlement classes in the smaller half of each country's provinces, per pair of
   classes and pooled.

A zero start that fails where the spread start passes, or passes by more, is replaced by RFC.

## Result

The zero start passes everywhere, and the spread start is no better. Worst group of each kind over
the three readings, as a ratio to the square root of its exact number:

| Moves | Groups | From zero | From spread carries |
| --- | --- | --- | --- |
| arrivals in smaller provinces | 31 countries | 0.02 | 0.07 |
| arrivals on thin entries | 8 or 9 origin countries | 0.39 (Cyprus, 27 persons for 29.1) | 0.29 |
| admissions to smaller provinces | 19 countries | 0.55 (Greece, 13 persons for 15.1) | 0.55 |
| admissions on thin entries | 13 countries | 0.29 | 0.25 |
| class moves in smaller provinces | 186 pairs | 0.07 | 0.09 |

Deaths needed the spread start because a country's deaths are shared over thousands of cells that
each expect far less than one person a month. An origin shares its movers over fifteen
destinations, and settlement a class over two, so a place waits for its first person a few months at
most, and different origins wait at different times.

Decision: ADRs 0929, 0931 and 0932 keep the zero start. No RFC, since no rule changes.

Limits: the CI pack's 32 countries at stand-in parameters. The full pack has smaller provinces, so
more of its entries are thin. `CETERIS_PACK` points the test at another pack; it should be run there
once the moving rates are fitted.
