# RFC 0703. Pay grows with what workers make

Status: accepted
Date: 2026-12-30
Design sections: 8.7, 12.2, 17
Release: 1.0, P8 (#2008, #2005)
Research: the papers named below

## Summary

With every finished section on, rich countries run above what they can make for decades: in member 0 Germany by 4.1% on average over 40 years and the United States by 2.0%, though their banks keep the rate above neutral. The cause is the wage rule. It lifts pay by expected inflation and by a shortage of workers, and by nothing else, so in a country where workers make 1.85% more each year pay keeps up only if workers are short by 1.5% for good (P39 = 0.1 a month). In the record people ask for the gains that they are used to. This RFC adds that. It also mends a fault that the overheating hid: pay that rises by less than the bank's target counted as a cut, so half of every such adjustment was lost.

## What the record says

Ball and Moffitt (2001) write the gain on prices that workers ask for as 1 - d of what they are used to, an average of the gains of the past whose weights fall by b a year, and d of what they make more. For the United States, 1962 to 1995 (table 1):

| b | Weight on what they are used to |
|---|---|
| Estimated, 0.515 (0.255) | 0.613 (0.205) |
| 0.50 | 0.609 (0.160) |
| 0.75 | 0.640 (0.192) |
| 0.95 | 0.619 (0.187) |

The two weights add up to one (p = 0.76), so in the long run pay grows as fast as output per worker and no shortage is needed. That the growth of output per worker reaches pay at once in full is rejected.

A second source looks at the same link without the memory: where output per worker grew a point faster over three years, average pay in the United States grew by 0.77 points (0.10) faster, 1950 to 2015 (Stansbury and Summers 2018, table 1).

## Decisions

### D1. What do people ask for?

Options:

- A. P345 = 0.4 of the growth of what a worker can make in their country, and the rest what they are used to: the average of past gains, of which P346 = 0.515 is left after a year. Both from the table, b as estimated. At the opening they are used to the growth that the country then has.
- B. As A with b = 0.95. In member 0 people adjust later: the rest of the world stays 1.4% below what it can make in the first decade (0.6% under A), the United States 1.1% above in the third (0.9%), and at the worst 90.9% of the world's workers have a job (91.6%).
- C. The growth of what a worker makes, at once and in full. The record rejects it.
- D. Nothing, as now.

What a worker can make counts capital too: where people grow faster than capital, it grows more slowly than technology.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30, behind `section.pay_growth`, off by default until the P5a gate is through.
Row: ADR 1275

### D2. When is pay cut?

ADR 0019 and P40 hold back cuts of nominal pay. With central banks on, prices and pay are kept less the trend that the bank aims at, 2% a year where that is its target. The rule compared the change of that number with 0, so pay that rose by 1% a year was treated as a cut of 1% and half of it was lost.

Options:

- A. Only what falls below the trend counts: pay that would fall in the country's own money. It is what ADR 0019 says.
- B. As now.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30. It mends `section.monetary` and has no switch.
Row: ADR 1276

## Results

On the CI pack with every finished section on, member 0, output over what each country can make, means of each decade:

| | 1 | 2 | 3 | 4 |
|---|---|---|---|---|
| United States before | +1.8 | +1.9 | +2.7 | +1.6 |
| United States with this RFC | -0.5 | +0.6 | +0.9 | -0.5 |
| With D2 alone | +1.8 | +1.9 | +2.8 | |

Its inflation hardly moves (1.4, 1.8, 2.6 and 2.2% a year).

The test of every part over 40 years (`every_part_together`), with the limits that it had before this RFC:

| Seeds | Runs | Pass | World's workers with a job, least | Any country, least | China's prices off target, most, points a year | Worst year of output beside the year before it |
|---|---|---|---|---|---|---|
| Limit | | | 90% | 72.5% | 2.3 | |
| 0 and 1, the defaults | 2 | 2 | 90.8% | 77.7% (Estonia, year 8) | 1.49 | -2.3% |
| 101 to 108, seen before | 16 | 16 | 90.6% | 72.9% (Croatia, year 9) | 1.74 | -0.3% |
| 301 to 308, unseen, run once | 16 | 16 | 91.0% | 72.7% (Croatia, year 9) | 1.62 | -0.8% |

Without this RFC the world's least was 92.1% on seeds 105 to 108 and that of any country 77.4%: the overheating hid slack. The lowest months of a country are those in which its peg gives way. Croatia loses 12 of 100 jobs in that month with the old wage rule too (seed 106), but from 92% and not from 84%. That its peg gives way at all is #1981.

Stored results: 40 lines of `tests/golden/p2-sections.txt` move, every month of the runs with money and with banks, because of D2. Runs without central banks have no trend, and their lines stay.

## Spec changes

- `spec/08` 8.7, `spec/17` P345 and P346, `specs/econ/SPEC.md`, `specs/SWITCHES.md`, ADRs 1275 and 1276.

## Sources

- Ball and Moffitt (2001), Productivity growth and the Phillips curve, Johns Hopkins University.
- Stansbury and Summers (2018), Productivity and pay: is the link broken?, PIIE working paper 18-5.
