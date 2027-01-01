# P8 Implementation Plan: growth, energy and hazards

**Goal:** Give the economy a long-run engine and an energy system: frontier productivity growth and catch-up, learning curves, structural change, emissions, oil and gas markets, a power sector, technology diffusion under energy policy, and the endogenous pandemic and chokepoint hazards (spec/21 section 21.1 item 9; spec/13; ADRs 0028, 0034, 0035, 0051, 0108, 0242, 0278). The climate emulator, damages and endogenous infrastructure are minors after 1.0 (climate is 1.1, ADR 0207) and are out. This plan is a skeleton at the level of tasks and named tests; each branch's detailed plan is written when it starts, against the kernel signatures P5 leaves.

**Gate (spec/21 item 9):**

1. 2000-2010 growth, sector shares and emissions within tolerance (emissions: the world's CO2 from burnt fuel within 10%, and a smaller miss by country than no change and the trend of the 1990s, ADR 1260; growth: the world's output within 10%, and a smaller miss by country than if all grew as the world did in the 1990s and than the trend of the 1990s, ADR 1261; sectors: a smaller miss of the changes in the parts of farms, industry and services than no change and the trend of the 1990s, ADR 1262). The run knows nothing of the years after 2000 (ADR 1263). `scripts/p8-decade.sh` runs them.
2. Open-ended runs to 2150 stay numerically stable.
3. Pandemic and chokepoint events emerge from hazards (#222), and with every hazard rate at zero the golden hashes equal the hazard-free run.
4. spec/21 section 21.2 done: invariants over 100 years, budgets (19.2), the 20% regression gate, the coupling register of ADR 0080 for the modules implemented.

**Starts from:** main after the P5b gate. The 50-goods pack (#206) and the physical oil and gas split (ADR 0278 item 5, a split ADR 0271 leaves to its own ADR) must be in the pack before Branch B.

**Spec:** growth in `specs/econ/SPEC.md`; new `specs/energy/SPEC.md` (zones, plants, oil and gas, power sector, diffusion, policy, emissions); `specs/core/SPEC.md` (hazard library); spec/07, 13, 15, 17, 19, 21; ADRs 0028, 0031 (the sector-class factor on the catch-up rate), 0034, 0035, 0051, 0103, 0108, 0242, 0278.

**Out of P8:** the climate emulator and damages (1.1); endogenous infrastructure; earthquakes and volcanoes unless the owner names them (O3); monetary union entry and exit; ADR 0207's 1.x and 2.0 items.

## Open points for the owner

| # | Question | Default if not answered |
|---|---|---|
| O1 | ADRs 0028, 0034, 0035, 0051 and 0108 are still `proposed` (0242 and 0278 are accepted). Accept them as written for the 1.0 path in one status RFC? | Branch 0 writes that RFC with one decision per ADR; nothing is built before it is accepted |
| O2 | Issue #254 reads "0028 crude-only scope confirmed", but the accepted ADR 0278 (2026-10-31) brings 0028's gas part into 1.0 (regional gas markets, pipelines and LNG). Which holds? | ADR 0278: crude oil and gas, as accepted; #254's line is stale |
| O3 | ADR 0051 also lists earthquakes and volcanoes; spec/21 names only pandemic and chokepoint hazards for P8. Include the others in 1.0? | Only pandemics and chokepoints; the rest are 1.x minors behind the library |

## Global constraints

P3 to P5's constraints carry over (determinism at 1, 3 and all threads with `fixed_sum`; no `HashMap` reaching state; exact money; goldens change only in a commit whose subject says re-bless and why; register codes and decision ids from `cargo run -p ceteris-rows -- next-code P` and `-- next N`, only in the PR that writes them; calendar-blind). Also:

- **Switches.** Every mechanism has a switch whose off position reproduces the status quo bit for bit; the test is named `<mechanism>_off_equals_status_quo` (S13 competitive, S15 fixed, S16 cost-minimizing for the three ADRs that define them).
- **Offline estimates.** Every estimate fitted outside the simulation reproduces a published benchmark on the same data within its standard error before it enters the pack (ADR 0108).
- **Hazards register once.** Every hazard registers with the 0051 library and draws by thinning on shared uniforms (ADR 0241, 0242).
- **Bounds.** Every new table states its bound and size at 2150 in its SPEC (ADR 0236).

---

## Branch 0: `p8/records` (before code)

- [x] The spec of growth and the tolerances of gate item 1 (#1497). Growth runs inside the economy's systems, so its equations stand in `specs/econ/SPEC.md` and no SPEC of its own repeats them. The tolerances are ADRs 1260 to 1263.
- [x] O1. ADR 0051 is accepted (RFC 0669). ADR 0108 stays proposed (RFC 0332 D1); RFC 0691 built its catch-up term in another form and settled what it left open. ADRs 0028, 0034 and 0035 are decided as Branches B, C and D start. O2 and O3 hold at their defaults.
- [ ] (#2079) `specs/energy/SPEC.md` from `specs/TEMPLATE.md`, as the first task of Branch B, which waits for the 50-goods pack (#206).

## Branch A: `p8/growth` (ADR 0108; #220, #173)

### Task A1: Offline estimates

- [x] Catch-up speed from PWT 1960-2000 depending on the gap and on human capital, chosen by a backtest against nine other rules (`catch_up_backtest.rs`, RFC 0691). Institutions stay out: what democracy adds is small and gone by 2005 to 2015.

### Task A2: Frontier growth, technology jumps and the catch-up term

- [x] The growth that all countries share, P323, in productivity, capital, wages and money (`section.growth`, RFC 0681). Tests: `a_growing_world_keeps_its_prices`, `a_growing_world_builds_its_capital`, `a_growing_world_keeps_its_targets`.
- [x] The catch-up term (`section.catch_up`, RFC 0691), which takes the place of ADR 0103's drift. Tests: `each_country_makes_what_it_caught_up`, `capital_keeps_pace_with_a_country_that_catches_up`, `half_a_century_of_catching_up`.
- Technology jumps (ADR 0242 D6) moved to P9, beside their fit (RFC 0710).
- [ ] `growth_2000_2010_and_sector_shares_within_tolerance` (`decade_report.rs`): written, its limits those of ADRs 1261 and 1262; it needs the full pack and the downloaded files on the Mac.

## Branch B: `p8/oil-and-gas` (ADRs 0028, 0278)

- [ ] **B1** Physical split of B06 into crude oil and natural gas in the pack (the ADR 0271 split), with 2000 gas capacities from the Global Energy Monitor gas trackers.
- [x] A price of oil that moves with the world's market, and fields that answer it slowly (`section.oil_market`, RFC 0712, #2031). It needs no split goods, so it came before #206. Tests: `what_the_world_lacks_moves_the_price`, `fields_answer_slowly`, `oil_moves_its_price_as_in_the_record`.
- [ ] **B2** OPEC reaction rule (membership a state attribute, quarterly production on the price relative to a target band and OECD commercial inventories, capacity-bound), non-OPEC supply with short-run elasticity P54 and a long-run response through investment and depletion. Tests: `competitive_s13_equals_status_quo`; `supply_disruption_price_impact_falls_with_spare_capacity`; `oil_price_path_2000_2010_within_calibration_bands` (Baumeister-Hamilton decomposition as a pattern target, not a fit).
- [ ] (#2081) **B3** Gas in regional markets linked by pipelines and LNG with capacity limits (liquefaction, regasification and pipeline throughput are capital stocks of ADR 0204; the pipeline mode of 5.3 is built). Tests: `pipeline_and_lng_flows_respect_capacity`; `gas_shock_2021_22_moves_power_prices_where_gas_is_marginal` (shared with Branch C).

## Branch C: `p8/power-sector` (ADRs 0034, 0278)

- [ ] (#2078) **C1** Grid zones (a pack table; default a zone is a state), interconnector flows set before the zone pools clear, congestion rent to the interconnector owner. Test: `zone_pool_clears_without_intra_zone_friction`; `interconnector_flow_goes_to_the_higher_price_up_to_capacity`.
- [ ] (#2079) **C2** Plant capacity in MW per province and class from the Global Energy Monitor trackers (start year up to 2000, placed by coordinates, the gap to national capacity spread over tracked plants); D's province VA follows capacity weighted by class capacity factor. Test: `good_7_unchanged_on_the_ten_goods_pack`; `province_capacity_sums_to_national_2000_capacity`.
- [ ] (#2080) **C3** Residual load duration curves per zone (4 to 8 segments, about ten generic classes served in order of marginal cost including fuel and carbon prices; storage shifts energy within round-trip efficiency). Tests: `fixed_s15_equals_the_stub`; `rising_solar_share_lowers_capture_prices_and_raises_curtailment` (Ueckerdt et al. shape); `gas_shock_2021_22_moves_power_prices_where_gas_is_marginal`.

## Branch D: `p8/diffusion-and-policy` (ADR 0035)

- [ ] (#2082) **D1** New-capacity shares by pairwise logistic substitution on levelized cost differences (P68) for power classes, road vehicles and industrial heat; the quarterly investment step allocates by these shares. Tests: `cost_minimizing_s16_equals_status_quo`; `solar_and_wind_growth_2000_2024_s_curve_timing_within_tolerance`.
- [ ] (#2083) **D2** Stochastic experience curves (learning rate P32, noise P69 drawn per run on the shock tape). Test: `noise_reproduces_way_et_al_forecast_error_distribution_on_held_out_years`.
- [ ] (#2084) **D3** Policy instruments on levelized costs and allowed choices: carbon prices, trading caps (EU ETS from 2005 through the replay set), CBAM on embodied emissions; carbon prices, caps and CBAM start at zero, fuel excises and subsidies are the per-unit wedges held at 2000 rates from P5 (ADR 0278). Test: `zero_carbon_policy_equals_status_quo`; `cbam_charges_embodied_emissions_of_imports_only`.

## Branch E: `p8/emissions-and-structure` (#221)

- [x] **E1** Emissions accounting from fuel use, processes, farms and waste, land use held (RFC 0680). Tests: `the_count_changes_nothing`, `emissions_follow_what_is_used_and_made`, `the_first_year_emits_what_the_origin_did`.
- [x] Sectors that grow at their own speed (`section.sector_growth`, RFC 0693). Tests: `sectors_part_and_the_world_grows_as_before`, `workers_make_more_by_the_speeds_of_their_sectors`, `half_a_century_of_sectors_apart`.
- [x] Prices on their targets to 2150 while sectors grow apart (`section.moving_parity`, `section.fading_transfers`, RFC 0694, #1987). Tests: `current_accounts_fade_as_transfers_do`, `half_a_century_of_sectors_apart`, `the_run_to_2150`.
- [x] Markets that lose ground for a century stay calm (RFC 0719, #2039). `the_run_to_2150` asserts the limit on stocks since #2038, so the gate's run to 2150 waited for this. Tests: `reactions_follow_the_makers`, `sellers_with_goods_in_store_are_not_short`, `the_run_to_2150`.
- [x] Pegs that last while their economies grow (`section.lent_deficits`, RFC 0704, #1981). Tests: `lenders_pay_for_the_deficits_of_a_peg`, `lenders_stop_when_a_country_owes_too_much`, `every_part_together`.
- [x] Fuel saved as countries grow (`section.fuel_saving`, RFC 0695). Tests: `a_growing_world_saves_fuel`, `a_world_that_saves_fuel_survives_a_snapshot`, `edits_keep_what_is_saved`.
- [ ] **E2** Emissions against the record; learning curves in energy feed back into costs; sector shares of 2010 are held against the World Bank's tables (ADR 1262). Tests: `emissions_2000_2010_match_within_tolerance` (written, its limits those of ADR 1260; it needs the full pack with `econ_emissions` and PRIMAP-hist's file on the Mac); `the_run_to_2150` in `growth_report.rs` (gate item 2; two members on the CI pack, with every section of growth, those of RFC 0694 and the lenders of RFC 0704; the full pack on the Mac).

## Branch F: `p8/hazards` (ADRs 0051, 0242; #222)

- [x] **F1** Hazards draw by thinning, one draw per place and month whether or not the rate is zero (`ceteris-core::hazard`, ADR 0051 as RFC 0669 D1 accepts it); each hazard brings its own frequency, severity and pooling. Tests: `draw_does_not_depend_on_the_rate`, `zero_rate_hazards_never_fire_and_change_no_other_draw`, `branches_share_events_of_untouched_hazards`; the draws against their record are `tolls_follow_the_record` and `closures_follow_the_record`. Members that differ in the hazards' own rates and tails come with their fit in P9 (B3).
- [x] What a year with a disease deadlier than that of 2020 may cost in the run of every part (RFC 0708, #2011). Test: `every_part_together`. #2020, #2021 and #2022 stay open.
- [x] **F2** Epidemics (`section.epidemics`, RFC 0669). Tests: `tolls_follow_the_record`, `an_outbreak_kills_what_was_drawn`, `people_keep_apart_while_many_die`, `a_healthy_run_is_unchanged`, `diseases_break_out_by_chance`. Left for later: where a disease starts by livestock, forest edge and wildlife trade (#1930), and closings as a government's choice, which RFC 0669 D4 folds into one response of people and governments.
- [x] **F3** Chokepoint closures as hazards on the transport network (RFC 0679). Tests: `closures_follow_the_record`, `passages_close_by_chance`, `an_open_sea_changes_nothing`, `chokepoints_switch_on`.

## Branch G: gate

- [ ] (on the full map, #2077; the test of Suez, #2076) Growth, sector-share and emissions table against the tolerances, the 2150 stability run, budgets against 19.2, coupling register complete, result recorded in `tests/perf/p8-gate.md` and the SPEC. Mac and the full pack.

## Dependencies

B1 needs the 50-goods pack (#206) and the oil and gas split; A has one rate for all sectors (ADR 1250); B before C3 and D3 (fuel prices); C before D1 (power classes); D1 and D2 before E; F is independent after Branch 0 and shares the thinning primitive of P3; G last.
