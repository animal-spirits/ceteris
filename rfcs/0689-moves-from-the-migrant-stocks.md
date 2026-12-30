# RFC 0689. Who moved between countries, worked out from the UN's migrant stocks

Status: accepted
Date: 2026-12-30
Design sections: 6.5, 16; pop SPEC (Migration), ADRs 0109, 0986, 0987, 0988
Release: 1.0, P4 (#1977, #949 table 7)
Research: sources and numbers below

## Summary

RFC 0579 takes the people who moved between countries from 1995 to 2000 from Abel and Cohen's published estimates. On 30 December 2026 no version of that record stated a licence, where RFC 0579 had read CC BY 4.0, so a pack can't hold them. The estimates follow from two sources the pack may use, the UN's migrant stocks and its population prospects, by a published method. This RFC computes them in the pack build.

## Decisions

### D1. Where do the moves come from now?

Options:

- A. The same method on the UN's own data: pseudo-Bayesian demographic accounting in a closed world, the one of six that agrees best with recorded flows (Abel and Cohen 2019). The people born in a country are somewhere in 1995 and somewhere in 2000. Those who died come off the first count in proportion, and those born since off the natives of the second. Both counts are then brought to the same number of people for each birthplace, halfway between them, and to the persons of each country. The least number of moves between the two counts gets the weight 0.870, and what would happen if where people end had nothing to do with where they start gets the rest (Azose and Raftery 2019, who fit the weight to the harmonised flows between European countries of 2002 to 2008).
- B. The least moves alone. They leave out all who come while as many go: none return from the United States to Mexico, where surveys find about a million in five years.
- C. Wait for a licence. `section.migration` has no pack to run on until then.
- D. The International Organization for Migration's or national statistics. Few countries have them for 1995 to 2000, on definitions that differ.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30.
Row: ADR 1240 (amends ADR 0986)

### D2. Which countries are in the count?

Options:

- A. Every country and area that the stocks name in both years and the prospects count. Its people who are not known to be born abroad are its own. Migrants of unknown origin are taken off the natives and move nowhere, as RFC 0579 leaves them out of the stocks. A pack country that is in neither, Taiwan first, admits at the rate of its donor, as before.
- B. The 200 countries of the published estimates, without the areas under 100,000 persons.

Recommendation: A. The small areas have stocks of their own, and a rule less.

Decision: A, recommended, taken under the same rule, 2026-12-30.
Row: ADR 1241 (amends ADR 0988)

## Tests, fixed before the results

1. By hand on three countries: the least moves are the change of the stocks, and the mix is the weighted sum.
2. With births and deaths, what each country gains by moves is its persons at the end less those at the start, less births, plus deaths.
3. On the real files (`optional_tables.rs`, owner-side), beside the published totals of five periods from 1990 to 2015: 55 to 90 million moves (published 67 to 87, and 1995 to 2000 is the lowest of the five), 28 to 50 at the least (34 to 46), 20 to 37% back to the country of birth (26 to 31%), under 12% between two other countries (at most 9%), and Mexico to the United States over a million and more than the way back.

## Results

1. and 2. Met (`the_least_moves_are_the_change_of_the_stocks`, `a_country_gains_what_births_and_deaths_leave`, `the_files_give_the_origin_years_stock_and_the_flow_before_it`).
3. Runs with the next build of the 2000 pack.

## The settlement grids

The four grids of RFC 0581 are pinned from the bucket that the Joint Research Centre keeps on the Registry of Open Data on AWS, since its own server has sent a web page in their place since 24 December. They are the same release, R2023A, as plain GeoTIFFs, which the build now reads in place of zips. The registry's page says "GHSL data are provided under the Creative Commons Attribution 4.0 International (CC BY 4.0) license" (read 30 December 2026).

## Spec changes

- Section 16's row of the migrant sources.
- `sources.toml`: `abel-cohen` leaves; `un-ims` and `un-wpp` feed the moves; `ghsl` names the bucket.

## Sources read

- Abel, G. and Cohen, J. (2019). Bilateral international migration flow estimates for 200 countries. Scientific Data 6: https://pmc.ncbi.nlm.nih.gov/articles/PMC6572777
- Azose, J. and Raftery, A. (2019). Estimation of emigration, return migration, and transit migration between all pairs of countries. PNAS 116: https://pmc.ncbi.nlm.nih.gov/articles/PMC6320531
- GHS-POP and GHS-SMOD on the Registry of Open Data on AWS: https://registry.opendata.aws/ghs-pop/ and https://registry.opendata.aws/ghs-smod/
