# RFC 0661. What not working is worth moves with what work pays

Status: accepted
Date: 2026-12-28
Design sections: 8.7, 14.2, 17.1 (P302); econ SPEC (wage floor)
Release: 1.0, P5b (#1904, #1907)
Research: none of its own; the sources are read below

## Summary

Nobody works for less than z = 0.47 of the base wage in the province's own consumer prices, grown with productivity (P192, ADRs 0566 to 0570). A country that loses its trade cannot pay that. At twice the border costs of 2000 Estonia has 21% of its people of 2000 at work after twelve years and Malta 8% (#1904). This RFC lets the floor fall and rise with what work pays in the country, as its own source finds.

## Decisions

### D1. Does the floor stay where 2000 had it?

What the record says:

- The value of not working falls and rises with what work makes, with an elasticity of more than 0.8 and close to 1 in most specifications (Chodorow-Reich and Karabarbounis 2016, the source of the 0.47; read in Wang and in Hall's discussion, since the paper's own page did not open).
- Reservation wages move with unemployment by about as much as wages do in the United Kingdom and Germany (Koenig, Manning and Petrongolo 2024).
- People in poor countries work more, not less: 75% of adults have work in the poorest third of countries and 54% in the richest (Bick, Fuchs-Schündeln and Lagakos 2018). A floor fixed at a rich country's income would have most of them idle.
- When the trade of the Soviet bloc collapsed, employment fell by about 30% in Estonia and Hungary and 20% in Slovakia and Slovenia from 1989 to 1998 (Scharle). Countries whose real wages fell less lost more jobs (Gorodnichenko, Mendoza and Tesar 2012).

Options:

- A. The floor of each province is multiplied by `x_c^P302`, `x_c` the country's mean real wage of last month over that of the base grown with productivity. A province poorer than its country still stops at 0.47 of what the country pays, as people there have the country's benefits and can move.
- B. Keep it. It contradicts the source of its level.
- C. No floor. The wage of a province whose value added cannot pay one then goes to zero, the corner that RFC 0428 closed.
- D. The province's own wage in place of the country's. The floor would then never bind.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28.
Row: ADR 1186

### D2. How much does it move?

Options:

- A. P302 = 0.8, the least that Chodorow-Reich and Karabarbounis find. At 0.8 a floor that binds in a whole country comes to rest at 0.47 to the power 5, 2% of the base wage, so the corner stays closed.
- B. 1, their usual value. Nothing then stops the wages of a whole country, and the corner opens again.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-28.
Row: ADR 1187

### D3. How is it switched on?

Options:

- A. `section.outside_option`, off by default. It goes on at the next approval of stored results (#1907), together with the same change in the reference model, whose frictionless equilibrium shares the floor (ADR 0566).
- B. On at once. Stored results with borders ten times dearer would move, and the reference and the agents would part.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-28.
Row: ADR 1188

## Pass criteria

Fixed before the first run on a pack. CI pack, the sections of the rate-shock gate with banks and `section.output_target`, as on #1904.

1. The tests below pass.
2. With borders twice as costly for 32 years every country has at least 70% of its people of 2000 at work in year 12: employment fell by at most 30% over the decade in which the Soviet bloc's trade collapsed.
3. With borders ten times as costly the run finishes 20 years and no country's output goes to zero (below 1%).
4. A run without a shock is the same bit for bit with the section on.
5. No stored result moves.

## Results

Measured 28 December 2026 on the CI pack with `dear_borders`, the sections of the rate-shock gate with banks. "At work" is over the people at work in 2000.

| Border costs | Beside the gate's sections | Floor | Run | Fewest at work in year 12 | Lowest output in year 12 |
|---|---|---|---|---|---|
| x2 | none | fixed | stops in year 32, Slovenia's prices 600 times higher | Malta 8%, Slovenia 15%, Estonia 21%, Slovakia 27% | Malta 0.15, Slovenia 0.19 |
| x2 | none | moves | 32 years | Italy 79%, Belgium 84%, Latvia 85%, Malta 87% | Malta 0.33, Bulgaria 0.49 |
| x2 | `output_target` | fixed | 32 years | Malta 6%, Slovenia 20%, Estonia 24%, Slovakia 26% | Malta 0.10, Slovenia 0.28 |
| x2 | `output_target` | moves | 32 years | Malta 49%, Spain 59%, Czechia 73%, Slovenia 77% | Malta 0.35, Bulgaria 0.49 |
| x10 | none | moves | stops in year 7 | | |
| x10 | `output_target`, critical inputs | moves | 20 years | several countries at zero | zero |

1. **Met.** All four tests pass.
2. **Missed in the setting named**, with `section.output_target` on, by Malta and Spain. **Met without it**, which is how the gate and every other run has it, since that section stays off (RFC 0658). There the moving floor also cures the stop at twice the border costs, which only `section.output_target` had done.
3. **Missed.** At ten times the costs countries still go to zero. With `section.output_target` a likely cause is that enterprises hire for what they expect to sell, and sales vanish with incomes. It was not traced, and stays open on #1904.
4. **Met.** The fixture's run is the same bit for bit, and members 0 to 3 over twenty years on the CI pack, with banks, print the same figures.
5. **Met.** No stored result moves.

The slump on the way is deeper than any on record. With the moving floor Italy has 16% of its people at work in year 1 and Slovenia 23% in year 8. The data had falls of 30% at most. All borders getting twice as costly in one month has no precedent, but the depth is a finding of its own.

## Known limits

- The elasticity comes from business cycles in the United States, far smaller than these losses. Benefits are paid by the country, and the model has none of its own here.
- P302 does not differ by country.

## Spec changes

- 8.7, 14.2 (the switch), 17.1 (P302); econ SPEC, wage floor. The switch has the tag 0x3A6E_6F4D in the snapshot.

## Tests

- `world/tests/rfc0661.rs`: floors fall by the elasticity where a country's wages halve and stay elsewhere; a calm run does not change; a country whose floor binds keeps more people at work; a snapshot keeps the switch.
- `dear_borders` prints how many people have work.

## References

- Bick, A., Fuchs-Schündeln, N. and Lagakos, D. (2018). How do hours worked vary with income? Cross-country evidence and implications. American Economic Review 108(1).
- Chodorow-Reich, G. and Karabarbounis, L. (2016). The cyclicality of the opportunity cost of employment. Journal of Political Economy 124(6). Quoted from Hall's discussion and from Wang, B., The fundamental surplus revisited, University of Sheffield.
- Gorodnichenko, Y., Mendoza, E. and Tesar, L. (2012). The Finnish great depression: from Russia with love. American Economic Review 102(4).
- Koenig, F., Manning, A. and Petrongolo, B. (2024). Reservation wages and the wage flexibility puzzle. Working paper, June 2024.
- Scharle, Á. Job quality in post-socialist accession countries. Budapest Institute, final draft.
