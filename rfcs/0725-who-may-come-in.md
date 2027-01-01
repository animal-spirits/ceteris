# RFC 0725. A scenario can limit who comes in, and change how easily people move

Status: accepted
Date: 2027-01-01
Design sections: 6.5, 14.2, 17.1
Release: 1.0, P4 (#2048)
Amends: ADRs 0109 and 0993 (the weight of the diaspora)

## Summary

The model admits people from abroad under a yearly cap and turns the rest away (ADR 0109), and no country starts with a cap (ADR 0993). Nothing could set one, so that part never ran outside tests. This RFC gives scenarios the cap, and the ease of moving between two countries or inside one. It also settles what the two free numbers of admission are once there is a cap.

## Decisions

### D1. How is a cap set?

`admission_cap.<country>`, a policy edit: at most so many persons from abroad a year.

- A. A cap in persons, a twelfth of it each month, room that is left going to the next months of the year. Set in the middle of a year it starts with that month's twelfth, whoever came before. Any number above those who apply is no cap, so a large one lifts it, and 0 closes the country.
- B. A factor on the arrivals of 2000. It says nothing of persons, and laws set numbers: the United States' visas by country and category, Switzerland's contingents.
- C. Counting this year's arrivals against a cap set in July. It would close the country for the rest of a year that had been open.

Recommendation: A.

Decision: A, under Antonio's standing rule (law 9, ADR 0528).
Row: ADR 1321

### D2. How is the ease of moving set?

Section 14.2 has "migration cost x 0.5" as an example. The costs of this model are what is left once its flows equal those of 1995 to 2000 (ADR 0989), in units of the dispersion P16. Somebody in ten thousand who moves a month makes the cost over that dispersion about 9, and half of it would send 100 times as many. So a factor on the cost is a number that nobody can choose well.

- A. `migration_ease.<origin>.<destination>`, a multiply edit on the odds of a move against staying, from every province of the one country to every province of the other. 2 means twice as many go in the first month, and more or fewer later as wages answer. With the same country twice it is the ease of moving inside it. It takes `nu ln` of the factor off the cost.
- B. A factor on the cost, as 14.2 words it.

Recommendation: A. It is also how the record reads. In the flows of 1973 to 2012 a visa for travel goes with 26% fewer arrivals, which is 0.74; ten years after it is brought in they are 20% lower, and three years after it is lifted nearly 30% higher (Czaika and de Haas 2017). Free movement in the European Union raised a member's stock of migrants from the others by 28% (CPB discussion paper 385).

Between two countries whose people don't move to each other in the run the edit is refused: the model has no cost for a move that nobody made (RFC 0580, D1).

Decision: A, under Antonio's standing rule (law 9, ADR 0528). It amends the example in 14.2.
Row: ADR 1322

### D3. Who is let in under a cap, and who comes all the same?

The weight of the diaspora, P17. A country that has to choose lets in more of those who have people there, mostly as family.

- A. The chance of an applicant goes with one plus the persons of the origin who live there, to the power P17 = 0.25. Beine, Docquier and Ozden (2015) split what a diaspora does to arrivals in the United States into the help it gives and the admission it makes easier. They measure this same form, `ln(1 + M)`, and the second part is 0.247 for 1990 to 2000. For 1980 to 1990, before the rules for families were widened, it is 0.083.
- B. ADR 0109's weight `1 + chi s`, with s the origin's share of the country's residents from abroad. Nobody has measured chi. For an origin with a small share it does nothing, whatever its value, and for a large one it grows in step with the share.

Recommendation: A. P17 is then a number from the literature and no longer free.

The irregular share P170, the part of those turned away who come all the same. In Europe 10% more rejected asylum requests go with about 3% more irregular migrants found, and 10% more refused visas with about 5% more (Czaika and Hobolth 2016). So it is above zero. These are elasticities of persons found, not a share of those refused, and no source read gives one. P170 is 0.1, the middle of ADR 0109's range of 0 to 0.2, and stays free: a run that turns on it tries both ends.

Both act only under a cap. They start with a run's first one and are then edits of their own, `migration.diaspora_weight` and `migration.irregular_share`. A run without a cap keeps every bit, in its snapshots too.

Decision: as above, under Antonio's standing rule (law 9, ADR 0528).
Row: ADR 1323 (P17, P170)

## Tests, fixed before the code

1. Without these edits every stored result stays.
2. From the month a cap is set admissions never exceed it, in the year and in each month with what is left of it, and the run until then is the one without the edit.
3. Of those beyond the cap, P170 come.
4. A factor of 2 doubles the odds of a move, and those to other countries stay.
5. Nobody is lost.

## Results

1. Met: the goldens pass unchanged.
2. Met: `a_cap_holds_from_the_month_it_is_set`, and on the CI pack `a_cap_halves_who_comes_in`.
3. Met in the same two.
4. Met: `the_ease_of_moving_is_the_odds_of_a_move`.
5. Met in the first.

CI pack, 2027-01-01, commit of this PR, one year from 2000. The rest of the world is the country that takes in most, since most countries are in it:

| | Come in a year | Let in |
|---|---|---|
| As in 2000 | 2,063,054 | all |
| A cap of 1,029,758, half of the table's flow | 1,133,224 | 1,029,758 |
| Moving there twice as easy from every country | 4,112,892 | all |

Of the 1,033,296 whom the cap turns away in that year 10.0% come all the same.

## What it does not do

- Those who come all the same pay no extra cost and live as the others do. ADR 0109 wanted the cost.
- A visa also keeps people from going back (Czaika and de Haas 2017 find fewer departures too). Here the ease of each direction is its own edit.
- Refugees come with conflict, which 1.0 doesn't have.

## Spec changes

- `spec/06` 6.5, `spec/14` 14.2, `spec/17` P17 and P170, `specs/pop/SPEC.md` (Migration, Parameters).

## References

- Beine, M., Docquier, F. and Ozden, C. (2015). Dissecting network externalities in international migration. Journal of Demographic Economics 81, 379 to 408. Read as CESifo working paper 3333: https://www.ifo.de/DocDL/cesifo1_wp3333.pdf
- CPB Netherlands Bureau for Economic Policy Analysis, discussion paper 385. Estimating migration changes from the EU's free movement of people principle. Summary read: https://www.cpb.nl/en/publication/estimating-migration-changes-from-the-eu-s-free-movement-of-people-principle
- Czaika, M. and de Haas, H. (2017). The effect of visas on migration processes. International Migration Review 51, 893 to 926: https://heindehaas.org/wp-content/uploads/2018/12/the-effect-of-visas-on-migration-on-migration-processes-2017.pdf
- Czaika, M. and Hobolth, M. (2016). Do restrictive asylum and visa policies increase irregular migration into Europe? European Union Politics 17, 345 to 365. Read as working paper 84 of the International Migration Institute (2014): https://ora.ox.ac.uk/objects/uuid:a8ee4ee9-ca03-4c7a-bf5c-4c02cefd41d3/files/srj430508q
