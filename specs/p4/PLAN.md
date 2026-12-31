# P4 Implementation Plan: population

**Goal:** Give the economy people that age, die, are born, learn, switch sectors and move, and replace the zero-growth steady state with a calibration to a moving equilibrium (spec/21 section 21.1 item 5, ADR 0207 as re-rated by ADR 0324). Culture and religion stay at their 2000 shares until P6.

**Gate (spec/21 section 21.1 item 5):**

1. Fertility, mortality and urbanization for 2000-2010 within tolerance of UN data (WPP for fertility and mortality, UN DESA for urbanization and migrant stocks); the tolerances are set in Branch 0.
2. Population conservation holds every year, by cohort cell, in exact integers.
3. Each 1.0-path ADR below meets its own switch-off test: with its switches off, golden hashes equal the status quo.
4. spec/21 section 21.2 done: invariants over 100 years, budgets (19.2), the 20% regression gate.

**Starts from:** main after the P3 gate (#171). Branch F depends on nothing in P4 and can start with P3's last branches; everything else needs the age-band state of Branch A. Kernel signatures are those P3 leaves, so each branch re-reads them when it starts.

**Spec:** new `specs/pop/SPEC.md` (state, cohort cells, demography equations, migration, bounds, test plan); `specs/econ/SPEC.md` (Labour: skill groups, sector switching; Calibration: moving reference), `specs/trade/SPEC.md` (crossing friction). spec/06, 07, 08, 15, 17, 19, 21; ADRs 0031, 0032, 0033, 0074, 0105, 0109, 0167, 0243, 0272, plus 0095, 0098, 0106, 0207, 0241.

**Out of P4:** ADR 0207's 1.x and 2.0 items; hazards that belong to P8 (pollution and heat in 0033, malaria's link to the climate emulator in 0167); endogenous immigration policy (0109 option 3, P6); culture and religion (P6); the 50-goods pack build is #206 and lands before Branch G's recalibration.

## Open points for the owner

| # | Question | Default if not answered |
|---|---|---|
| O1 (closed, RFC 0335 D1: accepted) | ADRs 0031, 0032, 0033, 0074, 0105, 0109, 0167 are still `proposed`. Accept them as written for the 1.0 path in one status RFC (as RFC 0312 did for the built ones)? | Branch 0 writes that RFC with one decision per ADR; nothing is built before it is accepted |
| O2 | Order: Branch F (moving reference) first, or after demography? | F first: population growth breaks the steady state, and demography without it cannot be tested against the reference |
| O3 (closed, RFC 0335 D3: World Bank CC BY cause groups ship in the paid build, else all-cause) | WHO GHE and IHME are non-commercial (ADR 0050, 0033): the release pack takes World Bank re-publications or published cause-group parameters. Which cause shares ship in the paid build? | Research pack only until #231 (NC audit) says otherwise |

## Global constraints

P3's constraints carry over (determinism at 1, 3 and all threads with `fixed_sum`; no `HashMap` reaching state; exact money; goldens change only in a commit whose subject says re-bless and why; register codes and decision ids from `cargo run -p ceteris-rows -- next-code P` and `-- next N`, only in the PR that writes them). Also:

- **Calendar-blind** (ADR 0241): ages and durations are state; no system reads a date.
- **Switches.** Every mechanism has a switch whose off position reproduces the status quo bit for bit; the test is named `<mechanism>_off_equals_status_quo`.
- **Bounds.** Every new table states its bound and size at 2150 in its SPEC (ADR 0236).
- **Tick budget.** Pop state widens by age band, sex and education; each branch reports its tick cost against 19.2 before merging.

---

## Branch 0: `p4/records` (before code)

- [x] Write `specs/pop/SPEC.md` from `specs/TEMPLATE.md`: cohort cells (province, age band, sex, education), equations of ADRs 0032 and 0033, migration of 0109 and 0074, bounds, test plan from this plan.
- [x] (RFC 0335) RFC for O1 with the tolerances of gate item 1, UN WPP and DESA series named, and the register entries (P62, P63 and those of 0105, 0109, 0031, 0074, 0167 as they are today in the register) checked against `spec/rows.toml`.
- [x] Commit `docs(pop): p4 spec and accepted p4 adrs`.

## Branch F: `p4/moving-reference` (ADR 0243, #211)

- [x] **F1, F2** (RFC 0585; `ceteris-cli/tests/moving_reference.rs`) The reference takes the run's own labour force and heads of each month, and each country's money grows with the output its workforce adds. No trend columns and no change to the calibration. Tests: `growing_countries_stay_within_one_percent_of_the_moving_reference`; `no_burn_in_against_the_moving_reference`.
- [x] The wage step's trend productivity `g_i` (ADR 0421) is `section.pay_growth` (RFC 0703, ADR 1275), off by default (#2062).
- [ ] **F3** (ADR 0106, #1787) Full-width accounts for pops and enterprises; it moves every golden once.

## Branch A: `p4/demography` (ADR 0032, #209)

### Task A1: Cohort cells and ageing

**Interfaces:** pop state by (province, age band, sex, education), integers; ageing shifts bands each year; the 2000 initial state from the Wittgenstein reconstruction (`wic-reconstruction`) and UN WPP.

- [x] Tests: `population_is_conserved_by_cohort_cell` (births, deaths and moves net to zero); `ageing_moves_at_most_one_group_a_month`, since ageing is monthly (ADR 0918).

### Task A2: Brass mortality and fertility with tempo

- [~] (built on each country's WPP table, ADR 0895, with yearly moves, RFCs 0657 and 0662; the tempo rule P165 and the income and city effects P14 wait, #2045; old-age rates #2056) Mortality: Brass level and slope by education from WCDE life tables. Fertility: quantum and tempo separate; age-specific schedule shifted by tempo (P63).
- [x] Tests: `postponement_lowers_period_tfr_and_not_cohort_fertility` (Bongaarts and Feeney); `mortality_off_equals_status_quo`.

### Task A3: Education transitions and households

- [~] (progression and headship are built, ADRs 0721, 0730 and 0731; the response is zero, #2044, and nothing reads the households, #2075) Progression ratios for cohorts 15 to 34 respond to education spending and household income (P62); headship rates by age, sex and education.
- [ ] (#2046) Failing test: `wcde_ssp2_nesting` (population by age, sex and education to 2100 within tolerance with WCDE inputs held fixed). Commit.

## Branch B: `p4/mortality-causes` (ADRs 0033, 0167)

- Moved after 1.0 (RFC 0425 D1; #2153): **B1** Cause-group Brass components (communicable, non-communicable, injuries) initialised from the cause shares of the research pack. Tests: `added_hazards_at_zero_equal_the_brass_level`; `cause_shares_by_age_2000_2019_within_tolerance`.
- [~] **B2** (kernel in `disease.rs`; prevalence step and excess deaths are in the demography system behind `EconWorld::with_disease`, off by default, snapshot section after demography; `disease_off_equals_status_quo_and_on_adds_deaths` passes in `world.rs`; the labour-factor feed, the fitted rates and the WPP-band test are #2043; the initial prevalence and the coverage wait on the pack, #949) Endemic disease state (HIV, malaria, TB prevalence by province and age band) with ART, bednet and TB coverage levers funded from the health budget. Tests: `zero_prevalence_equals_the_cause_group_path`; `hiv_life_expectancy_falls_and_recovers_in_the_wpp_band` (Botswana, South Africa, Zimbabwe, Malawi, historical coverage fed); `art_scale_up_raises_labour_supply_in_a_toy_province`.

## Branch C: `p4/skills` (ADR 0105)

- [~] **C1** (`segments.rs`, `section.skills`, RFC 0584; the pack's two skill tables wait, #1785) Two skill groups with a CES (s = 1.6, each country at its 2000 premium); wage state widens to (province, sector, skill). Tests: `the_segments_start_at_the_province_market`; `graduates_start_at_their_premium_and_more_of_them_lower_it`.
- [x] **C2** (`segments.rs`, `section.sector_switching`, RFCs 0412 and 0584) Sector switching by logit with the leaving cost and dispersion of Artuc, Chaudhuri and McLaren (2010). Tests: `workers_move_as_often_and_as_far_as_the_estimates_say`; `a_sector_that_loses_demand_loses_wages_then_workers` (China-shock sign).

## Shortages (8.2, #2053)

- [x] Basic food and energy reach people before enterprises get any (`section.essentials`, RFC 0720, ADRs 1310 and 1311). Tests: `essential_orders_come_first`, `people_get_what_they_need_first`, `power_for_homes_is_kept`, `a_calm_year_keeps_its_bits`, `people_eat_first_when_harvests_fail`

## Branch D: `p4/migration` (ADRs 0109, 0074)

- [~] (in the tick behind `section.migration`, RFC 0580, #730; the comparison with 2000-2010 is #210; pay net of prices is #2049) **D1** Internal migration: dynamic discrete choice over provinces on real wages net of bilateral costs. Acceptance (#210): 2000-2010 bilateral stocks within tolerance.
- [~] (caps are built and none is set at the start, ADR 0993; an edit for them is #2048) **D2** International admission caps Q_d, proportional rationing with diaspora weights, irregular share z. Tests: `infinite_caps_equal_the_pure_logit`; `admissions_never_exceed_the_cap_and_shares_sum_to_one`; PPML pseudo-R2 against the flows worked out from the UN's migrant stocks reported (RFC 0689, ADR 1240: the estimates of Abel and Cohen state no licence).
- [~] **D3** (kernel in `settlement.rs`, in the tick as system 229 behind `EconWorld::with_settlement`, off by default, snapshot section after migration; `settlement_off_equals_status_quo` passes in `world.rs`; the class table is built from WorldPop, RFC 0581, and waits for a pack with it, #949; the urban-share test is #2040; Zipf's law gave way to V9, spec 15.3, #2107; no system reads the classes yet, #2047) Settlement classes per province (rural, town, city), urban growth with agglomeration and congestion, slum share. Tests: `settlements_off_equals_status_quo`; `urban_shares_2000_2020_out_of_sample_after_2010`; `city_sizes_stay_close_to_zipf_in_ensembles`.

## Branch E: `p4/structural-change` (ADR 0031)

- [x] Closed without a kernel (RFC 0692): every sector catches up at the country's rate (`section.catch_up`), and the formalization kernel, which had no data and no reader, is deleted. The test of sector shares against the Economic Transformation Database (`ggdc-etd`, #1097) goes with P8 Branch E.

## Branch G: `p4/distance-friction` (ADR 0272, #212)

- [ ] Log-distance crossing factor D_AB,c beside nu, distance from the pack at load (population-weighted great circle), the elasticity epsilon (provisional P158 in ADR 0272; the code comes from `next-code P` in the PR that writes it). Needs the 50-goods pack (#206) for the recalibration.
- [ ] Failing tests: `distance_off_equals_status_quo`; `distw_matches_cepii_2000`; `distance_loss_is_tallied_apart_from_border_loss`. Acceptance: distance elasticity and Brexit magnitudes move toward the literature, the tier-2 rows of C7 removed.

## Branch H: gate

- [ ] UN 2000-2010 comparison table (fertility, mortality, urbanization), conservation over 100 years, budgets against 19.2, result recorded in `tests/perf/p4-gate.md` and the spec. Mac and the full pack.
- [ ] (#2042) Literature benchmark rerun (ADR 0257). `scripts/flagship.sh` on the P4 full pack, recalibrated from the gate commit; large steps on a CPU pod through the Mac session. For each case of its `result.md`: the value, the change since the P3 gate's rerun and the tier. A tier 1 miss blocks the gate; a tier 2 miss blocks it unless an ADR traces it to a mechanism not yet built, and for a free moment of RFC 0350 that ADR is accepted and names the mechanism's phase; tier 3 and 4 changes are reported. Recorded in `tests/perf/p4-gate.md` with the run stamp, commit and pack hash.
- [~] (register and rulings at main 43e0f46, #1469: 18 switches, 16 dated, S23 drift on, frictionless an instrument; none becomes the default, none is deleted) Off-by-default switch review (ADR 0354, law 9b). The review is the switch register [`specs/SWITCHES.md`](../SWITCHES.md) (ADRs 0784, 0785): every switch of the code's switch surfaces (the switch fields of `EconParams`, `TradeParams` and `TransportParams`, the section targets of `crates/ceteris-econ/src/sections.rs`, the export's `StorageMode`) with its default, owning ADR and ruling (dated issue, delete, on, instrument), which `ceteris-rows check` keeps complete on every PR. Each switch off by default becomes the default (a named golden move), keeps a dated issue, or is deleted. The sections whose tests in `crates/ceteris-calibrate/tests/section_switches.rs` are ignored (RFC 0373) have no switch and are counted under ADR 0353 with their wiring issues (ADR 0783). `rows check` reads no issue tracker, so at sign-off the reviewer confirms each cited issue is open, in the named milestone with that due date, and each instrument's named run still exercises it. At the gate commit the register's table, with the ADR 0353 unwired count against its cap of three (order: #1094), is copied into `tests/perf/p4-gate.md` with the commit.

## Dependencies

F before A (testing against the reference); A before B, C, D, E; D3 after D1; G after #206; H last. Branches B, C, D, E are independent of each other once A has merged.
