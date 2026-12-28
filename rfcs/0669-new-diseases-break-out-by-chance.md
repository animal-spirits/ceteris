# RFC 0669. New diseases break out by chance

Status: accepted
Date: 2026-12-28
Design sections: 13.3, 14.2, 17.1; pop SPEC, econ SPEC (Production)
Release: 1.0, P8 (#222)
Research: none of its own; the sources are read below

## Summary

Default runs know no dates (ADR 0241), so a run of a century has no pandemic unless one breaks out in it. ADR 0242 decides how: a spillover in some province, traits drawn from past pathogens, a model of susceptible, exposed, infectious and recovered people on the network of travel and trade, people who keep apart when many die, and a vaccine after a while, with frequency and toll as in the record since 1600 (Marani et al. 2021). ADR 0051 has every such hazard draw by thinning. Neither is built. This RFC builds the epidemics, and says where they are simpler than ADR 0242 has them.

It takes P8's Branch F ahead of Branches A to E, which need the 50 goods pack or ADR 0108. Chokepoints are the other half of #222 and come after.

## Decisions

### D1. Does ADR 0051's library hold for 1.0?

ADR 0051 is `proposed`. `specs/p8/PLAN.md` asks for its status (O1) and names the default for its scope (O3).

Options:

- A. Accept it for pandemics and chokepoints. Earthquakes, storms, floods and eruptions are minors after 1.0, and war severity is 2.0.
- B. Accept all of it for 1.0.
- C. Leave it.

Recommendation: A, the plan's default. Each hazard brings its own frequency, severity and pooling; the draws are those of `ceteris-core::hazard`, one uniform per place and month whether or not the rate is zero.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28.
Row: ADR 1200

### D2. How often does a new disease break out, and how deadly is it?

What the record says:

- Deaths per thousand people and year of the 395 epidemics from 1600 to 1945 follow a generalized Pareto distribution above 0.001, with scale 0.0113 and shape 1.41, and 62% of the epidemics stay below (Marani et al. 2021). A correction of 2023 changed the return times. We could not read the correction itself. Glennerster, Snyder and Tan (2023) use the corrected paper: 7 of the last 20 years brought a new epidemic, and one as deadly as that of 2020 or worse comes once in 105 years. The first print had 59.
- The distribution has no finite mean, so it needs an end. They put it at 17.8, the 100 million dead that the highest estimate gives the influenza of 1918.

Options:

- A. A world rate of 0.133 a year for an epidemic above 0.001, shared over the provinces by their people, and the toll drawn from the distribution, with every draw above 17.8 counted as 17.8. The rate by province of ADR 0242 has livestock, forest edge and wildlife trade in it, which the pack does not have. With the elasticity of the density of people at 1 and the others at 0, it is this.
- B. Wait for the pack's tables.

Recommendation: A. Where a disease begins matters for its first month or two, not for its toll. #1930 tracks the tables.

Decision: A, recommended, taken under the same rule, 2026-12-28.
Row: ADR 1201

### D3. How does it spread, and whom does it kill?

Options:

- A. Every country is one population. Its people mix among themselves and, for the part of their days that they spend abroad (0.13%: 699 million arrivals in 2000, of about four days), with everybody else's. Day by day, susceptible, exposed, infectious, recovered and dying, with immunity that lasts 18 months and a vaccine after a year (Atkeson 2021). Each disease takes its speed and its ages of death from one of the five pandemics from 1918 on, by equal chance. How many of the infected die is solved for, so that the toll over three years is the one drawn in D2. No more than 30% of them die; where that falls short of the toll, the disease spreads faster instead.
- B. The same by province, on a matrix of commuting and air travel, as 13.3 has it. 4,594 provinces for 171 countries is 27 times the work, and for a month's hours of work and deaths the provinces of a country move together within weeks. It needs air passengers by route, which the pack does not have.
- C. Draw how many die of those infected, and take the toll that comes out. ADR 0242 then needs a rate fitted so that the tolls match the record, a fit for every change of the model.

Recommendation: A.

| Pandemic | People infected by one | Days between two cases | Who dies |
|---|---|---|---|
| 1918 | 1.80 | 3.3 | half are 20 to 40, 1% above 65 |
| 1957 | 1.65 | 3.5 | the youngest and the oldest, by age from Viboud et al. 2016 |
| 1968 | 1.80 | 4.0 | as 1957 |
| 2009 | 1.46 | 2.8 | 80% below 65 |
| 2020 | 3.0 | 4.85 | ten times as likely with every 19 years of age |

Decision: A, recommended, taken under the same rule, 2026-12-28.
Row: ADR 1202

### D4. What do people do about it?

What the record says:

- What a person passes on falls by a log point for every 4 deaths per million people and day, and after about nine months people do 37.5% of that (Atkeson 2021, the United States and the United Kingdom).
- Everything done in the first wave of 2020 together cut infections by 77% (67 to 85%; Brauner et al. 2021, 41 countries).
- Countries of every income lost about the same hours of work in 2020, 6.7% in poor ones and 8.3% in rich ones, though far fewer deaths were counted in the poor ones (ILO Monitor, 7th edition). They acted on what they saw elsewhere.

Options:

- A. One function of the deaths of the last weeks, half a country's own and half the world's: people cut what they pass on by at most 77%, and lose hours of work in proportion. It weakens after nine months as measured. Its slope moves with the world's income per head against 2020's, since a poorer world can afford less of it.
- B. Rules for governments fitted on OxCGRT, as ADR 0242 has it. They need its tables in the pack.
- C. No response. The record's tolls are then too large for the same disease and no work is lost but the sick's.

Recommendation: A. The hours lost at the full response, 23%, are the one figure fitted: with the toll of 2020 to 2022 the world loses what the ILO counted in the three years together, 13.8% of a year's hours (8.8, 3.6 and 1.4%).

Decision: A, recommended, taken under the same rule, 2026-12-28.
Row: ADR 1203

### D5. How does it reach the economy?

- A. Deaths go to the age groups of every province, on top of ordinary mortality, and lower the labour force from the next month on. Hours lost take that part of the work of everyone employed, at the labour share of each enterprise, and that part of their pay: in 2020 hours fell by 8.8% and what work paid by 8.3%. Employers hire and lay off as if everyone were at work. The hours that the ILO counted hold the jobs lost, so layoffs on top would count them twice.
- B. The hours lost lower the productivity that employers hire by. Tried in the first run: employers lay off 12% of all workers on top of the hours lost, and the pandemic of 2020 costs the world 10.3% of output in its first year.
- C. The hours lost leave the labour supply. Employers then see a shortage of workers and raise wages, where unemployment rose in 2020.
- D. Demand falls as well, for services in which people meet.

Recommendation: A as `section.epidemics`, off by default, which needs `section.population`. D is the larger truth of 2020 for restaurants and travel, and waits for goods that tell them apart (the 50 goods pack, #206).

Decision: A, recommended, taken under the same rule, 2026-12-28.
Row: ADR 1204

## Pass criteria

Fixed before the first run in the economy. The model of the disease alone ran before, to fit the one figure of D4.

1. With the section on and no outbreak, a run's output and prices are the same bits as without it.
2. The tolls of 100,000 epidemics follow the record's curve (Kolmogorov-Smirnov, 5%), and one as deadly as that of 2020 or worse comes every 100 to 110 years.
3. An outbreak kills what was drawn, within 2%, for each of the five pandemics.
4. On the CI pack, a disease as deadly as that of 1918 costs the world 3.6 to 8.9% of output in its worst year: 2.1% dead at 2.98 (standard error 1.27) percent of output for each percent dead, from 42 countries (Barro, Ursúa and Weng 2022).
5. On the CI pack, one like that of 2020 costs 4 to 8% in its worst year. World output fell 3.1 to 3.5% in 2020, where about 3% of growth was expected.
6. Eight members of the CI pack run for a century with the section and the population on, and none halts.


## Results

1. Met (`a_healthy_run_is_unchanged`).
2. Met: one as deadly as that of 2020 or worse comes every 108 years (`tolls_follow_the_record`). The first form of the draw, rescaled to end at 17.8, gave 113 years and missed. Counting every draw above 17.8 as 17.8 follows the record at every toll below it.
3. Met (`an_outbreak_kills_what_was_drawn`).
4. Met: 5.2% of world output in the worst year. After five years output is 1.1% lower, as are the people.
5. Met: 6.7% in the first year, 1.4% in the second and none in the third.
6. Met: seeds 1 to 8 end their century, each with 10 to 16 outbreaks (13.3 expected). The worst year of any of them costs 8.2% of output. One has an outbreak at the most that the record holds, 17.8, in year 50.

Criteria 4 and 5 were met by option A of D5, chosen after the first run, of option B, had missed 5 with 10.3%. That run had 8.1% for criterion 4. Repeated with the three sections of RFC 0666 on by default, 4 and 5 give the same figures.
