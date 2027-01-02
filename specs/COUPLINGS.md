# Coupling register

Status: draft (#1322)
ADR: 0080 (RFC 0337)
As of: main 87364fd, 2026-12-31

Every coupling between two modules that runs in the tick, the state that carries it, where the
reading side reads it, the switch it sits behind and the test whose assertion depends on it. Each
phase gate from P5 checks this register: a listed coupling with no test fails the gate, and a
coupling found by channel-shutdown analysis (14.7) that is not listed is added (ADR 0080).

Pathways follow Lawrence et al. (2024): **domino**, one module's state changes another's and
nothing returns; **feedback**, both modules read each other (both rows are listed); **common
stress**, one shock or edit acts on several modules at once.

Paths are under `crates/ceteris-econ/`. A reader is named by its function, not by line.

`ceteris-rows check` reads the Register table on every PR (ADR 0687): each name in Read in is a
function or module of the workspace, each name in Test a test that is not ignored, and a row with
no such test opens its Test cell with **gap** or **inert** and cites its issue. Missing rows are
found at each phase gate by channel shutdown and by reading the systems (ADR 0080).

## Modules in the tick

| Module | Systems | Switch |
|---|---|---|
| economy | 201 deliver, 202 labour, 203 produce, 204 demand, 205 source, 206 clear, 207 dispatch, 208 reprice, 209 distribute; 225 sectors; 234 investment | always on; capital `section.capital`; labour segments `section.skills`, `section.sector_switching` |
| demography | 220 demography, 227 migration, 229 settlement | `with_population`, `with_migration`, `with_settlement` |
| health | disease prevalence, stepped inside 220 | `with_disease` (needs population) |
| finance | 230 monetary, 231 fx, currencies, expected inflation (updated in 208), 232 fiscal | `section.monetary`, `section.currencies`, `section.fx`, `section.fiscal`; expected inflation always on |
| risk | 238 risk appetite | `section.risk_appetite` (needs `section.investment_rule`) |
| banks | loans, interest and losses inside 209; `banking::lend_for_investment` in 243, `lend_for_homes` in 236 | `section.banks` |
| firms | 244 firms | `section.entry_exit` |
| housing | 236 housing | `section.housing` (needs `section.investment_rule`) |
| energy | 233 energy policy; state energy cells inside 209 | `section.energy_policy` (opens fiscal), `section.state_cells` (before fiscal) |
| growth | the world's growth, catching up, sectors that grow apart and fuel saved, inside 201 | `section.growth`, `section.catch_up`, `section.sector_growth`, `section.fuel_saving` |
| emissions | counted from the month's use and output, no system of its own | on with the pack's `econ_emissions` |
| infrastructure | the trade kernel built from the network, distances and wedges (advanced in 201) | always on; `Channel::TradeShares` holds it |

Politics, conflict, climate, water, food and information have no system in the tick, so they have
no coupling here.

## Register

| # | From → to | Pathway | State | Read in | Switch | Test |
|---|---|---|---|---|---|---|
| 1 | economy → finance (230) | domino | `price_index` (E3); employment, drift and capital factor through value added | `systems::price_levels`, `systems::output_and_potential`, `monetary::Policy::step` | `section.monetary` (capital factor with `section.capital`) | `monetary_off_equals_status_quo_and_on_sets_policy_rates` (world.rs); `the_output_gap_is_value_added_over_its_level_at_natural_employment`, `capital_weights_the_output_gap` (systems.rs, component: capital scales output and potential alike, so it moves the gap only by weighting enterprises' labour gaps) |
| 2 | economy → finance (231) | feedback, with 3 | financier balances from cross-currency payments (`trade_legs`, `entries_across`); with monetary policy the price levels of both areas (ADR 1125) | `fx::step` (a peg's position, a float's q, the rate a currency is expected to go back to) | `section.currencies`, `section.fx` | `matrices_sum_to_zero_across_rows_and_columns_every_tick` (tests/p5_sfc.rs: the peg absorbs); `bop_money_conserved_per_currency` (tests/p5_bop.rs); `a_dear_currency_is_expected_back_in_line_with_prices` (tests/p5_fx.rs) |
| 3 | finance (currencies) → economy | feedback, with 2 | exchange rate `e` | `source_inputs`, `dispatch_gather`, `dispatch_finish`, `transfer`, `world_price_index` | `section.currencies` (e moves with `section.fx`) | `a_dearer_currency_sells_less` (tests/p5_bop.rs: a currency at twice the numeraire sells less from the second tick) |
| 4 | finance (currency money stock) → economy | feedback | mint balances, base index and money, chain level | `anchor_nominal`, `chained_index` (in 208) | price anchor on; per currency with `section.currencies` | `a_nominal_shock_returns_each_currency_to_its_own_level` (tests/p5_anchor_currency.rs) |
| 5 | economy → finance (expected inflation) | feedback, with 6 | `price_index` into the area and world index | `EconWorld::update_expectation` (in 208) | always on; per area with `section.currencies` | `expected_inflation_follows_the_world_index` (tests/p2_properties.rs) |
| 6 | finance (expected inflation) → economy | feedback, with 5 | `expected_inflation_at` | `labour` (wage rule), `reprice_rule`; `systems::pay_growth`, against which people judge the gains of their pay (ADR 1283) | always on; pay with `section.pay_growth` and `section.anchored_expectations` | `people_judge_their_pay_by_the_prices_they_expect` (world/tests/rfc0707.rs); `expected_inflation_goes_into_wages_and_prices` (world.rs); `dual_gradients_of_labour_match_central_differences` (systems.rs, component); `world_counts_clip_bindings` (tests/p2_properties.rs) |
| 7 | finance (230) → finance (expected inflation) | domino | bank regimes (peg and follower anchors) | `area_anchors` in `update_expectation` | `section.monetary`, `section.currencies` | `area_expectations_follow_their_own_index_and_pegs_their_anchor` (world.rs, component) |
| 8 | economy → finance (232) | feedback, with 9 | wage, employment, employed, pop spending; profit pools (corporate tax in 209); the output gap, which the budget rule leans against (RFC 0617) | `systems::fiscal`, `fiscal::Government::step`, `distribute` | `with_fiscal` | `fiscal_off_equals_status_quo_and_on_books_the_government_account` (world.rs), `a_slump_opens_a_deficit_in_a_run` (world/tests/rfc0617.rs) |
| 9 | finance (232) → economy | feedback, with 8 | pop account balances after TAX, GOV_TRANSFER, GOV_INTEREST; what the government buys | `demand` (pop money, `government_purchases`) | `with_fiscal` | `fiscal_off_equals_status_quo_and_on_books_the_government_account` (world.rs: pop money and employment differ from the off run), `a_government_purchase_pays_its_markets_every_tick_until_set_to_zero` (world/tests/rfc0553.rs) |
| 10 | energy → economy | feedback, with 11 | wedges against their base in `buyer_index`; TAX and GOV_TRANSFER on buyers' accounts | `labour`, `demand` | `with_energy_policy` | `energy_wedges_book_the_government_account_against_the_fiscal_only_run`, `energy_wedge_is_paid_on_the_units_bought_in_the_country` (world.rs) |
| 11 | economy → energy | feedback, with 10 | units bought: dispatch orders, energy drawn at E2, local purchases at T3 | `systems::energy_policy` | `with_energy_policy` | `energy_wedge_is_paid_on_the_units_bought_in_the_country` (world.rs) |
| 12 | energy → finance (232) | domino | government account balance (the debt) | `systems::fiscal` (interest on the debt) | `with_energy_policy` | `energy_and_state_cells_move_the_debt_through_fiscal_flows` (world.rs) |
| 13 | economy → energy (state cells) → finance (232) | domino | the state part of an enterprise's payout | `distribute`; the spending and the debt of `systems::fiscal` | `section.state_cells` | `state_cells_post_profits_to_the_government_account_against_the_fiscal_only_run`, `energy_and_state_cells_move_the_debt_through_fiscal_flows` (world.rs), `state_cells_switches_on` (section_switches.rs) |
| 14 | economy → demography (227) | domino | wage; with `section.expected_wages` also the province's price level and its employment | `migration::Migration::step`, `expected_wages` | `with_migration`; `Channel::Wages` holds it | `a_higher_wage_draws_migrants` (world.rs: doubling one province's wage on a held wage path draws persons into it); `people_leave_where_jobs_go_or_living_gets_dearer` (rfc0726.rs) |
| 15 | demography (220, 223, 227) → economy (labour segments) | domino | each pop's labour force by education, as the supply of each skill | `segments::Segments::read` (E1) | `section.skills` (moves with `section.population`) | `graduates_start_at_their_premium_and_more_of_them_lower_it` (world/tests/rfc0584.rs) |
| 16 | economy → demography (229) | domino | the person-weighted real wage index sets income, and income the class premium P213; the province wage itself cancels between classes (ADR 0698) | `systems::settlement`, `settlement::Settlement::premia` | `with_settlement` | `a_higher_real_wage_lowers_the_city_share` (world.rs); `a_raise_common_to_every_class_moves_nobody` (settlement.rs, unit) |
| 17 | health → demography (220) | domino | disease prevalence as excess mortality | `pop::step_with`, `die_with` | `with_disease` | `disease_off_equals_status_quo_and_on_adds_deaths` (world.rs) |
| 18 | infrastructure → economy | domino | trade kernel and target | `advance_kernel` (201), `source_kernel`, `dispatch_*`, `delivered_prices` | always on | `kernel_rebuilds_after_chokepoint_closure` (tests/p2_acceptance.rs, skips without a built pack); `tariff_edit_moves_crossings_along_the_closed_form` (world.rs) |
| 19 | edit → finance (currencies, 230) | common stress | a `currency_union.*` edit rewrites currencies, bank regimes and neutral-rate filters | `EconWorld::enter_union` | `section.currencies` (and monetary) | `union_entry_passes_the_regime_to_the_heir` (world.rs) |
| 20 | finance (230, 232, expected inflation) → economy (234) | domino | the quarter's mean policy rate, the corporate tax rate and expected inflation set the user cost of capital; with profit and capital they set each pipeline's order | `systems::investment_observation`, `investment_rule::OrderRule::step` | `section.investment_rule` (needs `section.capital`; rates with `section.monetary`, tax with `with_fiscal`) | `policy_rate_rise_lowers_orders` (investment_rule.rs, unit); `investment_rule_switches_on_over_capital_and_resumes_mid_quarter` (sections.rs) |
| 21 | finance (232) → economy | domino | public capital over its reference path multiplies A (ADR 0977) | `systems::drift` (E0) | `with_fiscal`, `section.fiscal`; moves with a `spending.<country>.5` edit | `infrastructure_raises_output_along_the_stock` (world/tests/rfc0577.rs) |
| 22 | demography (220, 227) → economy | feedback, with 14 and 23 | the cohorts, as each pop's labour force and heads (ADRs 1004, 1005) | `People::read` (E0), then `labour`, `demand`, `distribute`, `systems::fiscal` | `section.population` | `the_workforce_follows_the_cohorts`, `more_people_make_more_at_a_lower_wage` (world.rs) |
| 23 | economy → demography (223) | feedback, with 22 | income (E4) and education spending (232) per head set the progression response (#1647) | `pop::Drivers::measure` | `section.population`, spending with `section.fiscal` | `education_drivers_take_the_first_year_as_reference_and_spending_needs_fiscal` (world.rs) |
| 24 | demography (220, 227) → finance | domino | each country's money grows with the output its workforce adds (ADR 1011) | `systems::labour_growth`, `EconWorld::grow_money` (E0) | `section.population` | `growing_countries_stay_within_one_percent_of_the_moving_reference` (ceteris-cli/tests/moving_reference.rs), `money_grows_with_each_countrys_output` (world/tests/rfc0553.rs) |
| 25 | economy, demography and finance (230, banks) → housing (236) | feedback, with 26 | real value added and people by province; policy rate, banks' premium and expected inflation | `systems::housing` | `section.housing` | `people_and_rates_move_prices` (housing.rs), `dear_homes_are_built` (world/tests/rfc0611.rs) |
| 26 | housing (236) → economy | feedback, with 25 | homes started over the base | `systems::investment_order` (243) | `section.housing` | `dear_homes_are_built` (world/tests/rfc0611.rs) |
| 27 | housing (236) → households (E3) | feedback, with 28 | what households borrow or repay as homes change value and as the mortgage rate moves (ADR 1126) | `systems::housing`, `banking::lend_for_homes` | `section.housing` with `section.banks` | `dearer_homes_are_borrowed_against` (world/tests/rfc0612.rs), `dearer_mortgages_are_fewer` (world/tests/rfc0631.rs) |
| 28 | housing (236) → banks (E4) | feedback, with 27 | how far homes are below the value at which their loans were made; mortgages lost | `banking::settle_banks` | `section.housing` with `section.banks` | `banks_lose_on_homes_worth_less_than_their_loans` (world/tests/rfc0612.rs) |
| 29 | finance (230, banks) → risk (238) | feedback, with 30 | the centre's policy shock; the premium its banks ask | `systems::risk_appetite` | `section.risk_appetite` | `policy_surprises_at_the_centre_raise_it`, `the_premium_reaches_every_country` (world/tests/rfc0620.rs) |
| 30 | risk (238) → economy (243), housing (236) and banks (E4) | feedback, with 29 | the month's premium in the cost of capital, mortgage rates and the debt enterprises aim for | `systems::investment_order`, `systems::housing`, `banking::lend_for_investment` | `section.risk_appetite` | `the_premium_reaches_every_country`, `dearer_risk_means_less_debt` (world/tests/rfc0620.rs) |
| 31 | demography (220) → finance (232) | domino | the month's growth of the workforce, which the run makes itself and interest on public debt therefore leaves in (ADR 1096) | `systems::fiscal` | `section.population` with `section.fiscal` | `the_workforces_growth_is_left_in_the_interest` (world/tests/rfc0622.rs) |
| 32 | finance (232) → households (E3) | feedback, with 8 | what a government borrows in the month: its country's pops save part of it and spend it as the debt is repaid (ADRs 1097 and 1098) | `systems::save_for_debt` (233), `consumption::Consumption::step` | `section.fiscal` with `section.consumption` | `a_countrys_pops_save_part_of_its_governments_borrowing` (world/tests/rfc0623.rs) |
| 33 | finance (231 fx) → economy | feedback, with 3 | the posted export prices: what a buyer abroad pays follows the exporter's prices at home and the rate of its own currency by P266 a month, and the rate of the currency that it is priced in at once (ADRs 1103 to 1105) | `export_prices::ExportPrices::step` (201), `source_inputs`, `dispatch_gather` | `section.export_prices` | `a_dearer_currency_reaches_buyers_abroad_over_months` (world/tests/rfc0625.rs) |
| 34 | finance (230) → banks (E4, 243) | domino | the policy rate moves what loans and mortgages cost; the real policy rate moves the debt that enterprises aim for (RFC 0628) | `banking::charge_interest`, `banking::lend_for_investment` | `section.banks` with `section.monetary` | `bank_rates_follow_the_policy_rate` (world/tests/rfc0589.rs), `a_policy_rate_rise_lowers_debt` (world/tests/rfc0628.rs) |
| 35 | economy → banks (E4, 243) | feedback, with 36 | enterprises' money, overdrafts beyond their caps and capital; pops' deposits | `banking::settle_banks`, `banking::lend_for_investment` | `section.banks` | `a_strong_bank_bears_the_loss_and_a_thin_one_rolls_it_over` (world/tests/rfc0589.rs), `deposits_fund_the_loans_that_enterprises_take` (world/tests/rfc0597.rs) |
| 36 | banks (E4) → economy (243, 209) | feedback, with 35 | loans granted, withheld or called; their premium in the cost of capital; interest paid | `systems::investment_order`, `banking::funded`, `systems::real_cost_of_capital` | `section.banks` | `lost_credit_costs_a_third_of_it_in_investment` (world/tests/rfc0615.rs), `a_buffer_lowers_investment` (world/tests/rfc0610.rs), `a_run_shrinks_credit_and_investment` (world/tests/rfc0608.rs) |
| 37 | banks (E4) → finance (232) | domino | the capital that a government puts into its banks after a year of losses they can't bear (RFC 0599) | `banking::settle_banks` | `section.banks` with `section.fiscal` | `a_government_rescues_its_banks_after_a_year` (world/tests/rfc0599.rs) |
| 38 | economy, finance (230) and banks → firms (244) | feedback, with 39 | an enterprise's surplus over the wage, the share of its debt written off; the real cost of capital and what its banks roll over | `systems::firms` | `section.entry_exit` | `a_write_off_closes_firms` (world/tests/rfc0590.rs), `a_rate_shock_lowers_entry_where_it_hits` (world/tests/rfc0605.rs) |
| 39 | firms (244) → economy | feedback, with 38 | the size of an enterprise's firms multiplies A | `systems::drift` (E0) | `section.entry_exit` | `an_enterprise_with_fewer_firms_makes_less` (world/tests/rfc0590.rs) |
| 40 | firms (244) → banks (E4) | domino | the closures of the quarter scale the month's ordinary loan losses (RFC 0603) | `banking::settle_banks` | `section.entry_exit` with `section.banks` | `losses_follow_the_firms_that_close` (world/tests/rfc0603.rs) |
| 41 | finance (232) → economy (209) | domino | what the state received before the pops were paid adds to the income that transfers between countries scale with (ADR 1127) | `e4_distribute::transfer` | `with_fiscal` | `a_tax_on_profits_changes_no_transfer` (world/tests/rfc0629.rs) |
| 42 | finance (230) → households (E3) | feedback, with 1 | what the stance of a country's bank is expected to earn, as far as its households have heard of it (ADRs 1161 to 1163) | `demand`, `dear_money::DearMoney::step` | `section.dear_money` | `households_buy_less_and_hold_more_while_money_is_dear` (world/tests/rfc0653.rs) |
| 43 | risk appetite (238) → finance (232) | domino | what lenders ask of everyone adds to the rate on new public debt and to the chance of a default (ADRs 1167 and 1168) | `systems::fiscal`, `fiscal::BudgetRule::premium` | `section.fiscal` with `section.monetary` and `section.risk_appetite` | `spreads_respond_to_debt_and_stress`, `defaults_come_with_debt_and_stress` (world/tests/rfc0654.rs) |
| 44 | banks (E4, 234) and economy → housing (236) | feedback, with 27 | what loans and mortgages gained over yearly GDP in three years moves a government's limit on mortgages (ADR 1183) | `systems::limit_lending`, `lending_limits::LendingLimits::step` | `section.lending_limits` | `governments_move_their_limits` (world/tests/rfc0660.rs) |
| 45 | health → demography (220) | domino | epidemics' monthly chance of dying | `systems::demography` | `section.epidemics` | `an_outbreak_takes_lives_and_work` (world/tests/rfc0669.rs) |
| 46 | health → economy | domino | hours of work that epidemics take | `systems::tech_at_work` (E2, E3, 232), `EconWorld::wage_bill` | `section.epidemics` | `an_outbreak_takes_lives_and_work` (world/tests/rfc0669.rs) |
| 47 | economy → health | domino | real income per head: how far people can keep apart | `systems::epidemics` (226) | `section.epidemics` | `people_keep_apart_while_many_die` (epidemic.rs) |
| 48 | transport → trade | domino | the network that is left as a canal or strait closes | `EconWorld::close_chokepoints` (245), which builds the kernel again | `section.chokepoints` | `a_closure_moves_trade_and_ends` (world/tests/rfc0679.rs), `chokepoints_switch_on` (section_switches.rs) |
| 49 | growth → economy | domino | what a worker can make and the capital that goes with it, by country and by sector (RFCs 0681, 0691, 0693) | `systems::drift` (E0), `investment::Capital::keep_pace` | the sections of growth; capital with `section.capital` | `each_country_makes_what_it_caught_up`, `capital_keeps_pace_with_a_country_that_catches_up` (world/tests/rfc0691.rs), `workers_make_more_by_the_speeds_of_their_sectors` (world/tests/rfc0693.rs) |
| 50 | growth → finance | domino | the month's growth of each country's output, by which its money grows | `EconWorld::grow_money` (E0) | the sections of growth | `a_growing_world_keeps_its_prices` (world/tests/rfc0681.rs) |
| 51 | growth → finance (230) | domino | potential output, counted with the jobs where they are now | `systems::output_and_potential` | the sections of growth, with `section.monetary` | `work_that_moved_is_not_slack` (world/tests/rfc0693.rs) |
| 52 | demography (220) → growth | domino | the people's schooling, which sets how fast their country catches up | `EconWorld::schooling`, `CatchUp::step` (E0) | `section.catch_up` with `section.population` | `schooling_speeds_catching_up` (world/tests/rfc0691.rs) |
| 53 | growth → energy | domino | the fuel that firms and households need for the same work (RFC 0695) | `EconWorld::save_fuel` (E0) | `section.fuel_saving` | `a_growing_world_saves_fuel` (world/tests/rfc0695.rs) |
| 54 | economy, energy and demography → emissions | domino | the fuel burnt, what is made and how many people there are | `EconWorld::emissions` | the pack's `econ_emissions` | `emissions_follow_what_is_used_and_made` (world/tests/rfc0680.rs) |
| 55 | growth → economy (208) | domino | what a good costs its makers beside other goods as sectors grow apart, which sellers expect of its price (ADR 1255) | `reprice_rule` | `section.sector_growth` | `sectors_part_and_the_world_grows_as_before`, `workers_make_more_by_the_speeds_of_their_sectors` (world/tests/rfc0693.rs) |
| 56 | economy (209) → finance (231) | feedback, with 3 | the transfers from abroad that a country no longer gets, by which the rate its currency is expected back at moves (RFC 0700) | `fx::follow_transfers` | `section.fading_transfers` with `section.fx`; lasting with `section.moving_parity` | `parity_follows_the_transfers` (world/tests/rfc0700.rs), `a_moving_parity_keeps_part_of_a_real_change` (tests/p5_fx.rs) |
| 57 | economy → finance (231) | feedback, with 3 | what a country makes, by which lenders abroad set what they pay of a peg's deficits and its bank what it holds (RFC 0704) | `fx::step`, `lent_deficits::taken` | `section.lent_deficits` with `section.fx` and `section.monetary` | `lenders_pay_for_the_deficits_of_a_peg`, `lenders_stop_when_a_country_owes_too_much` (world/tests/rfc0704.rs) |
| 58 | finance (230) → finance (expected inflation) | domino | the bank's target, which people expect in part (ADR 1281) | `EconWorld::update_expectation` | `section.anchored_expectations` with `section.monetary` | `people_expect_the_target_in_part` (world/tests/rfc0707.rs) |
| 59 | energy → economy (208) | feedback | what the world uses of oil, makes of it and keeps, by which its price moves everywhere, and that price, by which fields make more (RFC 0712) | `EconWorld::world_step` (T4), `EconWorld::answer_oil_prices` (E1) | `section.oil_market` | `what_the_world_lacks_moves_the_price` (world/tests/rfc0712.rs) |
| 60 | prices → production (208) | feedback | what each good costs beside work, by which new machines use more or less of it (RFC 0727) | `EconWorld::choose_inputs` (before E1) | `section.input_choice` | `dear_fuel_is_used_less_by_new_machines_only` (world/tests/rfc0727.rs) |

Inside finance: 230's rates and regimes are read by 231 (`fx::step`; test
`a_policy_rate_rise_moves_the_rate_along_the_differential`, tests/p5_fx.rs), and 231's reserves by
230's regime hazards (`switch_regimes`; test `regime_hazards_off_keep_pegs_and_on_break_them`,
world.rs). A peg that ends by chance (`section.peg_spells`), by 230's hazards, leaves its currency at the
rate that 231 then sets (test `a_peg_begins_again_at_the_rate_of_the_day`, world/tests/rfc0705.rs).
230's rates are read by 232 as debt is renewed (`fiscal::Government::renew_debt`; test
`interest_on_the_debt_follows_the_policy_rate_as_debt_is_renewed`, world/tests/rfc0609.rs).

## Gaps

No open item fails the gate.

The tests of rows 1 (capital) and 7 call the reading function on a whole world and not the tick. Row 18's
acceptance test skips without a built pack; `tariff_edit_moves_crossings_along_the_closed_form` covers it in CI.

## Designed, not in the tick

The module SPECs name these couplings; no system implements them yet.

| From → to | Design | State |
|---|---|---|
| finance (230) → economy | policy rates feed credit and demand (9.9; #543) | rates reach investment orders (row 20), homes and mortgages (rows 25 and 27), enterprises' debt, and what households spend (row 42) |
| finance (232) → health | budget sets coverage (`specs/pop/SPEC.md`) | coverage is fixed at construction |
| health → economy | disease lowers labour (`Disease::labour_factor`) | not called |
