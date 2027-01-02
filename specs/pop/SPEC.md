# Population SPEC

Status: partly built (P4 Branches A to D behind their switches: cohorts, mortality, fertility, education, disease, labour segments by skill and sector, migration and admissions, settlement; system order and checks by RFC 0469; ADRs 0031, 0032, 0033, 0074, 0105, 0109 and 0167 accepted by RFC 0335)
Phase: P4
Design sections: 6.1 to 6.3, 6.5, 8.6, 8.7, 15.4, 17.1, 19.2, 19.4; ADRs 0031, 0032, 0033, 0074, 0095, 0105, 0109, 0167, 0236, 0241; plan `specs/p4/PLAN.md`

## Purpose

`ceteris-pop` (a module of `ceteris-econ` until the first branch decides otherwise) owns people:
how many there are by cohort cell, how they age, die, are born, learn, switch sector, and move
between provinces and countries. It supplies labour supply by skill to `specs/econ/SPEC.md`
(Labour) and receives wages, prices, spending and fiscal levers from it. It does not own
ethnicity, religion, ideology or grievance (P6), pensions and fiscal rules (P5a), conflict and
climate hazards (P7, P8), or the moving-equilibrium calibration (Branch F, `specs/econ/SPEC.md`
Calibration). Population is conserved by construction: every flow is a pair of integer
transfers between cells.

## State components

Cell key `c = (province p, age group a, sex s, education e)`. The pack's age bands are five
years, 0-4 to 95-99, plus 100 and over: 21 bands (ADR 0722). The kernel holds age 0 apart from
ages 1 to 4: 22 age groups, `a = 0` age 0, `a = 1` ages 1 to 4, `a = 2..20` the five-year bands
5-9 to 95-99, `a = 21` 100 and over (ADR 0919). Education `e` in {none or in school,
below secondary, secondary, tertiary}: 4 levels (attainment is carried by the cohort for life
once reached, ADR 0032). Counts are `u64` persons, never `f64`, so conservation is exact.

| Component | Entity | Type | Units | Initialized from |
|---|---|---|---|---|
| Cohort count N | cell (p, a, s, e) | `u64` | persons | `econ_cohorts` (ADR 0717): WIC reconstruction (`wic-reconstruction`) 2000 by country, sex, band and level, where it has no country, the shares of the donor that P2's rule (same World Bank region, closest log GDP per person; every candidate where none is in the region) picks among the reconstruction's countries (ADRs 0724, 0727); scaled to UN WPP's 1 January 2000 by country, sex and band (ADR 1036), a country without WPP rows sharing its sovereign's, else its host's (CYN in CYP, SOL in SOM), by pack persons (ADRs 0728, 0742), then to provinces by the econ pops' education shares, evenly where they have no persons (ADR 0729), largest remainder so totals match those exactly |
| Age carry | cell | `f64` | persons; each (country, age group, sex)'s sum in [-0.5, 0.5] while its expected exits have never exceeded its persons less its deaths since the start of the run, else reported | zero; the cell's exact cumulative exits less its integer cumulative exits (see Equations, carried totals and ageing; ADRs 0936, 0938) |
| Death carry | cell | `f64` | persons; each country's sum in [-0.5, 0.5] | spread over its (country, age group, sex) (Equations, carried totals; ADR 0956); the start plus the cell's exact cumulative deaths less its integer cumulative deaths (see Equations, carried totals and mortality; ADRs 0934, 0938, 0955) |
| Birth carry | (province, sex) | `f64` | persons; each (country, sex)'s sum in [-0.5, 0.5] | zero; the province's exact cumulative births of the sex less its integer cumulative births (see Equations, carried totals and fertility; ADRs 0935, 0938) |
| Entry carry | (province, sex, level from 1) | `f64` | persons; each (country, sex, level)'s sum in [-0.5, 0.5] | spread over its country's provinces with anyone below 15 (Equations, carried totals; ADR 0962); the start plus the province's exact cumulative entrants from 10-14 into 15-19 at that level or above less its integer ones (see Progression, entry; ADR 0961) |
| Brass level alpha | (country, education) | `f64` | logit units | `econ_mortality` (ADRs 0895, 0896): national level 0 on the country's own standard, which bands 0 to 2 use; education 0 at 0 and education 1 to 3 at the levels giving e15 gaps of 1, 3, 5 years over it, on a reference standard from 15 solved so the 2000 cohorts' education mix reproduces each band's national rate by sex; per province offset zero; a band and sex without persons takes the education shares of the nearest band below it with some, else education 0 alone (it has no deaths in 2000, so the shares only place the reference there); a country without adults takes the row and standard of the country whose WPP rows it uses, else the World table's line (ADR 0735); built by `ceteris_pack::econ::mortality` (#1673) |
| Brass slope beta | country | `f64` | | `econ_mortality` (ADR 0895): 1, the standard being the country's own WPP 2000 table by sex; a country without its own tables takes those of the WPP rows its cohorts use, its sovereign's or host's (ADRs 0728, 0734, 0742) |
| Fertility quantum TFR | (province, education) | `f64` | births per woman | `econ_fertility` (ADR 0719): WPP 2000 TFR times education ratios, scaled to WPP over women 15 to 49; the country's value; a merged country's parts weighted by their women 15 to 49 (ADR 0738); a country without such women takes the row of the country whose WPP rows it uses, else the World row (ADR 0739) |
| Fertility tempo mean age mu | (province, education) | `f64` | years | `econ_fertility` (ADR 0719): WPP 2000 mean age at childbearing with education offsets, recentred; the country's value; a merged country's parts weighted by their births (ADR 0738); fallback as TFR (ADR 0739) |
| Education drivers (A3) | country | `f64` | real income and person-months, real education spending (minor units) and student-months, references, ratios | sums zero, references unset, ratios 1; system 223 sets each reference from the first year measured (#1647) |
| Progression rate m_e | (country, sex, start band 10-14..30-34) | `f64` | yearly share | `econ_progression` (ADRs 0720, 0730, 0731): yearly rates fitted so the kernel reproduces the WIC reconstruction's 1995 to 2000 cohort change, survival by education removed; band 10-14 the entry split into 15-19; a country outside the reconstruction takes its cohort donor's |
| Headship rate h | (country, age band, sex, education) | `f64` | households per person | `econ_headship` (ADR 0721): UN Demographic Yearbook table 50 households by age and sex of the reference person, the census nearest 2000 within 1995 to 2005, over WPP population of that year; each age group's rate at every band inside it, zero below 15; a group's households are its All households row, else its size rows only where they cover every size from one person to an open group, a sex whose groups all leave out sizes reads as one with no rows, and one mixing such age groups with complete ones is unusable (ADR 0775); a record with only both-sex rows, used after any record by sex, is split by sex in the pattern of its nearest WPP group with records by sex, each band keeping its households (ADRs 0767, 0768); a record with only all-ages households, used after any record by age, takes that group's age and sex pattern scaled to its households, by sex where it has rows by sex (ADRs 0771, 0773); a country without a record takes the population-weighted rates of its WPP subregion, then region, then every record (RFC 0497); one value across education (marked shortcut, #1405) |
| Cause-group alpha_k (Branch B) | (country, cause group) | `f64` | logit units | research pack only (NC data, ADR 0050) |
| Prevalence by disease (Branch B2) | (province, age band, disease) | `f64` | share | MAP (ADR 0182); TB from data.who.int, CC BY 4.0 (ADR 0744); HIV from UNAIDS, user-fetch only, so the paid build has no HIV term (ADR 0743) |
| Segment share (Branch C) | (province, sector, skill) | `f64` | share of the skill's labour supply | 2000 enterprise labour split by `econ_sector_skill`, the tertiary share of labour pay by country and good from the WIOD Socio-Economic Accounts (ADRs 1007 to 1009) |
| Segment wage (Branch C) | (province, sector, skill) | `f64` | ratio to the province wage | the country's premium, `econ_skill_premium` (ADRs 0521, 1007) |
| Expected segment wage (Branch C) | (province, sector, skill) | `f64` | log ratio to 2000 | zero (ADRs 0524, 1009) |
| Workers by skill (Branch C) | (enterprise, skill) | `f64` | efficiency units | the pay shares above on 2000 labour (ADR 1007) |
| Settlement class split (Branch D3) | (province, class) | `u64` | persons | `econ_settlement`: GHS-SMOD over GHS-POP, rural/town/city (ADRs 0994, 0995) |
| Admission account (Branch D2) | country | `u64` | persons this year | zero each year; its cap is `Q_d` |
| Diaspora stock | (origin country, destination country) | `u64` | persons | `econ_migrants.stock` (ADR 0988) |
| Departure carry (Branch D1) | cell | `f64` | persons; each origin province's sum in [-0.5, 0.5] | spread over its origin province (Equations, carried totals; ADR 0956); the start plus the cell's exact cumulative departures less its integer cumulative departures (see Migration; ADRs 0937, 0938) |
| Destination carry (Branch D1) | choice-set entry (origin, destination other than the origin) | `f64` | persons | zero; the entry's exact cumulative flow less its integer cumulative flow (ADRs 0929, 0933) |
| Admission carries (Branch D2) | choice-set entry (admitted, irregular); destination country (irregular total) | `f64` | persons, the country's in [-0.5, 0.5] | zero; the entries' exact cumulative admitted and irregular persons less their integer ones over the months a cap bound, the country's its total's target less integer (ADRs 0931, 0933) |
| Settlement carries (Branch D3) | (province, class) for departures, in [-0.5, 0.5], and for the rescale; (province, class, class) for the split | `f64` | persons | zero; departures target less integer, the split and rescale exact cumulative flow less integer (ADRs 0932, 0933) |

## Pack tables (ADRs 0716 to 0721)

Built owner-side from the fetch cache (`un-wpp`, `wic-reconstruction`, `un-dyb`); the CI pack
fixture carries the same tables. A missing column in a source fails the build.

| Table | Key | Content |
|---|---|---|
| `econ_cohorts.arrow` | province, band 0..20, sex, education 0..3 | persons `u64`; bands 0 to 2 all at education 0 |
| `econ_mortality_standard.arrow` | country, sex, age x = 0, 5, ..., 100 | l_std at x, radix 1: the country's WPP 2024 2000 table to 15, its reference table of ADR 0896 above; life expectancy e at x, WPP's national (reference only: the open band closes on the country's `econ_mortality` e100, ADR 0723); the CI pack's rest of world built from its members' summed cohorts and person-weighted national monthly risks (ADR 0897), a band and sex where it has no persons (no deaths to keep) at each member's risk there on the education shares the builder gives an empty band, weighted by the member's persons of that sex over all bands (equally if none has any), its e at each edge from that table by the e15 rule (trapezoid to 100, then `l_100 e100`); the committed CI pack holds ADR 0718's World table keyed (sex, age), which every country reads, until the owner-side build cuts it again (marked shortcut, #1673) |
| `econ_mortality.arrow` | country | beta (1), national alpha (0), alpha by education 0..3 (education 0 at 0), e100 by sex (ADR 0723), `rate_gap`: the largest relative gap of the kernel's 2000 death rates by age group and sex (the mean over the 2000 cohorts of each education level's Brass hazard, times the group's rate factor, groups with persons) against WPP's m, groups 0 and 1 against its rows of ages 0 and 1 (ADRs 0897, 0958); the World line's at its one level against the World table's; the CI pack's rest of world, which has no WPP rows, the largest of its members', a bound on its own; by sex and kernel age group 0..21, from the national WPP 2024 2000 table (not the education-adjusted standard): the rate factor `m_a / h_a` (groups 0 and 1 from WPP's age-0 and age-1 rows, the open group 1) and the exit rate `l_{a+1} / L_a` (groups 0..20; zero-mortality rule as in Equations, ageing), and the country's 2000 births and `L_0` by sex for the age-0 start; a `PARTS` country's from the life table of its parts' pooled rates: each band's deaths and exits to the next band pooled over the parts' WPP 2000 persons of the sex and band, ages 0 and 1-4 over band 0-4's persons split in the ratio of each part's `L_0` to `L_{1-4}`, then `l_{b+1} = l_b x / (m + x)`, `L_b = l_b / (m + x)`, `e_100 = 1 / m_100`, `e_x = T_x / l_x`, births summed; a country with one part as its part's, bit for bit (ADRs 0917 to 0920, 0941 to 0943) |
| `econ_fertility.arrow` | country, education | TFR (births per woman), mu (years); Boolean columns `tfr_estimated` (tertiary's ratio) and `mu_estimated` (the offsets) mark the estimates (ADR 0740) |
| `econ_progression.arrow` | country, sex, start band 2..6 | rho into education 1, 2, 3 (ADR 0720, the record) and rate into 1, 2, 3: start band 2 the fitted entry split `r_k` (ADR 0731), bands 3..6 the fitted yearly rates `m_{b,k}` (ADR 0730); clamped ratios and rates counted in the build log |
| `econ_fertility_trend.arrow` | country | `before` and `now`, births per woman ten years before the origin and in its year, WPP's, a country of several economies their mean by the people of the origin; `known` false and zeros without figures; optional (RFC 0722) |
| `econ_headship.arrow` | country, band 0..20, sex | `h` (households per person, in [0, 1], zero in bands 0 to 2), `year` of the census (0 on a fallback row), Boolean `fallback` (the rates are a group's, not the country's own); a country split from both-sex rows or scaled from all-ages households has its own `year` and `fallback` false; the build log counts the records (those scaled from all-ages households among them, which count toward the data test's floor of 50), the fallback levels, the clamped bands, the unusable records and the records with groups that leave out sizes (ADR 0775), and names the split and scaled countries with their group's level (RFC 0497, ADRs 0767, 0771, 0772) |

The CI pack's rest of world takes its members' rates by the people they act on (ADR 1192): `tfr` by the women from 15 to 49 of the level, `mu` by
births, `rho` and `rate` into level k by those at level k - 1 in the band (at band 2 the whole band), `h` by persons. Its mortality is ADR 0897's.

Derived, not stored: working-age population and households.

**Labour force and heads (RFC 0583, `people.rs`).** Every month opens by reading the econ pops, one per
province and level (below secondary with none, secondary, tertiary), off the cohorts. A pop's labour force is
the pack's times its persons aged 15 to 64 now over those at the switch, so its participation rate holds
(ADR 1004). Its heads are the pack's times its adults (15 and over) now over then, and a province's pops are
then scaled so that all its heads move with its persons, children included (ADR 1005). Where the start had
nobody at a level, those who come join at the province's heads and labour force per person. A pop never
falls below one person, or its start where that is less (marked shortcut: an emptied province keeps a
token of labour, so that its market clears). `L^s_i = sum_k e_k LF_k` follows. Labour (E1), the pops' demand per person
(E3), transfers, the rebate and one-off payments by head (E4, 232) read them; shares in profits stay the owners' of 2000,
and potential output is at the natural-rate employment of the labour supply of the month (ADR 1006). Each
country's money grows with the output its workforce adds (ADR 1011, econ SPEC, Moving reference). They are
state, in the snapshot after the population section.

**Run switch (RFC 0373, ADRs 0417, 0418; #729).** The tick-0 module-switch edit
`section.population` builds the section from these tables (`ceteris_econ_io::population`); a
pack without `econ_cohorts` refuses it by name, and one with it needs every table above but
`econ_headship`, which is read where the pack has it (the CI pack has it). A run's
provinces are the economy's (pack provinces with value added, `specs/econ/SPEC.md`): each
takes its pack province's `econ_cohorts` counts, and the persons of pack provinces outside the
economy are not carried, as their econ pops are not; band 0 is split between ages 0 and 1 to 4
as Equations, ageing, says (`Cohorts::from_bands`), and every carry starts at zero. A pack whose
`econ_mortality` has none of the life-table columns (built before RFC 0556; the committed CI
pack until it is cut again) refuses the switch by name, `econ_mortality life-table columns
(RFC 0556)`, and one with some of them and not others fails the read naming the first missing;
there is no fallback to the yearly fifth or to the Brass band risk. The columns are, by sex
(`male`, `female`), `m_over_h_{sex}_{a}` for groups a = 0..21, `exit_{sex}_{a}` for a = 0..20,
`m0_{sex}`, `l1_{sex}`, `big_l0_{sex}`, `m1_{sex}`, `big_l1_{sex}`, then `births`; the run reads
the factors, exits, `big_l0` and `births`. Ageing, mortality,
fertility and education progression are on, each province at its country's rows (#1653):
mortality at its country's `econ_mortality_standard` survivorship (its own WPP 2000 table to
15, its reference table above; ADRs 0895 to 0897) and `econ_mortality` slope, national level
(bands 0 to 2), level by education (from band 3) and e100 by sex; a standard keyed by sex and
age alone, which the committed CI pack holds until it is cut again, is every country's (marked
shortcut, #1673);
fertility at its country's `econ_fertility` TFR and mu by education, with tempo drift
`mu_rate` zero (P165 is not built); progression at its country's `econ_progression` rates and
entry split, which P164's two elasticities let answer school budgets and income (ADR 1338). From the second year alpha and the
TFR move once a year (ADRs 1175 to 1177 and 1189 to 1191). Nothing reads households yet.

**Bounds (ADR 0236).** With 4,594 provinces: 4,594 x 22 x 2 x 4 = 808,544 cells (ADR 0919), 6.5 MB as `u64`
(three per-cell scratch arrays for flows double it). The size is constant to 2150: cells are
fixed, only counts change. Migration works on cell-by-destination flows over a sparse choice set
of at most `K_d` destinations (provinces within the cost radius, the largest cities, foreign
gateways, one pooled nest per country; `K_d <= 64`, to be confirmed by the D1 spike): flow
scratch is at most 808,544 x 64 x 8 B = 414 MB if materialized, so flows are computed per
(origin province, education) and consumed immediately, never stored: working set one origin's
row, about 64 x 22 x 2 floats. Snapshots add 6.5 MB per frame before compression.

## Equations

Register codes P164 to P170 are those of RFC 0335 (the ADRs wrote them provisionally as P60 to P65, P126 and P127; ADR 0167's labour loss is P169, ADR 0109's z is P170).

**Carried totals (ADRs 0934 to 0938).** Deaths, exits, births and migration departures are rounded
as a total over a group of members, never member by member. A group whose members expect `e_i`,
with `E = sum_i e_i`, takes `U = min(cap, max(0, round(E + R)))`, `round` half away from zero,
`cap` the sum of its members' caps and `R` the sum of its members' carries; `U` is shared over the
members by the carried split of ADR 0929 (see Migration) with weights `e_i / E`, each member
capped, ties to the lowest index in province-major cell order, and each member's carry becomes its
exact cumulative flow less its integer one. A group with `E = 0` takes nothing and keeps its
carries. `E + R - U` is the group's new `R`, within [-0.5, 0.5] while the cap does not bind and
never pushed above its old value by the cap when `E` is at most the cap, so the group's cumulative
flow stays within one half person of its exact flow from the start of a run while `E` has never
exceeded the cap: always for deaths and departures (expected flows never exceed persons; for
departures as `mu_move` is a share in [0, 1], see Migration) and
births (no cap), not always for exits (a month whose expected exits exceed the persons less the
deaths leaves `R` above one half, and a later month need not bring it back). Each member's carry
stays within one person of `R w_i` while the targets below zero sum to more than -1, and otherwise
within `(1 + g) (H_n - 1) + g (H_{n-1} + 1)` above it and `1 + 2 g` below, plus its start, for `n`
members with `|R|` at most `g` through the run, `H_n = 1 + 1/2 + ... + 1/n`: it does not grow with
the run, and no rule that does not know the coming months' weights does better than `H_n - 1` (ADR
0964). Both hold while no member's cap binds in the split; a capped member's carry is not bounded.
Carries are not clamped; a decode refuses one that is not finite (ADR 0938), and a carry column
whose absolute values sum beyond `f64::MAX / 4` (#1745): every group a carried total or split sums
lies in one column, so with `S` its sum of absolute carries each target is within `2 S + U` of
zero and each new carry within `S + E + U`, finite. A split target's floor at or above `2^64`
saturates, and every floor is then held to `U` as an integer, so a finite carry of any size within
the bound splits without halting and every split that did not halt before is unchanged. A month moves a column's sum by less than `2^90` persons, as every share that sets a carried
flow is in [0, 1] (Migration, #1747; the rates below), so no run from zero carries writes a snapshot near the
bound. Births have no cap, so a birth carry past the counts would be born whole: a decode also
refuses birth carries whose absolute values sum beyond `2^53` persons, which a run on fewer than
`2^33` women does not reach within `2^18` months (#1743).

**Rates of the carried flows (#1743).** An exit rate `x_a` is twelve times a monthly share in
[0, 1]; so are the births a woman bears a year in each childbearing band, at a finite mean age
and drift; a rate factor `m_a / h_a` is finite and at least zero, a cell's annual death rate
`m_c` at least zero (infinite where its Brass risk is 1) and an added risk `extra_{p,a}` at least
zero. System 220 halts naming the first that is not, before it moves anyone, and a decode of the
demography refuses it; the pack reader holds `exit_{sex}_{a}` to [0, 12] and the TFR to [0, 60].

**Start of the carries (ADRs 0956, 0962).** The death, departure and entry carries start a run spread. The members
of each group below that hold someone start at `(rank + 0.5) / m - 0.5`, `m` their number and `rank`
a member's place among them by its phase `frac((j + 1) a1 + (g + 1) a2)`, `j` its place among those
`m` in the group's order, `g` the group's index, both from 0, `a1 = 0.7548776662466927` and
`a2 = 0.5698402909980533` (the reciprocal and the squared reciprocal of the real root of
`x^3 = x + 1`), ties to the lower `j`; other members start at zero. The groups are the cells of a
(country, age group, sex) for deaths, `g` the (age group, sex), the cells of an origin province
for departures, `g` the province, and for entries the provinces of a country with anyone below 15,
one carry each per (sex, level), `g` the (sex, level). Each group's carries sum to zero, so its total keeps its one half
person from the first month. From zero the units of a small total go for years to its largest
members, for deaths the oldest cells (#1756). Exits and births are frequent enough to start at zero;
so are the moves whose carries ADRs 0929, 0931 and 0932 start at zero: small destinations and
provinces stay within the square root of their expected movers from the first year (#1759). In every carried total a member
expecting nothing has cap zero, births included: it takes nothing and keeps its carry.

**Ageing (Branch A1).** Every month, persons in group `a` move to `a + 1` for `a < 21`; group 21
is absorbing. The expected movers of a cell are `N_c x_a / 12` on the month-start stock, `x_a =
l_{a+1} / L_a` the life table's exit rate of the group (`L_a = d_a / m_a`, `d_a = l_a - l_{a+1}`,
WPP's country table by sex: rows 0 and 1 for ages 0 and 1 to 4), at the same time as the month's
deaths. The movers are a carried total per (country, group, sex) below the open group, over
its (province, education) cells, each cell expecting `N_c x_a / 12` and capped at `N_c - D_c`
(ADRs 0918, 0936). Where a group's `m_a` is zero (equal survivorship at both edges) its deaths are zero,
its rate factor is 1 and `L_a = n l_a`, so its exit rate is `1 / n` (ADRs 0917, 0918). A
stationary life table is reproduced exactly (study 2026-12-23, finding 7). At the start of a run
each country's age-0 target by sex is its 2000 births times `L_0` times the sex's share (105 to
100), capped at the country's band-0 persons of that sex; the target is apportioned over the
country's provinces in proportion to their band-0 persons of that sex by largest remainder
(ties to the lowest province index), each province's share taken from its band-0 cells of that
sex (all at education 0) and held to their count, ages 1 to 4 keeping the rest (ADR 0919); a
`PARTS` country takes the rows of the life table of its parts' pooled rates (ADRs 0920, 0941, 0942). Education progression stays yearly on tick
`t mod 12 = 0` of the cohort calendar (the cohort tick count, not a date: ADR 0241).

**Mortality (A2).** Per band `a`, sex `s`, education `e`, province `p`:

    logit(1 - l_x) = alpha_{c,e,t} + beta * logit(1 - l_x^std)

`l_x^std` is country c's `econ_mortality_standard`, its own WPP 2024 2000 table by sex to 15 and its reference table above (ADRs 0895, 0896). Every level of country c moves by the same `d_c`, set once a year by system 223 before
the year's deaths (ADRs 1175 to 1177, `health.rs`). `e_c(d)` is the period life expectancy at birth of both sexes, each group dying at the mean rate of its persons by education. In the first month
`v = P290 / (-de_J/dd)` for the leader J, the country of the largest `e_c(0)` among those of P319 = 100,000 persons (ADR 1214), and `u_c = ln(e_c(0) / e_J(0)) - P291 ln(y_c / y_J)`, `y_c` GDP per person of 2000 over the country's price level, relative to that of the countries from P213's high-income floor. In year t
`d_c` solves `e_c(d_c) = e_J(-v t) (y_c g_c / (y_J g_R))^P291 exp(u_c 2^(-t / P292))`, `g_c` the drivers' income ratio, a P293-year running mean, and `g_R` its mean over the high-income countries by their persons of 2000. Health spending is
not in it. In Branch B alpha is the sum of cause-group components:
`alpha = sum_k alpha_k` plus additive hazards (epidemics, conflict, famine, heat) that are zero
until P7 and P8. A cell's annual death rate is `m_c = h_c * m_a / h_a`, `h_c = -12 ln(1 - q_c)`
the hazard of its Brass monthly risk and `m_a / h_a` the national 2000 table's band rate over its
constant hazard for the group and sex, held at its 2000 value as alpha moves (a marked shortcut);
the open group's `m` is `1 / e_100` (ADR 0917). Deaths are a carried total per country over its
cells, each cell expecting `N_c min(m_c / 12 + extra_{p,a}, 1)` on the month-start stock and
capped at `N_c`, so every country's cumulative deaths from the start of a run stay within one
half of their expectation, as expected deaths never exceed persons (an interval starting mid-run within one person, the entering sum
less the leaving one) (ADR 0934). The country's `U` is shared in two steps (ADR 0955): over its 44
(age group, sex) groups by the carried split with exact total `E`, weights `E_g / E` of their cells'
expected deaths, the sums `R_g` of their cells' carries and their counts as caps, then each
group's `U_g` over its cells by the carried split with exact total `E_g` and weights `e_i / E_g`, each
cell capped at `N_c`, ties to the lowest index in both; `R_g` is not stored. Every death
removes one from `N_c` and adds nothing elsewhere, so conservation is `births - deaths + net
migration`.

The standard is read at the 21 edges `x = 0, 5, ..., 100`; the Brass monthly risk `q_c` of a
group below the open one is its pack band's survival ratio `l_{b+1} / l_b` spread over 60 months
(ages 0 and 1 to 4 both band 0-4's), `h_c = -12 ln(1 - q_c)`. The open group 21 dies at the
life-table rate `m = 1 / e_100` (Preston, Heuveline and Guillot 2001, ch. 3), its factor 1, with
`e_100` the country's WPP 2000 life expectancy at 100 by sex, the same at every education, and
not responding to alpha: a marked shortcut (ADR 0723). The factors and exit rates are the
builder's from the national table (`ceteris_pack::econ::mortality::life`); the CI subset's rest
of world takes its members' death and exit rates weighted by their persons in each group (age 0
and ages 1 to 4 split as a run starts), its factor that rate over its own band hazard, its
rows of ages 0 and 1 weighted by its members' births and its births their sum.

**Fertility with tempo (A2, ADR 0032).** Quantum:

    TFR = TFR^min + (TFR^max - TFR^min) * sigma(gamma_0 - gamma_e e^f - gamma_y ln y - gamma_u urban + gamma_m child mortality)

(spec 6.2; not built). As built (ADRs 1189 to 1191 and 1212, `births.rs`), system 223 moves the levels of `econ_fertility` once a year, before the
year's education. `T_c` is the mean of the country's rates over its women from 15 to 49 by education. Above P304 = 1.77,
`T'_c = T_c - (P303 + f_c P365^t) min(1, T_c - P304)`, and below it `T'_c = P304 - P318^(1/5) (P304 - T_c)`, with `section.small_families` less `g_c P368^t`. `f_c` is the country's own pace (RFC 0722): the yearly fall of its TFR from 1990 to 2000 in the pack's `econ_fertility_trend` over the mean of
`min(1, T_c - P304)` in those years, less the median country's; 0 where that mean is under a half and without the table. `g_c` is by how much more a year the TFR of a country below P304 at the origin fell in those years than P303 makes of it (RFC 0731). Each level's distance to secondary's is then scaled by `w(T'_c) / w(T_c)`,
`w(T) = min(1, max(0.12, (T - 1.5) / 1.5))` of ADR 0719, and all levels by one factor so that their mean is `T'_c`. Schooling moves
`T_c` through the women. Age-specific rates follow a parametric schedule (Hadwiger or Gamma) whose mean age
`mu` is shifted by tempo (P165: responds to female education and housing cost). Births in period of
sex s are a carried total per (country, sex) over its provinces, province p expecting `B_p r_s`,
`B_p = sum_a ASFR_a(mu) N_{p,a,female,e}` and `r_s` the sex's share of the biological ratio 1.05
male per female (data constant, not free), with no cap (ADR 0935); newborns enter age 0,
education none. The test fixes
a postponement and checks period TFR falls while cohort completed fertility does not
(Bongaarts and Feeney 1998).

**Education progression (A3).** `econ_progression` gives, by country and sex, yearly rates
`m_{b,k}` into level k for bands b = 3..6 (15-19 to 30-34) and an entry split `r_k` for band 2,
and `f` is the response of P164 to household income and to education spending per student
over it (ADRs 0032, 1337): per country c,
`f_c = clamp((0.3 + 0.7 spend_c / spend_ref_c)^eps_spend (income_c / income_ref_c)^eps_income, 0, 2)`,
0.3 the part that families pay (P369), and every province takes its country's `f` (#1647). A rate `m` is
`1 - (1 - m)^f` at f, so nearly certain steps hardly move and a cut counts as much as a rise (ADR 1337).

- Income: each tick system 220 adds, per country, its pops' household income of the tick (E4's
  record, `EconWorld::income`) over the country's consumer price level (the consumption-weighted
  buyer price index monetary policy reads), and the pops' persons. `income_c` is the sum over
  the sum of person-months since the last education tick: real household income per person over
  the year.
- Spending: with the fiscal system on, each tick system 232 adds, per country, the tick's
  education spending (the education share of `spending_share` applied to the tick's revenue)
  over the same price level, and the cohort persons in bands 2 to 6 (10-14 to 30-34, the bands
  `f` acts on), the students. `spend_c` is spending per student-month over `income_c`, over the year: teachers'
  pay rises with everyone's, so a budget that only keeps up buys the same school (ADR 1337).
  With the
  fiscal system off nothing is added and `spend_c / spend_ref_c` stays 1.
- On the education tick system 223 measures both before progression and clears the sums. A
  measure becomes its reference the first time it is positive and stays fixed: a run starts in
  January 2000, so the reference is the first year's, the 2000 value, held in the state and the
  snapshot. A ratio is `max(measure, 0) / reference`; it is 1 until a reference exists, and a
  country with no persons (income), no students or no income (spending) in the year keeps its ratio. A
  month in which a country's price level is not observed (no finite buyer price) adds nothing.

- With `section.school_trend` (ADRs 1340, 1341), from the second year on and before progression, system 223 raises the fitted
  rates of the steps into levels 1 and 2. With `s = (1 - r_k) prod_b (1 - m_{b,k})^5`, the chance never to take step k, and g the
  country's pace, `s' = s / (s + (1 - s) e^g)` and every `1 - r_k` and `1 - m_{b,k}` goes to the power `ln s' / ln s`, so the odds
  rise by `e^g` a year. g is the least squares slope of the log odds of step k over pack bands 6 to 12 (ages 30 to 64) of
  `econ_cohorts`, where 0.5% to 99.5% took it and three bands at least tell it, else 0.

- Entry (ADR 0731): every month's exits of group 10-14 at education 0 enter 15-19 at levels
  0..3 with shares `1 - r1`, `r1 (1 - r2)`, `r1 r2 (1 - r3)`, `r1 r2 r3`, each `r_k` taken as
  `1 - (1 - r_k)^f` at the year's f, carried (ADR 0961): per (country, sex) those reaching level k
  or above, k = 1, 2, 3 in turn, are a carried total over the country's provinces, each expecting
  its exits times the shares of levels k to 3 summed and giving at most those of its exits that
  reached k - 1; a level's entrants are those reaching it less those who go on, and at a level of
  share zero everyone goes on.
- Bands 3 to 6 (ADR 0730): on the education tick progression runs before that month's ageing, from the top level
  down, moving the share `1 - (1 - m_{b,k})^f` of each cell `k - 1 -> k` by apportionment, so a
  person moves at most one level in January.
- On leaving a group (ADR 1339): people leave bands 3 to 6 at an even rate every month, so a pupil meets fewer or more of the
  five yearly steps that the rates are fitted to. With m the year's share, x the monthly exit rate of the band, `a = (1 - x)^12`
  and `g = (1 - a) / (12 x)`, `q = 1 - g + g (1 - m)(1 - a) / (1 - a (1 - m))` of those who enter leave without the step, and a
  month's exits at level k - 1 enter the next band at k with chance `max(1 - (1 - m)^5 / q, 0)`, one level at most. Per
  (country, band, sex, k) they are a carried total over the country's provinces, at most the exits. Test
  `nobody_leaves_the_ages_of_schooling_short_of_a_step`.
- Fit (ADRs 0730, 0731): the builder chooses the rates so that this step, run five years
  without deaths on the reconstruction's 1995 stock of each band, gives the 2000 attainment the
  ratios imply, and the entry split so that the stationary 15-19 stock has the reconstruction's
  2000 15-19 attainment.

Attainment above 34 is fixed. Headship: `households_p = sum h_{a,s,e} N_c`, used by housing
demand (8.7) and consumption's household size.

**Cause groups and disease (Branch B).** `alpha_{c,e,t} = alpha_comm + alpha_ncd + alpha_inj`
(ADR 0033); communicable component trends with income, health spending, urbanization;
non-communicable with income and ageing; injuries with conflict and roads. Disease state
(ADR 0167): prevalence `x_{p,a,d}` evolves by compartmental incidence-and-exit with coefficients
fitted offline per region; disease deaths replace the part of the communicable component they
carry (no double counting: test `zero_prevalence_equals_the_cause_group_path`). Untreated
prevalence lowers effective labour per worker.
B2 kernel (`disease.rs`): per disease, monthly `x' = x + inc (1 - prev c_p)(1 - x) - (exit + treat_exit c_t) x`;
excess death probability `x * excess_q (1 - treat_eff c_t)` is added to the Brass monthly q
(`Cohorts::die_with`), so zero prevalence is the cause-group path bit for bit; labour factor is
`1 - sum x * loss (1 - treat_eff c_t)` weighted over working bands. Coverage is a lever in [0, 1],
bought from the health budget by `coverage_from_budget`. Excess is over the cause-group path;
the communicable component is not yet reduced by the disease share (open until fitted).

**Epidemics (RFC 0669, `epidemic.rs`).** With `section.epidemics` on, province `p` starts a new disease in a month with chance
`(1 - (1 - P305)^(1/12)) N_p / N`. Its toll `T`, deaths per thousand people and year, is `min(P306 + P307 / P308 ((1 - u)^(-P308) - 1), P309)`.
Each country holds the shares `S`, `E`, `I` of its people and the dying `X`, in steps of half a day:
`S' = -b S J + w (1 - S - E - I) - v S`, `E' = b S J - E / d1`, `I' = E / d1 - I / d2`, `X' = m r_c I / d2 - X / 30`, deaths `X / 30`, with
`J = (1 - 2 P314) I + 2 P314 I_world`, `b = R / d2 (1 - P315 q_c)`, `w = 1 / 547.5`, and `v = 0.004` from day 365 on. `R`, `d1`, `d2` and the risk by age
behind the country's mean risk `r_c` are those of one of five pandemics. People react by
`q_c = f(day) (1 - exp(-P310 / P315 y (D_c + D_world) / 2))`, `D` the deaths of a day, `y` the world's real income per head against 2020's, `f` falling from
1 to P311 around day 285, and lose `P313 q_c^2` of their hours (ADR 1264). The part P336 of those who start to pass it on (`E / d1`) falls ill and misses
`P337 min(1, (m r_c / P336 / 0.025)^P338)` of a month's work, P337 three weeks (ADR 1266). `m` is solved by bisection for a toll of `3 T` in 36 months; where `m r = 0.3` falls
short, `R` is. After 36 months the epidemic ends. The log gets the month's dead per thousand people of the world, over all epidemics (`DISEASE_DEATHS`, ADR 1285). The deaths of a month add to the death chances of system 220 by the risk of each age group, and the
hours lost take `(1 - lost)^{s_L}` of next month's output of an enterprise with labour share `s_L` (econ SPEC, E0).

**Skills and switching (Branch C, ADRs 0105, 0519 to 0524, 1007 to 1010; `segments.rs`).**
`section.skills` splits a province's workers into two groups, high = tertiary and low = the rest, and
`section.sector_switching` into its sectors, one per good. With both on a segment is (province, sector,
skill). With both off E1 has one market a province and nothing changes.

*Skills.* Enterprise e turns workers N_k, in P42 efficiency units, into the labour L of its production
function by the CES in share form, s = P186, and pays its unit cost at segment wages w_k:

    L / L0 = ( sum_k theta_k (N_k / N0_k)^{(s-1)/s} )^{s/(s-1)}
    c / w0 = ( sum_k theta_k (w_k / w0_k)^{1-s} )^{1/(1-s)}
    N_k / L = (N0_k / L0) ( (c / w0) / (w_k / w0_k) )^s

A subscript 0 is 2000 and w0 the province's wage then. theta_k is the group's share of e's labour pay.
With S_k the province's supply of a group and S their sum, base wages are w0_l = w0 / (q S_h/S + S_l/S)
and w0_h = q w0_l, q = premium_c ebar_l / e_h: mean earnings a head then stand at the country's premium
(`econ_skill_premium`), ebar_l the low group's mean efficiency. theta_h has the odds of the good's row of
`econ_sector_skill` times a factor x_i, the root of sum_e theta_h L0_e = w0_h S_h / (w0 S) sum_e L0_e;
N0_k = theta_k w0 L0 / w0_k. So every enterprise keeps its bill w0 L0, and both groups work at the
province's rate 1 - u*. A table that is missing refuses the switch by name.

*Wages.* E1's labour target is taken at each enterprise's own c, capped as in the econ SPEC, and split
by N_k / L. A segment's wage moves by the wage rule on its own excess demand, the speed capped as P03d
caps it, on the larger of its demand's slopes along a common move of all wages and along a move of the
premium: their maximum is the sum of the own and the cross effect. The floor is the province's times
w0_k / w0. `EconWorld::wage` is the mean of the segment wages by labour supply; the state keeps the
ratios to it, so what sets or converts the province wage carries the segments with it. Each group's pay
goes to its own pops by efficiency units (E2, system 232). With the split by sector, what moves a segment's wage is
the part P339 of its own shortage of workers and the rest of its province's over all sectors, by skill, and the
cap of the speed reads the slope mixed the same way (ADR 1268). With frictionless settings the premium at which
demand has the proportions of supply and the level at which it is (1 - u*) S are found in turn; the
sector split is refused there (ADR 1010).

*Switching (system 225).* Every month every worker of sector o and one skill chooses again:

    P_od = a_d e^{x_d / omega} k_od / sum_j a_j e^{x_j / omega} k_oj,  k_oo = 1, k_od = e^{-cost / omega}

with cost and omega P187, x_d the expected log of what a worker of the sector earns over the province's wage
against 2000, a weighted mean with weight P188 on the newest month, and a_d the sector's pull. A worker earns the
sector's wage times `z + (1 - z) h`, h the share of the sector's workers who are employed and z = P192 (ADR 1267). The pulls make the shares
n of 2000 stationary at x = 0: detailed balance gives a_o (a_o (1 - k) + k A) = n_o, A = sum a, solved for
a_o at given A and for A by bisection. A sector without workers in 2000 has no pull and stays empty.
Shares are fractions of the province's labour supply of the skill, which follows the cohorts (ADR 1004).
Then the jobless move (ADR 1270): with n_d the shares after that step and `l_d = h_d n_d` the sector's jobs,

    n'_d = n_d - P340 (n_d - l_d) + P340 sum_o (n_o - l_o) l_d / sum_o l_o

With as many jobless in every sector as many leave each as come. Under fixed prices nobody moves.

**Migration (Branch D, ADRs 0109, 0074, spec 6.5).** Monthly share `mu_move`, in [0, 1], of each
(origin province, education, age band, sex) reconsiders; destination shares by logit:

    mu_od = exp((beta V_d - m_od)/nu) / sum_k exp((beta V_k - m_ok)/nu)

Costs and starting values are inverted at the switch (`migration_start.rs`, ADR 0989): with `s_od`
the share of o's persons the table moves to d in a month and `u = ln w`,
`V_o = (u_o - nu ln s_oo) / (1 - beta)` and `m_od = beta (V_d - V_o) - nu ln(s_od / s_oo)`, `m_oo = 0`.
The shares come from `econ_migrants` (ADRs 0991, 0992). Inside a country, province pairs share its
flow by `N_o N_d d^-1.35`, `d` the great-circle km between pack centroids, each origin keeping its 40
strongest; between countries both ends share by persons, matched along the province order, over each
origin country's 24 largest destinations and each destination's 3 largest origins, scaled to the
destination's total.

`V` by the Caliendo-Dvorkin-Parro recursion, one update per tick, on utility `ln(w_p e_c)`: the province wage valued in the numeraire at its currency's rate, 1 without the currency layer, so units never differ across a border (ADR 0714, #1358). With `section.expected_wages` on (off by default, RFC 0726) it is `ln(w_p / P_p) + ln(L_p / L*_p)`: the wage over the province's price level, and those in work over those in work at the natural rate (ADR 1324, `expected_wages`); at the switch `V` rises by `du / (1 - beta)` and `m_od` by `beta (dV_d - dV_o)`, so every share stays (ADR 1325). International admissions, for a country
under a cap `Q_d` (none is at the start, ADR 0993; `admission_cap.<country>` sets one from a tick on, ADR 1321): if
`sum_o A_od > Q_d / 12` the destination rations proportionally to `A_od` weighted by a
diaspora preference `(1 + M_od)^chi`, `M_od` the persons of the origin country who live in the
destination (ADR 1323); rejected applicants stay, and a fraction `z`,
in [0, 1], of them migrate irregularly. `migration_ease.<origin>.<destination>` multiplies the odds of a move against staying and takes `nu ln` of the factor off `m_od` (ADR 1322). Settlement classes (D3): within a province, class
shares move by the same logit with short distances; cities grow with agglomeration net of
congestion (P167), slum share rises when housing supply lags (P168). Class utility is
`u_pc = r_c(y) + ln w_p + B_pc + A_c ln(N_pc + 1) - P167 N_pc / H_pc`: the class real wage is the
province wage times `exp(r_c)`, `r_rural = 0`, so at fixed `y` a wage change common to a
province's classes moves no class (ADR 0698). `r_c` is P213, the selection-adjusted real premium
(ADR 0699), piecewise linear in `ln y` between its three anchors and flat outside (ADR 0700); `y`
is the pack's GDP per capita in current USD near 2000 (WDI NY.GDP.MKTP.CD over SP.POP.TOTL, ADB
KIDB where WDI has none) times 1.4847 (US CPI-U, 2019 over 2000) times the country's real wage
index over its tick-0 value; the index is the person-weighted province wage over the country
price level, and its tick-0 value is held in the snapshot. A country with no persons at tick 0
has no index: it reads 1 until its first finite value, which becomes its baseline. The wage
floor of 1e-12 applies to the province wage, before `r_c`. `A_c` is P214, the class size
elasticity from the literature: 0 for town and city, band -0.05 to 0.15 for sensitivity (ADR
0702). `B_pc` is P215, the class amenity per province (rural 0), inverted so the expected first-year
class change in each province (logit shares before Hamilton rounding) matches the annualized
GHS-SMOD change from 1995 to 2000, not 2000 stocks as a steady state (ADR 0703): a class that lost
share goes on losing it at the same monthly rate, and those that gained take it in proportion to
their gains (ADR 0996). The switch does this in closed steps (`settlement_start.rs`): each country
has one moving cost, the same for every move and both ways, at which the share of its people of
towns and cities who move to the country in a year is its region's, with `B_pc` inverted again at
each trial (ADRs 0704, 0997). The shares are gross flows over urban persons: 0.59% in North America
and Europe (US Census 2000), 0.64% in Latin America (Rodriguez 2008, censuses of 2000 to 2005), 1.4%
in Asia, the Middle East and North Africa and 3.4% in Africa south of the Sahara (Bocquier,
Menashe-Oren and Nie 2023). The choice reads the month's wage, `nu = 1 / 0.76` (ADR 0997), everyone
reconsiders each month, P167 is 0.03 with `H_pc` the persons at the start, and slums are off (ADR
0998). Shortcuts (RFCs 0478, 0479): one premium curve for every country, no class
price level until a system reads class incomes. Each person moves once per tick (no chain moves).

Integer moves (ADRs 0929 to 0933, RFC 0562; ADR 0937, RFC 0563). Each origin province's
departures are a carried total over its cells (Equations, carried totals), each cell expecting
`mu_move N_c (1 - mu_oo)` on the pre-tick counts and capped at `N_c`; cell c's share is its
departures `R_c`, its stayers the rest (ADR 0937). An origin whose stay share is one departs
nobody and keeps its carries: its exact flow is zero and no destination has a weight, so its
carries' sum, up to one half, does not round to a departure (#1725); a settlement class does the
same with its carry of ADR 0932.

The carried split (ADR 0929) of an integer total `U` with exact total `e`, weights `w_d` summing
to one and carries `r_d` summing to `R`: the integers `C_d` are a largest remainder to exactly `U`
of the targets `U w_d + r_d - R w_d`, floors (none below zero, none above a cap), the rest one at a
time to the largest residual among entries below their cap, any surplus back from the smallest
residual among entries with a positive allocation, ties to the lowest index; each carry becomes
`r_d + e w_d - C_d`, the exact cumulative flow less the integer one. The origin's departures
`U = sum_c R_c`, with `e = sum_c mu_move N_c (1 - mu_oo)`, are split so over its destinations
`d != o`, weights `w_d = mu_od / (1 - mu_oo)`, into the destination totals `C_d`.

Which cells go where is drawn (ADR 0930): the table `x_cd = R_c C_d / U` is rounded by unbiased
controlled rounding. Each entry is its floor plus `f / U`, `f` an integer in [0, U); while an
entry is fractional, a cycle of fractional entries is walked from the lowest-index row with one,
each step to the lowest-index fractional entry other than the one just used, and around it
`alpha` is added and subtracted in turn with probability `beta / (alpha + beta)`, else `beta` the
other way, `alpha` and `beta` the largest moves keeping every entry within its floor and ceiling.
Each entry ends at its floor or ceiling, both margins are exact and each entry's expectation is
`R_c C_d / U`.

Where a destination country's room binds (ADR 0931), the room is the carried split over the
entries applying to it that month (those with applications) on their exact rationed admissions, capped at their applications; its
irregular total is `min(R, max(0, round(z R + k)))` of its rejected `R` with a carry per
destination country, the carried split over the entries on their rejected, each capped at its
rejected count; within an entry, the table of its cells' applications by the admitted, irregular
and staying totals is rounded as ADR 0930.

Settlement (ADR 0932): each (province, class) departs as a cell does, its monthly share `mu_move`
in [0, 1] reconsidering, with the class's stay share `s_cc`, its departures the carried split over
the other two classes; the monthly rescale of a province's classes to its cohort total is the
carried split of the total over the classes in proportion to their counts, with equal weights
when all three are zero (as
`Settlement::sync_totals`); settlement draws nothing. Every carry is `f64`, zero at the start of
a run, in its system's snapshot section (ADR 0933).

Shares (#1747): `mu_move`, `z` and settlement's `mu_move` each set a carried flow's expectation,
and the cap holds the integer flow to the persons, so a share above one would grow the flow's
carries by about the excess times the persons each month, unbounded, and one below zero or not
finite is no expectation. A share outside [0, 1] or not finite is refused: `Migration::new` and
the steps of systems 227 and 229 halt naming it, and a decode of either section refuses it.

## System order

System IDs 220 to 229 are reserved for population (econ holds 201 to 210). Five are built (ADRs
0666, 0791); 221, 222, 224, 226 and 228 stay reserved. They run after E4 (income is known) and
before monetary policy, FX, fiscal and investment (230 to 234), so the next tick's E1 sees the
population they leave (ADR 0665; Labour force and heads, above). System 223 is annual in month 0 (`Cadence::Annual { month: 0 }`, the education tick
`tick % 12 == 0`) and runs first; the others are monthly. Schedule order is the order of the
table, not ID order.

| System ID | Name | Reads | Writes | Steps, in order |
|---|---|---|---|---|
| 223 | education (annual, month 0) | N, the progression rates and entry split per country (ADRs 0730, 0731), the year's sums of real household income and person-months (220) and of real education spending and student-months (232, fiscal on), the references | N, the response f's income and spending ratios per country, the references (first year), sums cleared | measure the year (A3): income per person and education spending per student against their first-year references, per country; education progression in bands 15-19 to 30-34 at each province's country's f, from the top level down; persons only change cells within their province (ageing moved to 220 every month, ADR 0918) |
| 226 | epidemics | running epidemics, persons by province and age group, real output | running epidemics, the month's chance of dying of one per (province, age group), hours of work lost per country, the event log | step every running epidemic by 30 days; one uniform per province decides whether a new one breaks out, two more its toll and which past pandemic it takes after (RFC 0669; `epidemic.rs`) |
| 220 | demography | N, death, age, birth and entry carries, alpha, beta, e100, the rate factors and exit rates per country, TFR, tempo, disease prevalence, pops' income of the tick (E4), price levels | N, carries, prevalence, births and deaths per province, the year's income and person-month sums (education on) | add the tick's real household income and persons per country (A3); on the month-start stock, each country's carried deaths shared over its (age group, sex) groups, then each group's over its cells (Brass table times the rate factor, with disease's excess hazard; ADRs 0917, 0934, 0955), then each (country, group, sex)'s carried exits to the next age group shared over its cells, each capped at its count less its deaths (ADRs 0918, 0936), band 10-14's exits split across levels on entry to 15-19 (ADRs 0730, 0731), then each (country, sex)'s carried births shared over its provinces into age 0 (ADR 0935), then the disease step; a country's provinces are rounded together, countries apart; checks each province's change against its births less deaths |
| 225 | sectors | segment wages of the tick (E1), shares, pulls | expected segment wages, shares | the expected wage of each segment, then a month of moves between the sectors of each province and skill |
| 227 | migration | V, costs, wages, N, A_od, Q_d, diaspora, departure, destination and admission carries | N, diaspora stock, carries, net arrivals per province | from the pre-tick counts, each origin's carried departures shared over its cells (ADR 0937), its carried destination totals and the drawn allocation of cells to destinations (ADRs 0929, 0930), each origin from its own state alone; domestic moves made, foreign applications rationed by each destination's cap with carried totals (ADR 0931), admitted and irregular moved; checks each province's change against its arrivals less departures |
| 229 | settlement | cohort totals per province, wages, settlement carries | settlement-class counts, carries | class counts follow the province totals by the carried rescale, then classes trade persons by carried departures and splits (ADR 0932) |

Households are a function of the cohorts (`Headship::households`), with no system of their own.
A conservation breach found at 220 or 227 fails the tick at `end_tick` (econ system 210 runs last).

RNG: system 227 draws, nothing else does. Its stream is per (tick, origin province) under a kind
of its own (`migration::KIND`, `0x2271`, entity the origin's index): one integer, uniform on
[0, alpha + beta) by rejection, per step of the controlled rounding of each origin's table and
of each binding entry's admission table, in walk order: the origin's table, then the admission
tables of its entries in choice-set order, after every destination country has rationed
(ADRs 0930, 0931). Monthly deaths, exits, births and departures
round as carried totals per country, (country, group, sex), (country, sex) and origin province
(ADRs 0934 to 0937), the moves' other margins with the carries of ADRs 0929, 0931 and 0932, every other rounding by deterministic Hamilton
apportionment, tie by cell index, so results are bit-identical at any thread count. A system that later needs randomness takes its
stream by system ID (ADR 0241 forbids reading the date, not drawing).

## Invariants

| Invariant | Statement | Tolerance | Checked where |
|---|---|---|---|
| Conservation by cohort cell | `N_{t+1} = N_t + births - deaths + inflow - outflow` per cell and in aggregate, in integers | exact | per province at 220 and 227 each tick, inflow and outflow counted from the moves (#1244), test `a_breach_that_nets_to_zero_across_provinces_is_caught`; per cell for every flow (births, deaths, ageing, education, migration) by test `every_flow_is_conserved_by_cohort_cell`; `admissions_never_exceed_the_cap_and_shares_sum_to_one` |
| No negative cell | all `N_c >= 0` | exact | by construction: every outflow is at most its cell's count; `u64` arithmetic panics on underflow in debug builds and tests; test `every_flow_is_conserved_by_cohort_cell` checks each flow takes at most what its cell held |
| Carried rounding | each country's cumulative deaths, each (country, sex)'s births, each origin province's departures, and each (country, age group, sex)'s exits while its expected exits have never exceeded its persons less its deaths since the start, within one half of their cumulative expectation from the start of a run (carries that sum to zero, ADR 0956), whatever the number and size of their cells; an interval starting mid-run within one person; each such group's carry sum in [-0.5, 0.5] and each member's carry within one person of `R w_i` while the targets below zero sum to more than -1 and no member's cap binds, the largest carry and deviation reported otherwise (ADRs 0934 to 0938); the same for each (province, class)'s departures (ADR 0932); each choice-set entry's and class pair's carry `r_d` (exact cumulative flow less integer) within one person of its weight's share of its origin's summed carry, `|r_d - R w_d| < 1`, while the targets below zero sum to more than -1, so each entry's cumulative flow is within `1 + |R| w_d` of its exact flow, `R` the origin's departure gap (ADRs 0929, 0932); the drawn allocation at its floor or ceiling with both margins exact (ADR 0930) | 0.5 persons; 1 person for the splits; exact for the allocation | for the departures (ADR 0937, #1742): `a_carried_total_of_small_members_stays_within_one_half` (1,000 members each expecting 0.001 a month, and members of 0 to 4 persons whose caps bind, the largest member deviation reported), `a_binding_member_cap_leaves_the_total_bounded` (RFC 0563 D5's case), `a_province_of_small_cells_records_its_expected_departures` (six origins of 176 cells each expecting 0.001 a month), `four_provinces_at_a_leave_share_of_0_002_record_their_expected_departures` (RFC 0563 D6 criterion 5), `departures_never_exceed_the_cell` (each origin's carry within one half); for the deaths, births and exits (#1743): `a_country_of_small_cells_records_its_expected_deaths` (two countries of 1,056 cells of one person, expecting 0.001 and 0.002 a month a cell), `a_country_of_small_provinces_has_its_expected_births_of_each_sex` (1,000 provinces, the largest member deviation reported), `each_age_group_exits_at_its_expectation` (every group and sex of 1,000 cells expecting 0.001 a month), `deaths_that_empty_a_group_leave_its_exits_in_the_carry` (RFC 0563 D3's and D5's cases), `a_refilled_cell_keeps_the_half_person_bound`, `the_carries_survive_a_snapshot` (a decode refuses a carry that is not finite, a column beyond the split's arithmetic and birth carries beyond `2^53`), `a_rate_outside_its_domain_is_refused`, `cdr_integer_against_float` (ignored, release, CI pack: each country's 2000 CDR within 0.05 per 1000 of `f64`, the copies of five countries by 36 and 100 within 0.5, ADR 0939); for the moves (RFC 0562, #1725): `each_destination_total_follows_its_expectation` (weights alternating 0.1 and 0.9 against departures alternating 1 and 0, and constant), `the_surplus_never_takes_from_an_entry_at_zero`, `the_drawn_split_keeps_both_margins`, `controlled_rounding_is_exactly_unbiased_on_small_tables` (exact enumeration, margins (1, 2) and (1, 2) among them), `a_binding_cap_records_its_irregular_migration` (no entry above its rejected count), `settlement_classes_follow_their_expectation`, `an_empty_province_takes_equal_class_shares`, `the_migration_carries_survive_a_snapshot` (a decode refuses an irregular-total carry beyond one half and any carry that is not finite; a departure carry beyond one half decodes, ADR 0938) and `the_settlement_carries_survive_a_snapshot` (a decode refuses a carry out of range or not finite), `a_carry_column_beyond_the_split_arithmetic_is_refused` and `a_huge_carry_in_an_empty_cell_steps_without_halting` (#1745: a column summing beyond `f64::MAX / 4` refused, a carry of 1e300 decoded and stepped), `a_target_beyond_u64_takes_the_total` and `the_kept_scratch_and_the_held_floor_change_no_split` (the split before #1745 as oracle, bit for bit), `migration_hashes_agree_at_one_three_and_all_threads`; for the shares (#1747): `a_reconsidering_share_outside_zero_to_one_is_refused`, `a_snapshot_share_outside_zero_to_one_is_refused`, `a_step_halts_on_a_share_outside_zero_to_one`, `a_snapshot_class_share_outside_zero_to_one_is_refused` and `a_class_step_halts_on_a_share_outside_zero_to_one` (below zero, above one, 1e307, NaN and both infinities); `the_split_stays_bounded_when_negative_targets_sum_below_minus_one` holds ADR 0964's bound on `r_d - R w_d`, reached for 2 to 200 entries, and on random weights; `migration_rounding_meets_its_limits_on_the_ci_pack` (ignored, release) holds RFC 0562's CI-pack limits |
| Deaths by age | from the start of a run, each (country, age group, sex)'s cumulative deaths follow their cumulative expectation on the month-start stocks (ADRs 0955 to 0957) | 1.5 persons on synthetic cells; 5 persons on each of the ranges 0-14, 15-49, 50-69, 70-89 and 90+ over five years in six CI-pack countries and the copies of five by 36 and 100 | `each_age_group_dies_at_its_expectation` (two countries of 1,056 cells of one person at 0.001 and 0.002 a month), `a_run_starts_its_death_carries_spread_with_a_zero_sum`, `a_province_without_mothers_bears_nobody`; ignored, release, CI pack: `deaths_fall_on_the_right_ages_and_provinces` (also the smaller half of the provinces within the square root of their expected deaths and each year's CDR within 0.02 per 1000 or two deaths of `f64`), `departures_leave_from_the_right_ages` |
| Entrants by education | from the start of a run, each country's cumulative entrants to 15-19 at each level follow their cumulative expectation on the month's exits (ADRs 0961 to 0963) | (country, sex, level or above) within one half person, a province's level within two on synthetic cells; the larger of the square root of the expected number and one person per country and level over ten years on the CI pack, and for every country's smaller half of the provinces pooled, three times it for one country's | `entrants_reach_their_levels_in_small_provinces`, `a_run_starts_its_entry_carries_spread_with_a_zero_sum`; ignored, release, CI pack: `migration_rounding_meets_its_limits_on_the_ci_pack` |
| Ageing monthly | each month a cell's exits are at most its count less its deaths, every person moves at most one age group a month, and nobody ages on any other path (ADR 0918) | exact | `ageing_moves_at_most_one_group_a_month`; a newborn's first year `a_newborn_reaches_ages_1_to_4_within_its_first_year`; a stationary life table's CDR within 1e-6 `the_kernel_keeps_a_stationary_life_table`; the start split `the_start_split_gives_age_0_births_times_l0_capped`; zero mortality `a_group_without_deaths_dies_at_nothing`, builder `a_group_without_deaths_has_factor_one_and_leaves_at_one_over_its_years` |
| Progression reproduces the reconstruction | the kernel step run five years without deaths on each 1995 band stock gives the 2000 attainment the ratios imply; the stationary 15-19 stock under the entry split has the 2000 15-19 attainment (ADRs 0730, 0731), except targets out of reach, which are counted | 1e-9 | builder tests `fitted_rates_reproduce_the_five_year_change`, `the_entry_split_reproduces_15_19`; the kernel's integer step is within 3 persons a cell of the builder's real-valued step on cells of a million, `the_integer_step_follows_the_real_valued_step` |
| Mortality reproduces WPP 2000 | on the 2000 cohorts, each band's monthly risk by sex, education mix, equals the national table's, and the e15 gaps are 1, 3, 5 years (ADR 0898); against WPP: CDR within 0.5 per 1000, or, where the band `(W -/+ 0.5) P / 1000` deaths (P the year's mean persons) holds no integer, at the integer nearest the band, both on an exact tie (ADR 0940), e0 by sex within 0.5 years, bands 45-49 and 85-89 by sex within 15 percent of mx, every country with its own rows; the CDR is the kernel's 2000 year as a run steps it (ageing, births, deaths over the year's mean persons) and a country WPP splits is held to its parts combined as the builder combines them, the life table of their pooled rates, whose e0 is the e0 its own l and m imply within 1e-9 years, the build stopping otherwise (ADRs 0912, 0913, 0941 to 0944); e0 by sex is that of the stationary population of the kernel's own flows, each age group dying at its annual rate (rate factor times Brass hazard, education mixed by the cohorts, the builder's shares for an empty band) and leaving at its exit rate, `L_a = l_a / (m_a + x_a)`, `l_{a+1} = l_a x_a / (m_a + x_a)`, the open group `l / m`, from `l_0 = 1`, a group whose rates sum to zero an error, and the band rate held to mx is the annual death rate of the groups making up the band (ADR 0923) | 1e-9 relative, 1e-9 years; the WPP tolerances as stated | builder check `mortality::check` (the build stops naming the country); `a_country_on_its_own_table_reproduces_its_band_risks_and_gaps`, `the_kernel_reproduces_the_built_national_risks`, `rest_of_world_mortality_keeps_its_members_deaths`; `the_kernel_year_counts_the_newborns_deaths`, `a_split_country_is_held_to_its_parts_combined`, `a_band_without_a_whole_count_takes_the_nearest`, `a_split_country_table_is_the_life_table_of_its_pooled_rates`, `a_split_country_combines_its_parts_infant_rows`, `an_unsplit_country_keeps_its_table_bit_for_bit`, `a_stationary_population_of_a_known_table_gives_its_e0`, `a_group_with_neither_deaths_nor_exits_is_an_error`; against WPP `every_country_with_its_own_wpp_rows_meets_the_criterion` on each pack built with the builder (owner-side until the CI pack is cut again, #1673) |
| Disease does not double count | deaths from disease plus cause-group deaths equal Brass deaths | exact | `zero_prevalence_equals_the_cause_group_path` |
| Switch-off equals status quo | each mechanism's switch off reproduces the golden hash | bit | `<mechanism>_off_equals_status_quo`, one per mechanism |
| Thread-count independence | state and journal hashes equal at 1, 3 and all threads with `fixed_sum` | bit | `tests/golden.rs` |
| Class premium schedule | P213 equals its anchors at the anchor incomes, falls strictly between them, is flat outside and continuous at the midpoint (ADR 0700) | 1e-12 at the midpoint anchor, 1e-9 across it; exact elsewhere | `premium_meets_its_anchors_and_falls_with_income` |
| Common raise moves no class | at fixed `y`, scaling every class wage of a province leaves class counts unchanged (ADR 0698) | exact | `a_raise_common_to_every_class_moves_nobody` |
| Population 2000-2010 | fertility, mortality, urbanization within the gate tolerances of Branch 0 RFC | per RFC D2 | Branch H |
| WCDE SSP2 nesting | with WCDE scenario inputs fixed, population by age, sex and education to 2100 within tolerance | per RFC D2 | `wcde_ssp2_nesting` |

## Parameters

| ID | Name | Prior / value | Class |
|---|---|---|---|
| P164 | Education progression response to spending over income and to income: 1.0 and 0.2 (ADR 1338) | studies of pupils before 2000 | literature |
| P303, P304 | Yearly fall of the TFR at the same schooling; where it ends | 0.049; 1.77 (ADR 1190) | literature |
| P318 | Part of the distance below P304 left after five years | 0.89 (ADR 1212) | literature |
| P365 | Part of a country's own pace of births left after a year | 0.82 (ADR 1317) | fitted to WPP, 1950 to 2000 |
| P368 | The same for a country below P304 | 0.59 (ADR 1333) | fitted to WPP, 1960 to 2000 |
| P165 | Fertility tempo response to female education and housing cost | Bongaarts-Feeney range | free |
| P166 | Deaths-of-despair scenario hazard | 0 | scenario |
| P167, P168 | Congestion cost; slum share rise | 0.03; 0 (ADR 0998) | literature (Combes et al. 2019); free |
| m, nu, mu_move of the classes | Moving cost per country; dispersion; share reconsidering | inverted on return shares by region; 1 / 0.76; 1 (ADR 0997) | data; literature (Ortega and Peri 2013) |
| P213 | Class real wage premium r_c(y) over rural | city 0.405, town 0.068 at low income (ADRs 0699, 0700) | literature (Nakamura et al. 2023; ILO WP 107) |
| P214 | Class size elasticity A_c, town and city | 0; band -0.05 to 0.15 (ADR 0702) | literature (Albouy 2008; Bryan and Morten 2019; Ahlfeldt et al. 2015) |
| P215 | Class amenity B_pc per province, rural 0 | inverted at the switch (ADRs 0703, 0996) | data (GHS-SMOD 1995 to 2000) |
| P186 | Skill CES elasticity s | 1.6 | literature (Katz and Murphy 1992; Ciccone and Peri 2005) |
| P187 | Sector-switch share m, leaving cost, dispersion omega_s | 1, 3.48, 0.574 at 10 sectors (ADR 0523) | literature |
| P188 | Expected segment wage weight | 1/12 a month (ADR 0524) | free |
| P339 | Part of a sector's own shortage in what moves its wage | 0.05 (ADR 1268) | data |
| P340 | Part of a sector's jobless who find work in another each month | 0.072 (ADR 1270) | literature |
| Q_d | Admission cap per country, persons a year | none at the start; set by a scenario (ADR 0993) | scenario |
| z | Irregular share of rejected applicants | 0 at the start, 0.1 from the first cap on; 0 to 0.2 (P170, ADR 1323) | free |
| chi | Elasticity of the chance to be let in to the diaspora | 0 at the start, 0.25 from the first cap on (P17, ADR 1323) | literature (Beine et al. 2015) |
| beta, mu_move | Discount factor a month; share reconsidering a month | 0.99^(1/3); 1 (ADR 0990) | literature (Caliendo et al. 2019) |
| nu (P16) | Migration dispersion a month | 102.0: yearly flows answer income as in Ortega and Peri 2013, 0.76 (ADR 0990) | literature |
| m_od | Moving costs | inverted on `econ_migrants` (ADR 0989) | data |


## Equilibrium nesting

With mortality, fertility, migration, skills, switching and settlement switches off, counts are
static and the economy equals the P2 steady state (every golden holds). With WCDE scenario
inputs fixed, the module reproduces WCDE SSP2 population by age, sex and education to 2100.
With infinite admission caps, international flows equal the pure logit. With zero endemic
prevalence, mortality equals the cause-group path; with added hazards at zero, the Brass level.

## Test plan

- Unit: apportionment (Hamilton) preserves totals and is order-independent; one test per equation
  above, named as in `specs/p4/PLAN.md`.
- Property: conservation and non-negativity over 100 simulated years at 1, 3, all threads.
- Golden: pop-on 120-tick scenario with its hash file under `tests/golden/`; one golden move per
  branch, each a reviewed commit that says re-bless and why.
- Benchmark: tick cost of each system against 19.2, reported before each branch merges; no
  `HashMap` reaching state; flows computed per origin row, not stored (Bounds).
- Data: WIC, WPP, WCDE, DESA are open or CC BY; WHO GHE and IHME stay in the research pack
  (ADR 0050, issue #231).

## Open questions

1. Integer rounding: closed by ADRs 0914 to 0916 (RFC 0555) for deaths and births, and by ADRs
   0928 to 0933 (RFC 0562) for the moves. On the CI pack over 10 years at stand-in parameters
   (#1698, PR #1724), the moves as built left migration departures 0.31% short in the world,
   Malta 42.9% and Slovenia 20.7%. The RFC 0562 spike leaves the world +0.0002%, Malta +0.022%
   and Slovenia +0.015% (each cell within one half person); with the destination split against
   the exact flow and the controlled rounding adopted on review, Malta is +0.029%, Slovenia
   +0.018%, every country pair within 0.074% and cross-border flows by sex and education within
   0.007%. As built (#1725, on b2bcafd4, 2026-12-23), through the kernels: world +0.0002%,
   Malta +0.028%, every pair of at least 1,000 exact persons within 0.074%, cross-border flows by
   sex and education within 0.012%, at 619 ms a tick for the migration step (release, one
   thread). #1728 keeps every draw and result and runs the origins in parallel (each on its own
   stream and carries, gathered in origin order) with the walk on per-row and per-column lists
   of fractional entries: 408 ms a tick at one thread and 129 ms at four against 631 ms on main
   (10 years, CI pack, release, a shared 4-core host, on 4b33d6a2, 2026-12-23). With each
   origin's departures one carried total over its cells (ADR 0937, #1742, on 97da4f2d,
   2026-12-23, same run and host): world departures +0.00000% (+0.00020% before), Malta
   +0.0006% (+0.0282%), the worst pair LTU to POL -0.0730% (-0.0738%), cross-border flows by sex
   and education within 0.0123% (0.0116%), every origin's carry within one half and a cell's up
   to 0.9733; 389 ms a tick at one thread and 122 ms at four against 351 ms and 115 ms on
   97da4f2d, back to back, the results identical at 1, 3 and 4 threads. The yearly
   progression still rounds
   by Hamilton apportionment, its bias measured as negligible (PR #1724). Every per-cell carry
   starting at zero still delayed each small cell's first event, so totals over small cells
   erred down: on the CI pack Malta's 2000 CDR was 6.801 per 1000 against 8.002 in `f64`, and a
   copy of Malta with 10,780 persons recorded no deaths in year 1 (#1734). Closed by ADRs 0934 to
   0938 (RFC 0563): deaths, exits, births and departures are carried totals one level up; in
   emulation Malta is 7.977 and every unscaled CI country within 0.025 per 1000 of `f64`. As built
   (#1743, 2026-12-24): Malta 7.977 against 8.002, every CI country within 0.026 in 2000, the
   copies of five countries by 36 and 100 within 0.141. In years 2 and 3 the small copies are
   below `f64`, more so each year (Malta/36 -0.540 and -0.611 per 1000).
2. Whether `ceteris-pop` becomes its own crate or a module of `ceteris-econ`. Default: module until
   Branch A, then split if the econ compile graph or the cell-count boundary justifies it.
3. Cells for provinces of under 1,000 inhabitants: pool with the parent country's smallest
   province or keep a floor of one person per band. Default: keep, no pooling; the D1 spike
   reports the cost.
4. The 22-group, 4-level cell count (808,544) rests on 4,594 provinces; a 50-goods pack
   (#206) does not change it.
