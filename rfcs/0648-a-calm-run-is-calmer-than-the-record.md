# RFC 0648. A calm run is calmer than the record

Status: accepted
Date: 2026-12-27
Design sections: 15.2, 15.3
Release: 1.0, P9 (#1896, #1848)
Research: none; two published papers bear on D1 and D2

## Summary

A run without a shock can swing by itself. Some of the 32 draws of the rate-shock ensemble did so until the fixes of #1848, and one still does: in member 29, which has fast prices, the fastest wages and slow hiring, Japan's inflation cycles every five years and swings by 4 points after 70 years. The caps on the speeds keep each rule stable alone (ADRs 0263, 0506, 0511), and this cycle runs through several of them, so no cap sees it. Nothing fails either: the run stays finite, and a fit could pick such a draw.

This RFC says how much a run may swing by itself, which draws are held to it, and which run is checked every night.

## Decisions

### D1. How much may a run swing by itself?

Options:

- A. In each decade of a run without a shock, the standard deviation of inflation over a year is at most the record's, in every country that has one: the 11 economies of Balatti (2020, Table 1), quarterly from 1999 to 2018. The record holds the world's shocks and the model's calm run holds none. Where shocks add to a country's swings, a model that swings more than the record without any cannot match it with them.
- B. No lasting swing at all: the last decade of a long run is calmer than the second. It drops a model with a small lasting cycle, and the data do not rule that out. Beaudry, Galizia and Portier estimate a model of the United States that may be unstable near its steady state, and their estimate has a limit cycle of about 38 quarters.
- C. The growth of a small push: two runs side by side, one with every price moved by up to 0.001% in month 24. Tried on members 12 and 29. The gap in yearly inflation reaches 19 times the push in member 12 and 16 times in member 29 over 50 years, in other countries than those that cycle, so it does not tell the two apart.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27.
Row: ADR 1148

### D2. Which draws?

Options:

- A. The draws of a fit, before they are used: each runs 100 years without a shock, and one that breaks D1 is dropped. The priors stay as they are.
- B. The prior too: draws that break D1 are dropped before a fit is trained on them. It costs a run of 100 years for each of them, thousands in all, and it hides where in the prior the model starts to cycle. Gualdi and others (2015) hold that this should be known before an agent-based model is calibrated.

Recommendation: A. Swings grow slowly: member 29 passes D1 for 40 years, so a run of the hindcast's 25 years would not show it.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27.
Row: ADR 1149

### D3. What is checked every night?

Options:

- A. One run of 20 years on the CI pack at the default parameters, in the sections of the rate-shock gate with banks, held to D1. It takes half a minute.
- B. The 32 members. Each measures its stability limits first, which takes hours on a hosted runner (#1884).
- C. Nothing. The swings of #1848 came in with changes that every other check passed.

Recommendation: A, and B by hand when a section changes.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27.
Row: ADR 1150

## Pass criteria

On the CI pack. The 100-year runs had been seen when these were written, for their most restless country and for China and Japan, not held to D1.

1. The nightly's run meets D1, and fails it when `section.consumption` is off, which is known to make inflation run away in member 29.
2. Over 100 years, the 32 members with banks break D1 in member 29 and in no other.

## Results

CI pack, 27 December 2026.

1. **Met.** With `section.consumption` off the nightly's run has 1.65 points in Germany, 1.45 in Japan and 1.23 in Sweden in its second decade. It still passes with `section.full_cost` off, whose cycles need the speeds of a draw.
2. **Met.** All 32 members last 100 years. Member 29 breaks D1 in Japan from the fifth decade (1.05 points, 3.9 in the last) and in Germany from the ninth (1.05, then 1.14). No other member breaks it. Over the whole 100 years the middle member has 0.09 points in the United States, against 1.20 in the record.

## Known limits

- Only economies with a record in the table are held to it. In members 12 and 22 Latvia keeps a cycle of about 20 years, with 0.3 to 1.0 points of inflation (#1896); it has no record here.
- Inflation alone. Output growth and policy rates have records too (`swings_report` prints them), and in these runs they move with inflation.
- The full pack is not checked: its runs of 100 years are for the owner's machine.

## Tests

1. `a_calm_run_is_calmer_than_the_record`: D3, in `scripts/pack-ci.sh`, on every pull request (reported) and every night.
2. `a_swing_shows_in_its_decade`: the measure on made-up series.
3. `swings_beside_the_record`, by hand: prints each member, country and decade that breaks D1, with `YEARS=100` for D2.

## Spec changes

- 15.2.

## References

- Balatti, M. (2020), Inflation volatility in small and large advanced open economies, ECB Working Paper 2448.
- Beaudry, P., Galizia, D. and Portier, F. (2020), Putting the cycle back into business cycle analysis, American Economic Review 110(1). Read in the authors' version of May 2019.
- Gualdi, S., Tarzia, M., Zamponi, F. and Bouchaud, J.-P. (2015), Tipping points in macroeconomic agent-based models, Journal of Economic Dynamics and Control 50. Read as arXiv 1307.5319v2.
