# RFC 0696. How close growth and sectors have to come to 2010

Status: accepted
Date: 2026-12-30
Design sections: 7.6, 21.1; ADRs 1256 and 1260
Release: 1.0, P8 (#220)
Research: the papers named below

## Summary

P8's gate holds growth and the parts of farms, industry and services from 2000 to 2010 against the record, within a tolerance that nobody had set. This RFC sets it, before any run is held against the record. RFC 0695 did the same for emissions.

## Decisions

### D1. How close does growth have to come?

The model starts in 2000 and knows nothing of what came after, so it is held to what a forecaster of 2000 could have done.

- The world's total. A model of 113 countries that looks 50 years ahead leaves the world's growth per person open between 0.9 and 2.7% a year, two times in three (Müller, Stock and Watson 2022, Table 3). Half of that range is 0.9 points a year, which is 9% of output after ten years.
- Each country. How fast a country grew in one decade says little of the next. From the 1990s to the 2000s the correlation is 0.24, in 142 countries, and the best guess is close to the world's average (Pritchett and Summers 2013, Table 1). So two forecasts need no model: all countries grow as the world did in the 1990s, and each goes on as it did itself.

Options:

- A. The world's real output in 2010, from what each country made in 2000, within 10% of the Penn World Table's. And a smaller miss by country than both simple forecasts, a miss being the root mean square of the difference in logs, weighed by what a country made in 2000. The table of the large countries is printed.
- B. As A, against the simple forecast that all countries grow as the world really did in the 2000s. That one knows the answer for the world, which nobody did in 2000.
- C. A limit for each large country. China grew by 10% a year. No rule in the record of 1960 to 2000 has a country do that (RFC 0691), so the limit would be one that no honest forecast met.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30.
Row: ADR 1261

### D2. How close do the parts of farms, industry and services have to come?

What is compared is by how many points each part of value added changed from 2000 to 2010, at the prices of the time. The levels of 2000 come from the data that the model starts from, so they would only test the start. As in the World Bank's tables, industry is mines, factories, power and building.

Options:

- A. A smaller miss than two simple forecasts, that no part changes and that each changes as it did in the 1990s. The miss is the root mean square over the three parts and all countries that the record has, weighed by output in 2000. The record is the World Bank's, which the pack is built from already.
- B. The same against the GGDC's Economic Transformation Database, which the plan named. It has twelve sectors, but 51 economies, and leaves out the United States and Europe. It would need a reader of its own.
- C. A limit in points. No study was found that says how close a forecast of these parts comes, so the number would be made up.

Recommendation: A. The database of B stays listed for a closer look at factories.

Decision: A, recommended, taken under the same rule, 2026-12-30.
Row: ADR 1262

## Tests, fixed before the results

1. `growth_2000_2010_and_sector_shares_within_tolerance` in `decade_report.rs`, on the full pack, with the limits of D1 and D2.
2. It takes its numbers from the same run as `emissions_2000_2010_match_within_tolerance`, which moves there with its limits as they were (ADR 1260). The run has the sections that RFC 0695 names.

`scripts/p8-decade.sh` adds `econ_catch_up` to a copy of the pack, checks that no other table changes, and runs the back-test of RFC 0691 and these two.

## Results

Not run yet. It needs the full pack and three files that can't be fetched from the cloud. Both tests ran end to end on the CI pack with made-up files. That says nothing of the model.

On the CI pack from 2000 to 2010, the changes of the model alone, in points of value added over all countries: farms -2.1, industry -3.2, services +5.3.

## What it does not do

- In the model China makes 1.6 times its output of 2000 by 2010. It really did far better. This is the largest known miss, and it counts by China's weight in 2000.
- The oil price of the 2000s is not in the model. Countries that sell oil will have less industry in 2010 than the record gives them, which counts oil as industry at its price.

## Spec changes

- `spec/21` P8's acceptance, `specs/p8/PLAN.md`.

## Sources

- Müller, U., Stock, J. and Watson, M. (2022). [An Econometric Model of International Growth Dynamics for Long-Horizon Forecasting](https://www.princeton.edu/~mwatson/papers/Mueller_Stock_Watson_International%20Growth%20Dynamics_ReStat_Sept_2022.pdf). Review of Economics and Statistics 104(5), Table 3.
- Pritchett, L. and Summers, L. (2013). [Asiaphoria Meets Regression to the Mean](https://www.frbsf.org/wp-content/uploads/Pritchett-Summers-AEPC2013.pdf). Asia Economic Policy Conference, Federal Reserve Bank of San Francisco, Table 1.
