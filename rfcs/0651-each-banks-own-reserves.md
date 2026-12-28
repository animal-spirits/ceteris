# RFC 0651. A central bank starts with its own reserves

Status: accepted
Date: 2026-12-27
Design sections: 9.2, 9.5, 17.1
Release: 1.0, P5a
Research: none; the source is one the pack build already fetches.

## Summary

Every central bank but the largest currency's starts with reserves of 9.4% of a year's output (P280, ADR 1146), one share for all until the pack carries each currency's own (#1894). The World Bank's Global Economic Monitor, which the pack build reads for exchange rates and consumer prices, has them by month. The pack now carries those of the December before its start, and a run starts from them. No pack in use has the columns yet, so nothing changes until the packs are cut again.

It matters for the pegs. With P280 Bulgaria's falls in months 96 to 109 of a run without a shock (RFC 0647). In the record Bulgaria had 3.2 billion dollars at the end of 1999 (IMF 2000), about a quarter of a year's output.

## Decisions

### D1. Which number?

Options:

- A. `Total Reserves` of `wb-gem` in December of the year before the start, in dollars, over that year's GDP at market rates from the World Development Indicators, whose GDP already ranks the currencies (ADR 0677). A shared currency takes the sum over its members that have both, over the GDP of the same members.
- B. The reserves column of the World Development Indicators, yearly. The same figures, from a file that no build fetches.
- C. `Foreign Reserves, Months Import Cover` of `wb-gem`. It would need the model's imports to turn it into money, and those differ from the record's.

Recommendation: A. It adds no download and has the month before the start.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27.
Row: ADR 1157

### D2. What does a currency get that the series lacks?

Options:

- A. P280, as today. `econ_monetary` holds `reserves` and `reserves_source`, and the source is null where the record has none.
- B. The mean of the currencies that have them. It would make one country's start depend on which others the pack holds.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27.
Row: ADR 1158

## Pass criteria

Written before the runs.

1. A currency with reserves in the pack starts with those, zero included, and one without starts with P280 (test).
2. No stored result moves: neither committed pack has the columns.
3. At the next cut, the pack build refuses a series that is not in millions of dollars (the median currency holds between 1% and 100% of a year's output), and the pegs of `when_pegs_fall` are reported on #1894 beside those with P280.

Measured, and no condition, since the number is the record's whatever follows from it: when Bulgaria's peg falls on the CI pack with a quarter of a year's output.

## Results

27 December 2026.

1. **Met** (test).
2. **Met**: neither committed pack has the columns, and the goldens of `ceteris-econ` stand.
3. **Pending** the next cut (#1894).

Bulgaria on the CI pack, sections of the rate-shock gate with banks, no shock, twenty years, every peg given 24.6% of a year's output by hand (3.2 billion dollars, over a GDP of about 13 billion from the deficit of 214 million leva that the memorandum puts at 0.9% of GDP):

| Member | Falls with P280, month | Falls with its own | Lowest share |
| --- | --- | --- | --- |
| 0 | 103 | holds | 0.8% in month 192 |
| 3 | 96 to 109 | holds | 4.9% in month 168 |
| 9 | 96 to 109 | month 152 | |
| 29 | 98 | holds | 7.6% in month 240 |

The range is that of all 32 members (RFC 0647). Shares are read every second year.

## Known limits

- The series counts gold, which P280 leaves out. No split by country is in it.
- The workbook has not been read by the reader yet. Its name is in the list of files of the download (Mac run of 27 December 2026); the sheet's layout is taken to be that of its two siblings, which one export writes.

## Tests

1. `a_central_bank_starts_with_its_own_reserves` (`ceteris-econ`): D2 in a run.
2. `inputs_take_the_first_covered_member_and_sum_gdp`, `columns_hold_a_row_per_currency_and_refuse_an_underived_one`, `reserves_in_dollars_or_billions_are_refused` (`ceteris-pack`): D1.
3. `read_monetary_orders_rows_by_the_currency_map` (`ceteris-econ-io`) and `monetary_keeps_held_currencies_and_adds_the_rest_of_worlds` (`ceteris-pack`): packs with and without the columns, and the subset's.

## Spec changes

- 9.2, the register (P280) and `specs/money/SPEC.md`.

## References

- International Monetary Fund (2000), Bulgaria: Letter of Intent and Memorandum on Economic Policies, 9 March 2000, paragraphs 2 and 3.
- World Bank, Global Economic Monitor (`wb-gem`).
- RFC 0647 (reserves at the start), RFC 0473 (`econ_monetary`), RFC 0622 (its `inflation` column).
