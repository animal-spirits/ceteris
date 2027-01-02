# RFC 0735. Pupils make up the steps that they leave too early for

Status: accepted
Date: 2027-01-02
Design sections: 6.3; specs/pop/SPEC.md; ADRs 0730, 0731, 0918
Release: 1.0, P4 (#2226)

## Summary

The yearly rates of schooling (ADR 0730) are fitted so that five yearly steps take an age group from what it had in 1995 to what it has in 2000. In a run people leave a group at an even rate every month (ADR 0918), so one pupil meets no January in it and another ten. Who meets fewer than five never makes them up. So every country ends with less schooling than its own rates give: in the Netherlands 80% finish secondary school instead of 97%, in Germany 84% instead of 99.7%. With this RFC a pupil who leaves a group makes up the step at the chance that is missing.

## Decision

### D1. Where is the missing part made up?

With `m` the yearly chance of a step and `x` the part of a group that leaves it in a month, `q` is the part of those who enter the group that leave it with no step taken, where as many enter in every month. With `a = (1 - x)^12` and `g = (1 - a) / (12 x)`, the part of them who are there just before their first January,

`q = 1 - g + g (1 - m)(1 - a) / (1 - a (1 - m))`.

Five steps would leave `(1 - m)^5`, and that is never more than `q` where people stay five years on average.

- A. Who leaves a group makes up the step at the chance `1 - (1 - m)^5 / q`. The people in a group stay as they are, and who enters the next has what the rates give.
- B. All steps are taken on leaving a group and none within it. Then 15 to 19 would have what 15-year-olds have, which isn't what the record of 2000 says.
- C. Higher rates, fitted to the run's own way of ageing. For Germany, where 70% of those who can go on do so in a year, even a rate of 1 leaves one in eleven behind.
- D. Single years of age. That is five times the cells for every step of the population.

Recommendation: A.

Decision: A, under the owner's standing rule (law 9, ADR 0528). It amends ADR 0730: a person moves up one level at most in January, and one at most on leaving a group.
Row: ADR 1339

Those who make up a step are counted like those who enter at 15 (ADR 0731): per country, sex, group and level a carried total, shared over the provinces.

## Limits

1. With people of a constant number entering, every country of the small map has at 35 what five steps in each group give, within 0.1 points for primary and secondary school and 1 point for higher education.
2. People are conserved in every cell but for the steps, exactly.
3. Without population every result stays as it is to the last bit.
4. Births and people of 2010 on the small map go to the coordinator before and after. They decide nothing here: this is the kernel doing what the fit assumes.

Limit 1 was found by hand before it was written: 0.0 points for secondary school and 0.7 at most for higher education. The numbers are not news then, and the test holds them.

## Results

2027-01-02, the small map.

1. Met (`every_country_gets_the_schooling_of_its_rates`).
2. Met (`every_flow_is_conserved_by_cohort_cell`).
3. Met. Of the stored hashes only the 20 `people` lines of `tests/golden/p2-sections.txt` change.
4. To July 2010, with migration, against the same run without the mend: births move by -0.38% in Ireland at the most, people by -0.21% there, and secondary schooling at 20 to 39 by up to +7.9 points (the Netherlands). No country crosses the P4 gate's line, births within 0.3 of the United Nations'. Outside it stand Malta, Sweden and the rest of the world, before and after:

| | Births, without | With | United Nations |
|---|---|---|---|
| Malta | 1.69 | 1.69 | 1.38 |
| Sweden | 1.59 | 1.59 | 1.97 |
| Rest of the world | 2.759 | 2.752 | 3.07 |

By 2050, with growth: births move by -0.37% at the most (the Netherlands), people by -2.8% (Ireland) and -0.2% in the world, and secondary schooling at 20 to 39 by up to +14 points (the Netherlands).

## Spec changes

- `specs/pop/SPEC.md`: the step made up, and the carries.
