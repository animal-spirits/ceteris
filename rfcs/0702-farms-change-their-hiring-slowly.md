# RFC 0702. Farms change their hiring slowly

Status: accepted
Date: 2026-12-30
Design sections: 7.3, 8.7, 17
Release: 1.0, P8 (#1997, #2003)
Research: the papers named below

## Summary

In year 4 of a run with every finished section, Bulgaria's farm prices fall by 0.4% a month. Between September and December its farm jobs go from 16% of the country's workers to 1%, and by March they are back. No input is short. A farm hires for the output that pays best at the posted price, and since labour is nearly all of its cost, a price a little under cost makes that output close to none. In the record farms hardly answer a price within a year. This RFC lets them close the gap to the jobs that pay best at the speed at which land goes in and out of crops.

## What the record says

Land under four crops in 31 countries and the rest of the world, 1992 to 2010 (Haile and others 2015, table 2):

| Crop | A price 1% higher, the same year | What stays of last year's land |
|---|---|---|
| Wheat | 0.088% | 0.905 |
| Maize | 0.055% | 0.711, and 0.255 of the year before |
| Soybeans | 0.137% | 1.138 |
| Rice | 0.027% | 0.755 |

For the world, 0.05 to 0.25 within a year by crop (Haile, Kalkuhl and von Braun 2013).

## Decisions

### D1. How fast do farms change their hiring?

Options:

- A. P343 = 2.32% of the gap a month in place of P41's 30%: 1 - 0.755^(1/12), the speed of the quickest of the four crops. It leaves the least change to a rule that is new.
- B. The mean of the four, about 0.6% a month. Farm jobs in China fell by a third in 13 years, and a rule that slow could hold them.
- C. A price for farm goods that never goes below their full cost, as industry has it. Farmers do sell below cost: they are many, and none sets a price.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30, behind `section.slow_farms`, off by default until the P5a gate is through.
Row: ADR 1274

## Results

Bulgaria's farm jobs in year 5 of member 0 fall from 17% of its workers to 12% in 18 months, in a country whose peg breaks on the way. Before they went from 16% to 1% in three months. What `every_part_together` does with this rule and those of RFCs 0699 to 0701 is in RFC 0701.

## What it does not do

- Crops are not planted and sold in seasons, and land has no market of its own.
- Fields that are left stay cheap to work again. In the record they come back about as slowly as they go, and P343 holds both ways.

## Spec changes

- `spec/08` 8.7, `spec/17` P343, `specs/econ/SPEC.md`, `specs/SWITCHES.md`, ADR 1274.

## Sources

- Haile, Kalkuhl and von Braun (2013), Short-term global crop acreage response to international food prices and implications of volatility, ZEF discussion paper 175.
- Haile, Kalkuhl and von Braun (2015), Worldwide acreage and yield response to international price change and volatility, AGRODEP working paper 18.
