# RFC 0706. Firms let workers go no faster than in the record

Status: accepted
Date: 2026-12-31
Design sections: 7.3, 8.7, 17
Release: 1.0, P9 (#2012)
Research: the figures named below

## Summary

When Bulgaria's peg ends in year 29 of a run with every finished section (member 0, seed 104), its currency falls by 20%. Imported inputs cost more at once and factories raise their prices over the next two months, so for that time all that they make loses money. They let 68% of their workers go within a month and take them back two months later. 64.3% of the country's workers have a job at the end of that year, where `every_part_together` allows 72.5%. This RFC sets the most of its workers that an enterprise can let go in a month.

## What the record says

- An enterprise closes P41 of the gap to the jobs that pay best in a month. No measurement stands behind that figure yet: its prior is flat from 0.1 to 1, and member 0 draws 0.79.
- In the worst month since December 2000, 9.7% of all workers in the United States left their employer: March 2020, when the country shut down. In manufacturing it was 6.6%, in April 2020 (BLS, JOLTS, release of 7 July 2020, table 3). Both count those who quit with those who were let go.
- The quarterly employment of 26 Portuguese industries keeps 0.834 of its past from one quarter to the next, 1991 to 1994 (Varejão and Portugal 2007, table 5). That is 5.9% of a gap a month.
- Employment in Argentina had been falling since 1998 and turned to fast growth after the devaluation of 2002 (Blanco, Drenik and Zaratiegui, section 4).

## Decisions

### D1. How fast can an enterprise shrink?

Options:

- A. By at most P350 = 9.7% of its workers a month, the worst month of the record for a whole country. Otherwise P41 holds, for hiring as well. Farms keep P343 (RFC 0702).
- B. By at most 6.6%, the worst month of manufacturing.
- C. A lower P41, near the 5.9% a month of Portugal. It is a parameter that the calibration of P9 fits, and it moves every run.
- D. As now.

Recommendation: A. It takes out what no record shows and leaves the rest to the fit of P41. One enterprise of the model stands for all of an industry in a province, so a figure for a whole country is the nearest that the record has.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-31, behind `section.slow_layoffs`, off by default until the P5a gate is through. A world without frictions is as before.
Row: ADR 1280

## Results

In the run above, on the price level from before RFC 0709, Bulgaria's workers with a job are down to 74.1% at the end of year 29 and not to 64.3%. With the lower rate at which a currency settles once its peg ends (RFC 0705, D4) it is 71.6%. What `every_part_together` does with this rule and those of RFCs 0705 and 0707 is in RFC 0705.

**Tried and taken out: prices that follow the currency of exports.** When a currency falls, exporters who sell in dollars earn more at home at once. Export prices at the dock followed the dollar by 0.86 within three months in Brazil, Korea, Mexico and Thailand (Burstein, Eichenbaum and Rebelo 2005, table 1). So a good's price at its maker's was made to move in the month with the rate, by the part of the good that is sold abroad. Industry kept 3 more workers in 100 after the fall. But a good has one price for buyers at home and abroad, so living got dearer too and services lost as many. On the basket of RFC 0709, Bulgaria without the end of its peg fell to 70.9% at work in that run with the rule and to 74.5% without it. `section.export_prices` (RFC 0625) keeps the two prices apart and is the place for this.

## Spec changes

- `spec/08` 8.7, `spec/17` P350, `specs/econ/SPEC.md`, `specs/SWITCHES.md`, `specs/p9/PLAN.md`, ADR 1280.

## Sources

- Burstein, Eichenbaum and Rebelo (2005), Large devaluations and the real exchange rate, Journal of Political Economy 113 (4).
- Bureau of Labor Statistics (2020), Job openings and labor turnover, May 2020, news release USDL-20-1348.
- Varejão and Portugal (2007), Spatial and temporal aggregation in the estimation of labor demand functions, IZA discussion paper 2701.
- Blanco, Drenik and Zaratiegui, Nominal devaluations, inflation and inequality.
