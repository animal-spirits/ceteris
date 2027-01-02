# RFC 0726. People move for what their pay buys, and for the chance of a job

Status: accepted
Date: 2027-01-02
Design sections: 6.5, 14.2
Release: 1.0, P4 (#2049)

## Summary

Section 6.5 has people weigh expected wages, the wage times the chance of a job (Harris and Todaro 1970), and the plan of P4 has real ones. The model reads the wage alone, valued at the currency's rate. So a place where jobs go or living gets dearer repels nobody, and a currency that falls drives people out though prices at home stay. This RFC gives migration the expected real wage, behind a switch.

## Decisions

### D1. What does a place offer?

`ln(w / P) + ln(chance)`: the province's wage over its own price level, times the part of its people with a job over that part at the natural rate of employment.

- A. Both at the weight of the wage. Across the states of the United States in 1973 to 1988 the two weigh the same: over three years a move answers relative jobs by 0.36 and relative real pay by 0.35 (Treyz, Rickman and Shao 1992). More people move inside countries than between them (RFC 0580, D3).
- B. A larger weight for jobs. Between 30 developed countries in 1980 to 2010 the response to employment is 4.5 to 5.6 and to wages 0.7 to 0.9 (Beine, Bourgeon and Bricongne 2013). Somebody who moves far has a job in mind more than a wage. But a province has one value in this model, for those who come from near and far, and a weight of 6 would be wrong for most moves.
- C. A weight of its own for each kind of move. It takes a second value for each province, and a second choice of the dispersion P16.

Recommendation: A, with the gap to B written down as a known limit: the model understates how much moves between countries answer a slump.

Decision: A, under Antonio's standing rule (law 9, ADR 0528).
Row: ADR 1324

### D2. What happens at the start?

The costs are the ones that give the flows of 1995 to 2000 at the start's wages (ADR 0989). With another measure of what a place offers they would give other flows.

- A. At the switch the costs and values take up what differs between the two measures, so every move stays as likely as it was. Only what changes after the start moves people.
- B. Leave the costs. Flows would jump in the first months wherever prices or jobs open away from their base.

Recommendation: A. It is exact in closed form: with `du` the difference in a province, its value rises by `du / (1 - beta)` and the cost from o to d by `beta` times the difference of the two.

Decision: A, under the same rule.
Row: ADR 1325

`section.expected_wages` is off by default until the P4 verdict, since it moves the stored run of P4's sections. It needs `section.migration`.

## Tests, fixed before the code

1. Without the section nothing moves, in snapshots too.
2. A province that loses a tenth of its jobs at the same wage loses people, and so does one where everything gets a tenth dearer. Without the section neither does.
3. While nothing changes the same people move with the section as without it. On the CI pack every country gets its table's arrivals within 10% in the first year.
4. Where wages and prices double nobody moves for it.
5. The response to income stays that of ADR 0990.

## Results

1. Met: the goldens pass unchanged, `the_section_needs_migration_and_survives_a_snapshot`.
2. Met: `people_leave_where_jobs_go_or_living_gets_dearer`.
3. Met: `a_calm_year_moves_the_same_people_and_money_moves_nobody`, and `migration_switches_on` on the CI pack.
4. Met in the first of these.
5. Met by form: pay enters as the wage did, `yearly_flows_answer_income_as_ortega_and_peri_measure`.

What it changes, in ten years from 2000 on the CI pack with today's defaults, people by country against the run that goes by the wage:

| | Largest changes | Germany | United States | Italy |
|---|---|---|---|---|
| A calm run | Latvia and Croatia +0.24%, Estonia +0.17% | +0.08% | +0.07% | +0.05% |
| Borders three times as dear | Estonia -52%, Latvia -50%, Croatia -35% | +5% | +1% | -7% |
| The same, with `section.stock_credit` | Malta -64%, Latvia -47%, Estonia -46% | +1% | -2% | +1% |

In the second and third run Estonia and Latvia have 1 to 2% of their jobs left after ten years, and by the wage alone hardly anybody leaves. So the size of the move there is that of the slump, which no country of the record has had; that small countries lose nearly all work behind dear borders belongs to #1904.

## Known limits

- Moves between countries answer a slump less than in the record (D1, B).
- The chance of a job is that of the whole province, not of somebody's schooling or trade.
- Nobody weighs what they send home, so a currency that falls abroad changes nothing for those who would send.

## Spec changes

- `spec/06` 6.5, `specs/pop/SPEC.md` (Migration), `specs/SWITCHES.md`.

## References

- Beine, M., Bourgeon, P. and Bricongne, J.-C. (2013). Aggregate fluctuations and international migration. Banque de France working paper 453, tables 2 to 4: https://publications.banque-france.fr/sites/default/files/medias/documents/working-paper_453_2013.pdf
- Harris, J. and Todaro, M. (1970). Migration, unemployment and development: a two-sector analysis. American Economic Review 60, 126 to 142. Not read again for this RFC.
- Treyz, G., Rickman, D. and Shao, G. (1992). The REMI economic-demographic forecasting and simulation model. International Regional Science Review 14, 221 to 253. Its equation 30, read in a report to the California Air Resources Board: https://ww2.arb.ca.gov/sites/default/files/classic/research/apr/past/98-719d.pdf
