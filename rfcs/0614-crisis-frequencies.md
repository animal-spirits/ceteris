# RFC 0614. How often crises start, against the data

Status: accepted
Date: 2026-12-25
Design sections: 9.13, 9.14; money SPEC (Validation); P5b gate
Release: 1.0, P5b (#217)
Research: none of its own; the sources are read below

## Summary

DESIGN 9.13 scripts no crisis and scores each type as a frequency across ensembles against the database of Laeven and Valencia, and the P5b gate reports it. Nothing counts crises yet. This RFC says what counts as one in the model, which runs are read, and reports the first figures.

## Decisions

### D1. What is a crisis in the model?

Options:

- A. The database's own marks, read off the model's books. A country's banks are in crisis in a month where depositors have run on one and its central bank still funds it, where the loans of insolvent borrowers and a year's losses exceed 20% of all loans, or where its government paid its banks over 5% of GDP in a
  year (Laeven and Valencia 2018, who ask for support on top of losses; the central bank's lending after a run is 19% of a bank's deposits, above their 5%). Its currency is in crisis where a dollar costs 30% more of it than a year before, and the rise is 10 points faster than the year before. House prices are in a bust more than 14% below their peak of the last four years,
  in real terms (Helbling and Terrones 2003). A new crisis of a kind starts five years after the last mark of the one before, since crises in the database end within five years.
- B. Large deviations of output or credit from trend. They mix crises with other recessions, and no database counts them so.

Recommendation: A. Sovereign defaults and sudden stops join when the model has them (Branch G).

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1080

### D2. Which runs, against which figures?

Options:

- A. Twenty years from 2000 without a scenario, at least four members with their draws of the uncertain parameters and all of finance on: monetary policy, currencies, exchange rates, capital, the order rule, entry and exit, banks and housing. Starts per country and year stand beside those of the database for the same countries and for all 165:
  47 banking crises from 2000 to 2025 (Laeven and Valencia 2026, Table A1), 39 currency crises from 2000 to 2017 (2018, Table 1), and 20 house price busts in 14 countries from 1970 to 2002. Reported at the P5b gate, with no limit to pass, as the plan has it; P9 sets one.
- B. The same under a replay of the shocks of 2000 to 2020. The replay arrives with the hindcast of P9.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-25.
Row: ADR 1081

## Results

Measured 2026-12-25 on the CI pack, 32 countries, members 0 to 3, starts a year per 100 countries.

| Kind | Model, by member | Data, the same countries | Data, all |
|---|---|---|---|
| Banking | 0.00, 0.16, 0.00, 0.47 | 2.28 | 1.10 |
| Currency | 0.00, 0.00, 0.00, 0.16 | 0.00 | 1.31 |
| Housing | 0.16, 0.32, 0.16, 1.41 | - | 4.36 |

**The model has too few crises.** Its banking crises are a seventh as frequent as in the data for all countries, and its housing busts an eighth. Three things that set crises off in the data are missing:

- All 19 banking crises of these countries fell in 2007 to 2011, one wave that spread through banks lending to each other's countries. The model's banks lend at home only (#575).
- Risk appetite is constant (9.12), so there are no years in which all markets fall at once.
- Governments pay the same rate whatever they owe, and never default (Branch G).

Member 3 shows that the parts fit together: house prices bust in nine countries between 2003 and 2007, and banks fail in Malta during its bust.

## Known limits

- Every country has the bank ratios of the United States, since the pack has no `econ_banks`.
- The CI pack has rich countries for the most part, and one row for all countries it leaves out.
- House price busts in the data are those of 14 rich countries with long series.

## Tests

1. A currency that falls by 27% a year for years is not in crisis, one that jumps by 31% is, and 40% after 35% is not.
2. A bust is measured from the peak of the last four years and ends when that peak is out of the window.
3. `crises_start_as_often_as_in_the_data` prints the table on any calibrated pack; it asserts the engine's invariants only.

## Spec changes

- 9.13; money SPEC, Validation; `specs/p5/PLAN.md`, Branch K.

## References

- Helbling, T. and Terrones, M. (2003). When bubbles burst. World Economic Outlook, April, chapter 2. International Monetary Fund.
- Laeven, L. and Valencia, F. (2018). Systemic banking crises revisited. IMF working paper 18/206.
- Laeven, L. and Valencia, F. (2026). Systemic banking crises database: 1970-2025. IMF working paper 26/94.
