# RFC 0660. Governments limit mortgages by themselves

Status: accepted
Date: 2026-12-28
Design sections: 9.10, 14.2, 17.1 (P297 to P301); money SPEC (Mortgages)
Release: 1.0, P5b (#219, Branch I)
Research: none of its own; the sources are read below

## Summary

A scenario can limit what banks may lend on a home (RFC 0613), but no government does so by itself: whatever happens to credit, limits stay where 2000 had them. RFC 0242 D4 asks for hazards of tightening and loosening. This RFC builds them for the one such lever that the model has.

## Decisions

### D1. How often does a government move its limit?

Cerutti, Correa, Fiorentino and Segalla (2017) count, for 64 countries by quarter from 2000 to 2014, 72 quarters in which a limit on loan to value was tightened and 25 in which one was loosened, among 38 countries with such a limit or data on it (1,298 quarters). Müller (2019) counts 40 and 18 in 58 democracies.

Options:

- A. Every country tightens P297 = 7.5% of the time a year, which is 72 over 64 countries and 15 years, and one with a limit in place loosens P298 = 7.7% of the time, which is 25 over 1,298 quarters.
- B. A fixed rule on credit, as with the capital buffer of the Basel guide. No study finds that countries follow one for mortgages.
- C. Different rates for rich and poor countries. The counts read do not split them.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28.
Row: ADR 1182

### D2. What moves these rates?

Aikman, Bridges, Kashyap and Siegert (2021) study 15 rich countries from 2012 to 2019. A country tightens a housing tool in 17% of years, and in 15 points more when total credit has grown a standard deviation faster over output in three years. House prices and household credit alone have no significant effect. Richter, Schularick and Shim (2018) also find that credit growth of the last year predicts a tightening of the limit in 56 countries, and that house prices do not add to it. The standard deviation of the three-year change of private debt is 16.0 points of GDP in 30 countries, 1960 to 2012 (Mian, Sufi and Verner 2017).

Options:

- A. The rate of tightening is P297 times exp(P299 g), `g` what the loans and mortgages of the country's banks gained over yearly GDP in three years, P299 = ln(32/17) / 0.160 = 3.95. The rate of loosening is P298 times exp(-P299 g).
- B. The same, and higher for some years after a crisis, as RFC 0242 has it. Limits were mostly tightened after 2008 (Cerutti and others), but no study read measures a crisis' own effect; it is added when one does.
- C. Constant rates.

Recommendation: A. That credit slows a loosening as much as it speeds a tightening is an assumption.

Decision: A, recommended, taken under the same rule, 2026-12-28.
Row: ADR 1183

### D3. By how much?

Richter, Schularick and Shim measure 32 tightenings and 21 loosenings between 1990 and 2012, weighted by the part of loans that each covers: 7.1 points off and 7.9 back on average.

Options:

- A. P300 = 7.1 points and P301 = 7.9, within the 0 to 25 of ADR 1077.
- B. A draw from the measured steps, 1 to 26 points. It adds noise and no known mechanism.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-28.
Row: ADR 1184

### D4. How is it switched on, and who overrides it?

Options:

- A. A switch, `section.lending_limits`, off by default, over `section.banks` and `section.housing`. A country whose limit an edit has set keeps it. Every move is in the event log. It becomes part of `section.housing` after the P5b verdict.
- B. Part of `section.housing` at once. It would move the results on which the P5b verdict rests.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-28.
Row: ADR 1185

## Pass criteria

Fixed before the first long run. CI pack, the sections of the P5b gate and `section.lending_limits`.

1. The tests below pass.
2. Over 15 years and 32 members, countries with banks tighten in 5% to 10% of years and loosen between a fifth and a half as often, around the 72 and 25 of the record.
3. No member's inflation swings more than the record (RFC 0648 D1) in 15 years.
4. The rate-shock score of the P5b gate meets every criterion with the section on.
5. No stored result moves.

## Results

Measured 28 December 2026 on the CI pack, whose 32 countries all get the banks and mortgages of the United States.

1. **Met.** All seven tests pass.
2. **Met.** In 480 country-years of each of 32 members, countries tighten in 7.3% of years, 1,124 times, and loosen 405 times, 0.36 as often. The record has 72 and 25, 0.35.
3. **Met.** No member's inflation swings more than the record. The most in any member is 0.82 points in Japan, where the record has 1.01.
4. **Met.** All eight criteria, 32 of 32 members: output 0.26% lower at its lowest, prices 0.18% and credit 0.21% lower. These are the figures of RFC 0653 to within 0.01 points.
5. **Met.** No stored result moves.

## Known limits

- Limits on debt over income, the countercyclical buffer and deposit insurance, which RFC 0242 also names, have no rule here. The model has no lever for the first and the last.
- The years of the counts are those in which many countries first set a limit. In long runs a limit is in place more often than in 2000.
- Credit in the model swings less than in the record (RFC 0616), so the rates stay near their means.

## Spec changes

- 9.10, 14.2 (the switch), 17.1 (P297 to P301); money SPEC, Mortgages; econ SPEC, random streams. The section of the snapshot has the tag 0x3A6E_6F4C.

## Tests

- `lending_limits.rs`: the rates, their answer to credit, the range, and that an edit's limit stays.
- `world/tests/rfc0660.rs`: limits move both ways and every move is logged; a limit that an edit sets stays and other countries draw as before; the switch needs banks and housing; a snapshot keeps the records.

## References

- Aikman, D., Bridges, J., Kashyap, A. and Siegert, C. (2021). Is a macroprudential reaction function emerging and is it sensible? Conference paper, ABFER annual conference 2021.
- Cerutti, E., Correa, R., Fiorentino, E. and Segalla, E. (2017). Changes in prudential policy instruments: a new cross-country database. International Journal of Central Banking 13(S1).
- Mian, A., Sufi, A. and Verner, E. (2017). Household debt and business cycles worldwide. Quarterly Journal of Economics 132(4). Read in a working paper.
- Müller, K. (2019). Electoral cycles in macroprudential regulation. ESRB working paper 106. Read in an author's copy.
- Richter, B., Schularick, M. and Shim, I. (2018). The macroeconomic effects of macroprudential policy. BIS working paper 740.
