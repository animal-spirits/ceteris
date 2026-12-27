# RFC 0610. A capital buffer that a scenario can set

Status: accepted
Date: 2026-12-25
Design sections: 9.11, 14.2; money SPEC (Banks)
Release: 1.0, P5b (#575)
Research: none of its own; the sources are read below

## Summary

DESIGN 9.11 lists macroprudential tools among the levers of a state, the countercyclical capital buffer first. No edit reaches the banks yet. This RFC adds one: a scenario can raise the capital that a country's banks must build, and release it again.

## Decisions

### D1. What does the lever set?

Options:

- A. `capital_buffer.<country>`, a Policy edit, set only, in force from its tick until set again: points added to the capital ratio that every bank of the country aims for. Refused with `section.banks` off, for a country without banks, below 0, and where a target would reach 1.
- B. The minimum `m` of 8%. A bank under it can neither write a loss off nor lend, so a rise would stop lending at once in every bank within the new margin; no regulator raises the minimum without years of notice.
- C. One value for each kind of bank. The buffers of Basel III apply to all of a country's exposures.

Recommendation: A. It is the form of the Basel III countercyclical buffer: banks may run it down, and pay out less while they do.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1067

### D2. What does it cost borrowers?

A bank charges P222 = 0.161 of the capital it lacks (ADR 1028), which falls to 0 as profit builds the capital. P222 is the effect of a higher target on loan rates 32 quarters after the change, when the models it comes from have long met the target: 15.4 basis points a point after 18
quarters and 16.1 after 32 (Macroeconomic Assessment Group 2010, Table 1).

Options:

- A. The premium is P222 times the larger of what the bank lacks and the buffer, so the buffer goes on costing 16.1 basis points a point after banks have built it.
- B. The gap alone, as now. The cost would fade within three years, against the source.
- C. The sum of the two, which counts the change twice at the start.

Recommendation: A. Without a buffer nothing changes.

Decision: A, recommended, taken under the same rule, 2026-12-25; extends ADR 1028.
Row: ADR 1068

A run compares a bank's capital with its own target of 2000 (ADR 1061), so a new buffer does not make a bank look weak.

## Results

A point of buffer in every country from month 13 of a calm run on the CI pack, with capital, the order rule, entry and exit, fiscal and banks on and US bank terms in every country, against the same run without it, 2026-12-25. The
last columns are the medians of the models of the Macroeconomic Assessment Group (2010, four-year phase-in).

| Quarters after | Loan rate, points | Loans | Investment orders | Output | Loan rate, MAG | Loans, MAG | GDP, MAG |
|---|---|---|---|---|---|---|---|
| 18 | +0.15 | -0.06% | -0.24% | -0.03% | +0.154 | -1.4% | -0.16% |
| 32 | +0.16 | -0.14% | -0.26% | -0.05% | +0.161 | -1.9% | -0.10% |

The loan rate matches because P222 comes from the same table. Output falls a fifth to a half as much as in those models, and lending hardly at all: an enterprise aims for a fixed debt per unit of capital (ADR 1040), whatever the
loan costs, and investment answers its cost with an elasticity of 0.25 (P211). The buffer was set at once here and over four years there.

## Known limits

- Enterprises do not swap loans for other money when loans get dearer, so lending responds too little. It needs a source for how the debt target answers the loan rate.

## Tests

1. A buffer of a point adds P222 points to the premium at once and five years later, by when banks have built most of it; other countries' banks are untouched; the release takes the premium away; the buffer survives a snapshot.
2. Investment orders fall below a twin's.
3. The edit is refused with banks off, for a country out of range or without banks, and for a value out of range.

## Spec changes

- 9.11, 14.2; money SPEC, Banks. The banks section of the snapshot has a new tag, 0x3A6E_6F1D.

## References

- Basel Committee on Banking Supervision (2010). Basel III: a global regulatory framework for more resilient banks and banking systems.
- Macroeconomic Assessment Group (2010). Assessing the macroeconomic impact of the transition to stronger capital and liquidity requirements: interim report. FSB and BCBS.
