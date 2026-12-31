# RFC 0708. What a pandemic deadlier than that of 2020 may cost

Status: accepted
Date: 2026-12-31
Design sections: 13.3, 19
Release: 1.0, P8 (#2011)
Research: none; two published figures

## Summary

`every_part_together` lets the world make at most 3.1% less in a year than in the one before, the fall of 2020 (RFC 0698). That covers a pandemic as deadly as that of 2020. It can't cover a deadlier one, and the model draws those as often as the record has them. In seed 402 a disease kills 4.9% of the world's people in year 19, more than twice as many as that of 1918, and output falls by 5.6 and 5.9% in the two members.

## Decisions

### D1. Is such a disease as rare in the model as it should be?

Yes. The tolls follow the record of 1600 to 1945 (`tolls_follow_the_record`: Kolmogorov-Smirnov at 5% over 100,000 draws). One as deadly as that of 2020 or worse comes every 100 to 110 years, counted in reported deaths, as in the source. The highest toll, 17.8 deaths per thousand people and year for three years, comes once in 1,780 years.

Nothing changes.

### D2. What may the world lose in a year with a deadlier disease?

- A. The larger of 3.1% and 2.98% for each percent of the world's people that disease kills in that year, with the dead counted up to 2.1%. That is 3.1% up to 1.04% dead, and 6.3% at most.
- B. 3.1%, and 2.98% for each percent killed beyond the 0.057% of 2020 (4.48 million extra deaths, Msemburi et al. 2022). The fall of 2020 was a pandemic's too, so B counts a pandemic twice. It allows 9.2% at 2.1% dead, 3 points more than the record.
- C. As A or B, with the toll of the whole disease. It lets the first year pay for deaths of the third. The source has the deaths of a year beside the growth of that year.
- D. 3.1% in every year, and seeds with a deadlier disease count as misses. Then a run of every part fails for a disease that it draws rightly.
- E. A limit that falls with the hours that a disease takes. Refused in RFC 0698: the hours are the model's own, so a fault in them would excuse itself. The deaths are drawn from the record.

2.98 is the effect of the year's deaths from influenza on the growth of income per head in 42 countries, 1901 to 1929 (standard error 1.27; Barro, Ursúa and Weng 2022, Table 3). Criterion 4 of RFC 0669 rests on it. The estimate counts from normal growth and the test reads the fall itself, so A leaves room of about a year's growth. On the other side, the test reads total output and the estimate income per head. The dead themselves would take about 1% more of total output for each percent killed. A doesn't allow for them.

2.1% is the toll of 1918 to 1920, the worst that the record of whole years holds for the world.

Recommendation: A.

What was known when: B was written down before anybody looked at the toll of seed 402's disease. The end at 2.1% was chosen after it was known to be 4.9%, and makes the limit stricter. A came last, from a review that found the double count, after all the runs below. It is stricter than B in every year.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-31.
Row: ADR 1284

The limit of 3.1% stays for every other year. Each line of the run prints both limits.

### D3. How does a test know the dead of a year?

- A. System 226 writes the month's dead to the event log, per thousand people of the world, in each month in which disease kills. The chronicle needs the same figure.
- B. The test works it out again from the people and the state of the disease.

Recommendation: A. One count, by the system that has it.

Decision: A, recommended, taken under the same rule, 2026-12-31.
Row: ADR 1285

## Pass criteria

Set before the runs of 2 and 3.

1. The log's dead of an outbreak add up to the people missing beside a run without it, within 5% (`an_outbreak_takes_lives_and_work`). The first form had the toll that was asked, within 2%, and was a mistake of the test: the toll is solved at the income of the first day, and in the economy of the fixture 1.7% die where 2% were asked.
2. Seed 402 passes in both members.
3. So do the seeds of 601 to 700, never run before, in which a disease with 0.33 deaths per thousand people and year or more breaks out in the first 15 years by the draws of the opening population. There are 15. A miss is reported as one, and the rule stays.

## Results

CI pack, 2026-12-31, both members, every finished part on but the pegs that end (RFC 0705).

1. Met.
2. Met. Under the 3.1% alone seed 402 missed.
3. Missed by two seeds of 15.

The year of each run in which output has the least room to its limit, member 0 and member 1:

| Seed | Year | World's people killed that year | Hours lost | Growth of output | Limit | Result |
|---|---|---|---|---|---|---|
| 402 | 19 | 4.94% | 12.4% | -5.6, -5.9% | -6.3% | passes |
| 618 | 4 | 0.12% | 4.3% | 0.3, 0.4% | -3.1% | passes |
| 621 | no such disease: the people had moved by then | | | 2.5, 2.6% | -3.1% | passes |
| 624 | 11 | 0.03% | 2.0% | 1.6, 1.6% | -3.1% | passes |
| 624 | 12 | 4.40% | 4.6% | 0.7, 0.3% | -6.3% | passes |
| 626 | 5 | 0.25% | 5.8% | 0.5, 0.0% | -3.1% | passes |
| 634 | 15 | 0.18% | 10.7% | -3.7, -3.6% | -3.1% | misses by 0.6 and 0.5 |
| 656 | 5, 6 | 0.03, 0.17% | 2.0, 3.2% | 1.9, 1.8% | -3.1% | passes |
| 662 | 4 | 0.06% | 4.0% | 0.3, 0.5% | -3.1% | passes |
| 665 | 10 | 0.06% | 4.7% | -0.4, -0.5% | -3.1% | passes |
| 671 | 14 | 0.50% | 5.8% | -0.3, -0.5% | -3.1% | passes |
| 677 | 3 | 0.19% | 4.8% | -0.3, -0.2% | -3.1% | passes |
| 678 | 13 | 0.14% | 6.1% | -2.0, -2.4% | -3.1% | passes |
| 688 | 11 | 0.12% | 7.6% | -1.0, -0.9% | -3.1% | output passes, work misses |
| 691 | 8 | 0.04% | 2.3% | 1.5, 1.2% | -3.1% | passes |
| 693 | 14 | 0.05% | 3.3% | 0.6, 0.7% | -3.1% | passes |
| 696 | 7 | 0.42% | 5.6% | -0.6, -0.9% | -3.1% | passes |

Seed 634: people keep apart and lose 10.7% of their hours in the first year, when 0.18% die. Most of its deaths come in the second year, 1.18%. In 2020 the world lost 8.8% of its hours and 3.1% of its output. #2022 has it.

Seed 688: member 1 has 88.1% of the world's workers in a job the year after the disease, where 90% is asked. While people are ill employers hire, and let go afterwards. #2020 has it.

Seed 624: a disease that kills twice as many as that of 1918 costs about 2% of output in its worst year, where the record of 1918 would have at least 3.6%. #2021 has it.

The default seeds and the seeds of the P8 gate have no disease as deadly as these.

**Stored results.** The 20 hashes of `tests/golden/p2-sections.txt` whose run has people and diseases move, since the state holds the event log. With the new event left out all 80 are as before, so nothing but the log changes. The default run, the calibration and the runs of the CI pack keep theirs.

## Spec changes

- `spec/13` 13.3, `specs/pop/SPEC.md`, `specs/p8/PLAN.md`, ADRs 1284 and 1285.

## Sources

- Barro, Ursúa and Weng (2022), Macroeconomics of the Great Influenza Pandemic, 1918 to 1920, Research in Economics 76 (1).
- Msemburi, Karlinsky, Knutson, Aleshin-Guendel, Chatterji and Wakefield (2022), Estimates of the excess mortality associated with the COVID-19 pandemic, preprint of the WHO's estimates.
