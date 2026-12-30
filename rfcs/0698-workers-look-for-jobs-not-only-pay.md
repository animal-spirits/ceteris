# RFC 0698. Workers look for jobs, not only pay, and a run of every part

Status: accepted
Date: 2026-12-30
Design sections: 8.7, 17; ADRs 0519, 0523, 0524, 1009; the wage rule of the econ SPEC
Release: 1.0, P4 (`section.sector_switching`)
Research: the papers named below

## Summary

With every finished section on, one of two worlds of the CI pack lost half its jobs in 40 years. Without `section.sector_switching` it kept them. Two rules of that section caused it. Workers chose a sector by its pay alone, however few of its workers had a job. And each sector's pay moved with its own shortage of workers as if it were a country of its own. Both change here. The section stays off by default, and nothing changes for a run without it. A new test keeps every finished section on at once for 40 years in two worlds.

## What went wrong

In member 1 of the CI pack, year 40: 55.9% of the world's workers had work, 3% of China's. Without the section it was 96.9%.

In China builders' pay doubled within a year of a boom in building. Workers followed the pay. Once building ended, a third to two thirds of the builders had no work, but their pay fell slowly and stayed the best in the country, so few left. The next boom came eight years later, on a smaller economy.

## Decisions

### D1. What do workers compare?

Artuc, Chaudhuri and McLaren (2010), whose estimates P187 holds, compare pay. In their data everybody whose sector counts has a job.

Options:

- A. What a worker of a sector can expect to earn: its pay where they work and P192, 0.47 of it, where they don't, by the share of its workers who have work. P187 and P188 stay. Where work is as scarce in every sector nobody has a reason to move, as before.
- B. Pay alone, as before.
- C. A search for work in every sector with a finding rate of its own. The model has no vacancies or spells without work.

Recommendation: A. People without work choose their sector by the chance to find work there as much as by its wage (Pilossoph 2014, where both enter the choice). It adds no parameter.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30.
Row: ADR 1267

### D2. How far does a sector's pay follow its own shortage?

Options:

- A. A sector's pay moves by the wage rule on a mix: the part P339 = 0.05 of its own shortage of workers, and the rest of its province's over all sectors, for each skill. The stability cap of the speed reads the demand's slope mixed in the same way.
- B. Its own shortage alone, as before.
- C. The province's alone. One wage a province is what a run without the section has.

The evidence:

- A 10% fall of an industry's sales lowers its pay beside the others' by about 0.5% in the United States (Freeman and Katz, cited by Katz and Summers 1989, p. 223).
- Industries keep their place: relative pay of 1970 and of 1984 correlate at 0.91 (Katz and Summers 1989).
- In Sweden, Norway and Finland pay in an industry hardly follows that industry's prices and productivity, and in the United States more than in Germany and the three (Holmlund and Zetterberg 1991).

P339 is set in the model itself. Households buy a fifth less of one good for good, for each of three goods in turn. Two years on, for each percent that the sector's sales fell its pay fell by:

| P339 | Good 2 | Good 3 | Good 4 | Mean |
|---|---|---|---|---|
| 1 (B) | 0.56 | 0.65 | 0.55 | 0.59 |
| 0.3 | 0.23 | 0.30 | 0.20 | 0.24 |
| 0.2 | 0.17 | 0.21 | 0.13 | 0.17 |
| 0.1 | 0.10 | 0.11 | 0.07 | 0.09 |
| 0.05 | 0.05 | 0.06 | 0.03 | 0.05 |

Recommendation: A at 0.05, the measured figure. After ten and twenty years the pay has fallen by 0.12 to 0.27 for each percent of sales at any P339, more than the source says. That comes from how slowly people leave a sector (P187), and is left as it is.

Decision: A, recommended, taken under the same rule, 2026-12-30.
Row: ADR 1268

### D3. A test of every part at once

No gate line and no test had all finished sections on, so none of them showed this.

`every_part_together` in `growth_report.rs` runs two members for 40 years with every section that is finished and that the pack has tables for. `every_part_is_named` fails when a section of `specs/SWITCHES.md` is in neither its list nor the list of what it leaves out, with the reason. In every year:

| What | Limit | Why |
|---|---|---|
| The world's workers who have work | 90% or more | a convention, twice the 5% without work that a run opens with |
| Any country's | 72.5% or more | Greece in 2013: 27.5% without work |
| Prices of each of the six large economies over ten years | within 2.3 points a year of their target | Japan from 1998 to 2012: -0.3% a year (Kuroda 2016), beside a target of 2 |
| What the world makes | falls by at most 3.1% beside the year before | 2020, a year with a pandemic in it |

The limits were set before the first run of the test and stand as they were set. Trial runs of both members had been seen before, with work and prices at the end of each tenth year, but not year by year.

Options:

- A. This test in `pack-ci`, for every pull request.
- B. The same as a report. It would have shown the loss, and nobody would have had to look.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-30. Asked for in review.
Row: ADR 1269

### Left to Antonio: a line of a gate

The proposal: P8's line "runs to 2150 stay stable" is read with every finished section on, with the limits that it has. P9 measures the fit to 2011 to 2024 and needs a world that holds. Gate criteria are his (law 9), so this RFC changes none.

## Results

On the CI pack, both members, 40 years. The pack has no tables for skills, migration, settlement, the state's part of profits or public budgets, so those six sections are out until the full pack has them.

| | Limit | Member 0 | Member 1 |
|---|---|---|---|
| Least of the world's workers with work | 90% | 92.8% | 91.7% |
| Least in any country | 72.5% | 82.5%, Poland | 83.8%, Spain |
| Largest miss of a price target over ten years | 2.3 | 2.27, China | 2.22, China |
| Worst year of the world's output | -3.1% | -2.0% | -1.0% |

The first run took output in December of each year, where the record is for whole years. That was a mistake of the test. The second took whole years and missed the limit twice, by 4.2% in member 0 and 4.1% in member 1. In both years a disease had broken out by chance and took 11.8 and 10.8% of the year's hours of work. For a day the draft of this RFC let the limit fall by the hours that a disease took. Review refused that, and rightly: the limit comes from 2020, so it covers a pandemic. The fault was in how much work people drop in one, which RFC 0697 mends. The figures above are from after it.

Each world was then run with eight seeds of chance that nobody had seen, 101 to 108:

| Limit | Runs of 16 that miss it |
|---|---|
| The world's workers with work, 90% | 1 (89.7% in year 8 of member 0, seed 108) |
| Any country's, 72.5% | 0 (least 72.9%, Bulgaria) |
| Output, 3.1% | 0 (worst year -0.3%) |
| Prices, 2.3 points a year | 3, all China in member 1: 2.7, 2.5 and 2.3 |

The first row was wrong until 30 December 2026: it gave no run and a least of 91.0%. The run with seed 108 had missed the limit in one year (corrected with RFC 0701, whose rules it passes under).

The limit on output that falls with the hours lost to disease, as in the draft, would have been missed by none either. The limit on prices stays, and China's prices are an issue of their own.

Over 150 years (`YEARS=150`) both members end and meet the four limits above in every year. They also meet those of `the_run_to_2150` that they are read for: from 2100 to 2150 prices of the six large economies stay within 0.37 points a year of their target and those of the United States within 0.15. At least 91.7% of the world's workers have work in every year.

Stored results: the 20 lines `people` of `tests/golden/p2-sections.txt` move, since they have the section on. With it left out all 80 lines are the same bits before and after.

## What it does not do

- China's prices fall by about 2 points a year more than their target for decades, and by more than the limit in 3 of 16 runs. Its own issue (#1997).

## Spec changes

- `spec/08` 8.7, `spec/17` P339, `specs/pop/SPEC.md` Branch C, `specs/SWITCHES.md`.

## Sources

- Artuc, Chaudhuri and McLaren (2010), Trade shocks and labor adjustment, American Economic Review 100(3).
- Holmlund and Zetterberg (1991), Insider effects in wage determination: evidence from five countries, European Economic Review 35. Read in its abstract.
- Katz and Summers (1989), Industry rents: evidence and implications, Brookings Papers on Economic Activity, Microeconomics.
- Kuroda (2016), The battle against deflation, speech at Columbia University, 13 April.
- Pilossoph (2014), A multisector equilibrium search model of labor reallocation.
