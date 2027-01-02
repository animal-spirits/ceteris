# RFC 0727. New machines use less of what has become dear

Status: accepted
Date: 2027-01-02
Design sections: 7.2, 14.2, 17.1
Release: 1.0, P9 (#2086), early since the nightly check needs it (#1904)

## Summary

Section 7.2 and ADR 0020 have each vintage of machines fix its recipe when it is built, by cost minimisation at the prices of the day, and keep it. The code has the second half only: every recipe is that of 2000 for good. So where borders get dear, a country goes on needing what it can no longer pay for, above all fuel, and its output falls and stays down (#1904). This RFC builds the first half, behind a switch.

## Evidence

Existing machines and new ones have to be told apart, since the measured answers differ tenfold.

| What | Measured | Source |
|---|---|---|
| Energy, first year | -0.036% for 1% of a price above its past maximum, industry, 15 OECD countries, 1962 to 2003 | Adeyemi and Hunt 2007 |
| Energy, in the end | -0.52% (-0.30% and not significant where the price falls); 6.9% of the gap closes in a year | the same |
| Energy, in the end, by industry | -0.05% to -0.23% in 16 industries of 20 OECD countries, 1978 to 2013; a tenth to half as much as above | Chang, Kang and Jung 2019 |
| Energy beside capital and labour in a year | elasticity 0.005 to 0.054, United States | Hassler, Krusell and Olovsson 2019 |
| Energy, entrants against old plants | 10% dearer energy, 1% less of it in the new plant than in the old | Linn 2006 |
| Materials beside capital and labour, plants over the long run | 1.03, 0.83, 0.69, 0.78 and 0.57 in the United States' censuses of 1987 to 2007, mean 0.78 | Oberfield and Raval 2021 |

## Decisions

### D1. What does a new machine use?

- A. The cheapest mix at the prices of the day, of a nested CES: energy against all else, and within that the materials and work (with its capital) against one another. Existing machines keep their mix. What a good is made of in so far as it is the same stuff, as crude is for fuel, has no substitute.
- B. Each input by its own price alone, as the oil market's rule has it (ADR 1292). It makes things cheaper than any machine could: nothing else is used more when energy is used less.
- C. One elasticity for everything, as register P38 had it. The record has two, 0.52 and 0.78.

Recommendation: A. A new mix then costs at least as much as the old one at the old prices, and no more than it at the new ones.

Decision: A, under Antonio's standing rule (law 9, ADR 0528). `section.input_choice` is off by default, since it moves stored results. It refuses fixed recipes (S09, `econ.technology` 1).
Row: ADR 1326

### D2. How far does it go?

P38 = 0.78 for materials and P366 = 0.52 for energy, the values of the table. Neither is fitted to any run of this model, the nightly check included.

The lower estimates for energy (Chang, Kang and Jung) stand beside it as the low end of the register's range, 0.05 to 0.52.

Decision: as stated, under the same rule.
Row: ADR 1327

### D3. How fast?

P367 = 0.594% of a country's machines are replaced in a month, 6.9% in a year, the speed at which industry closes its gap in the same estimate. It lies between what equipment (14.6%) and structures (2.4%) lose in a year in this model. First-year use then falls by 0.52 times 6.9% = 0.036 for a log unit of price, which is what was measured.

- B. Have it follow each enterprise's investment. That is the mechanism of ADR 0020, but worlds without `section.capital` have no investment, and there is no estimate of it to check against. It comes after this one, as an issue.

Decision: P367, under the same rule.
Row: ADR 1328

### D4. Beside the other rules for fuel

`section.oil_market` has what is burnt of oil follow its price at once (ADR 1292). Where both are on, new machines make up what that leaves of the whole answer, so the two never add up. `section.fuel_saving` is about growth and multiplies.

Row: ADR 1326

### D5. Dear since when?

Since the section went on. The prices at which a calibrated pack opens aren't those of its recipes, so measuring from the recipes would change machines in a world at rest (the first build did: a fifth more of everything in 20 years with nothing happening). A scenario that opens with its shock takes the choice of the world without the shock.

Row: ADR 1326

### D6. Dear beside whose work, and what isn't answered? (added 2027-01-02)

Beside the work of the enterprise itself. The first build took the mean of what workers add in the province, by the value of 2000. Once sectors grow apart that mean follows the fastest of them, so work looked cheap and everything bought looked dear.

And what sectors that grow apart do to prices isn't answered here. With `section.sector_growth` the recipes follow those prices already, so that makers go on buying the same part of what they make (RFC 0717). Machines answered them a second time, and from 2100 to 2150 makers in Germany bought 34% of what they make where they buy 42% without the section. Now a price counts as far as it moves beyond what the growth of the sectors makes of it.

Decision: as stated, under Antonio's standing rule (law 9, ADR 0528).
Row: ADR 1331

## Tests, fixed before the runs

1. Without the section nothing moves, in snapshots too.
2. A world at rest keeps its machines: after ten years without a shock no factor is off 1 by more than 0.001.
3. The cheapest mix costs no more at the new prices than any near it, and at the old prices the first-order change is zero.
4. The record of 1973. In the United States the real price of energy for factories rose 2.5 times from 1972 to 1982, and they came to burn about 33% less for a unit of output (Linn 2006). In seven rich countries manufacturing used 32% less for the same mix of goods in 1988 than in 1973 (Lawrence Berkeley Laboratory), and the United States' 2.7% a year then was hardly faster than its 2.5% a year in 1958 to 1973 (ACEEE), so a part of the fall, and perhaps most of it, isn't the price's. Given that price path the section should make 1% to 6% less after four years, 10% to 17% after ten, and after sixteen less than the whole 32% of the record. It would be wrong if it made more than the record. (These bands stood in the test before its first run.)
5. The nightly check (borders ten times as dear, month 120) is run with the section at borders 8 to 12 times as dear, with its limit of 5% unchanged, and the result is reported whichever it is. No value above changes after it. One run with the fault of D5 was read before this was written down; the values date from before it.

## Results

1. Met: the goldens pass unchanged, and `machines_survive_a_snapshot`.
2. Met: on the CI pack at rest the mean factor is 1.000 and output 1.000 after ten years; after the first choice no factor is off by more than 1e-11.
3. Met: `new_machines_use_less_of_what_is_dear`.
4. Met: 2.4% less after four years, 11.3% after ten, 20.1% after sixteen (`machines_answer_the_seventies_slowly`). So new machines account for a third of what the United States' factories saved by 1982 and, at this price path, for under two thirds of what seven countries did by 1988. What is left is not in the model.
5. The CI pack with borders dearer for ten years, frictionless as in the nightly check, output at the opening's prices over the opening's. "All" is everything made, which the check reads; "net" is that less what makers used, both at the opening's prices:

| Borders | All, month 120: without, with | All, years 6 to 10 | Net, years 6 to 10 | Net, year 10 |
|---|---|---|---|---|
| 8 times | 0.980, 0.965 | 0.955, 0.947 | 0.949, 0.961 | 0.969, 0.978 |
| 9 times | 0.976, 0.962 | | | |
| 10 times | 0.939, 0.959 | 0.908, 0.915 | 0.902, 0.932 | 0.940, 0.966 |
| 11 times | 0.920, 0.962 | | | |
| 12 times | 0.913, 0.959 | 0.870, 0.913 | 0.868, 0.931 | 0.919, 0.966 |

The check's month is within its 5% with the section and not without. That pass is thin and partly chance: that month's figure moves by up to four points from one year to the next in years 10 to 20, and after 20 years it is 0.945 with the section and 0.923 without. At 8 and 9 times it is worse with the section, since a maker that needs fewer parts for the same good counts as less made. Net of parts the section gains at every border measured, 1 to 6 points.

Run on 2027-01-02, CI pack, after D6 unless it says otherwise:

- The rate rises of P5a and P5b: every line met, 32 worlds each.
- 40 years with every part, worlds 0 and 1: every limit met.
- The run to 2150 **misses** in worlds 0 and 1, which both pass without the section. Prices, work and what makers buy are as without it. But oil in Germany gets half as dear beside work, makers use 40% more of it for a unit, and its warehouses run empty from 2100 on while the price hardly rises. British oil and Japanese coal do the same, and American and Japanese oil stand at 0.47 and 0.39 of their usual stock where at least a half is asked. Ten of 44 worlds without the section have stocks that drift (#2196), but those drew prices that hardly answer stocks, and these two didn't.
- The small map's lines of the literature check (RFC 0350) hold with it on. One gets close: with borders a tenth dearer the middle country loses 1.21 times what the gains formula says, 1.13 without it and at most 1.25. The full pack stands at 1.21 without it.
- Borders ten times as dear, in the world with savings: the middle country loses 1.5 times the formula's, and 3.3 times without it (RFC 0730).

So it stays off.

## Spec changes

- `spec/07` 7.2 (as built), `spec/17` (P38 set; P366, P367 new), `specs/econ/SPEC.md`, `specs/SWITCHES.md`, `specs/COUPLINGS.md`.

## Known limits

- Energy that got cheaper is answered as energy that got dearer. In the record the answer to cuts is 0.30 and not significant. Some of the oil that runs out in the runs to 2150 may come from that.
- Machines are replaced at one pace, whatever a firm invests.
- Nobody saves energy without a price. The record has such a trend, and it may be most of the fall after 1973.
- One wage for the work and the capital in value added: dear machines and dear work aren't told apart.

## References

- Adeyemi, O. and Hunt, L. (2007). Modelling OECD industrial energy demand: asymmetric price responses and energy-saving technical change. Surrey Energy Economics Discussion Paper 115.
- American Council for an Energy-Efficient Economy, report E901, as read for the United States' rates.
- Chang, B., Kang, S. J. and Jung, T. Y. (2019). Price and output elasticities of energy demand for industrial sectors in OECD countries. Sustainability 11.
- Hassler, J., Krusell, P. and Olovsson, C. (2019). Directed technical change as a response to natural-resource scarcity. Sveriges Riksbank working paper 375.
- Lawrence Berkeley Laboratory report on manufacturing energy use in eight OECD countries, read at https://escholarship.org/uc/item/1754p151
- Linn, J. (2006). Energy prices and the adoption of energy-saving technology. MIT CEEPR working paper 2006-012.
- Oberfield, E. and Raval, D. (2021). Micro data and macro technology. Econometrica 89.
